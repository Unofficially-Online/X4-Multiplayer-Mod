"""x4ls lobby with netplay: this PC's X4 opens on the Multiplayer page and the game is hosted or joined there, at the
master server or on the LAN (docs/NETPLAY.md; the requests and the state table are netplay.py's).

Every kit but one with a server (x4ls serve: lobby.lobby_run, as it always was) comes here: a release kit, a playtest
kit, this checkout. The launcher's X4 runs in its lane's view and disposable profile, as x4ls lobby's always did:
- At its start it runs the kit's own session in lobby form (a playtest kit: its overlay installed, the snapshot
  staged), a host session the kit keeps (a release ships some) in lobby form, or the Multiplayer page alone.
- X4 reads md/, aiscripts/ and libraries/ again at every load (reports/INPLACE-STUDY-20261126.txt 2.1); what it fixes
  at its start is the set of enabled extensions with their load order and every patch path it has found missing.
  The -seed: of its command line it reads at every load too, and this launcher tells it another one
  (x4mem.force_seed). So an X4 that waits with one session takes any other of the same release in place
  (LobbyGame.take: every file of the overlay copied in, the previous form's own files out, the seed told, the save
  staged): no restart. Only a patch path it had not got at its start (an AI or library patch, a story's patches of
  other extensions), a story session's load order, a seed it cannot be told (another build) start X4 again.
- Hosting a game the kit has no session for yet: x4ls new-session makes it beside this X4, whose page shows the
  progress (the capture is a second X4 in the capture profile; this X4's instance mutex is free since its start
  menu). Too little memory free for a second X4, or a capture beside that failed: X4 closes while the session is made.
  No X4 yet (x4ls host, the Steam helper's hand-over): the session is made before X4 starts. The session is kept in
  the kit's sessions/ for the next game of that many players.
- Joining: the session's files are downloaded and the overlay built here; X4 takes it (in place, or starting again
  once). Then READY.
- A first request that hosts or joins (the Steam helper's hand-over, x4ls host, x4ls join) starts no X4 before its
  job installs the session: the one start goes straight into the game. Every X4 the player looked at that closes for
  another is a netkit.RESTART_MARK row of the run's launcher.log (netkit.count_restarts).
- The start: this launcher writes the session into the extension's config.lua, the page runs the overlay's files, and
  from here on it is the session x4ls play and x4ls join make (session.monitor_play), with the relay on this PC in
  direct and LAN modes. The state keeps being written for the probe's "Multiplayer session" page.

A pump thread carries the page's requests (rows of the game's log) to the flow and the flow's state to
lobby/state.lua (and to --state-mirror, which the Steam helper answers its pipe with)."""
from dataclasses import dataclass
import filecmp
import dataclasses
import hashlib
import json
import re
import sys
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import threading
import time
from types import SimpleNamespace

from . import ownsettings
from . import (awake, console, dlcs, extension, fardrive, game, hangstacks, hoststarts, instance, joinchoice, joinwords, linetest,
               loadguard, loadview, lobby, menuwait, modfirsts, modoptions, mods, netkit, netlan, netplay, netprep, nothere,
               ownline, perflog,
               priority, profile, progress, rejoin, resynchold, session, shop, steam, steamwhy, stuckstart, timelines,
               waitroom)
from .modname import MOD_NAME

PUMP_S = 0.2
START_MENU_WAIT_S = 240
NEVER_BEGAN_S, NEVER_BEGAN_CODES, NEVER_BEGAN_PAUSE_S = 20, (225, 1), 2   # LobbyGame.start_again
LATE_OFFER_WAIT_S = 780   # a drop-in joiner: the files go from the saver's PC to the master first (as lobby.join_running)
# The X4 log rows of the extension's first UI state: the page file ran with the page's config (READY), or with the
# session's (SESSION_FILES: that state has no page). play_session waits for one before it writes the session's config.
PAGE_ROWS = (b'[X4LAN] LOBBY READY', b'[X4LAN] LOBBY SESSION_FILES')
START_OVER_PAGE_S = 60   # start_over: the new X4's page after its start menu (then the config without it)
PAGE_WAIT_MARGIN_S = 5    # the page then hears 'session' and runs the session's files before the load second

# The resync / restart IN PLACE (0.26.5.2, 0.26.5.3 and again from 0.26.5.6: on by default; 0.26.5.4 / 0.26.5.5: off).
# A gate DLL plays one session per X4 process, so every session of the release names INPLACE_COPIES byte copies of it
# (native/x4lan_gate_64_<n>.dll, n = 2..INPLACE_COPIES+1, made by this launcher beside the extension's DLL) and the
# kit's three switches (native_gate_again, its evict and release of the first session's players: the 10 Dec in-place
# runs); the same lines on every PC of a game, whether its X4 is kept or new. When a round ends for a resync or a
# restart (rejoin.py), the lobby's X4 is kept: the page's config back, x4lan-menu-now.txt makes the probe leave for X4's
# start menu as Exit to main menu does, the next round takes the continued session in place (LobbyGame.take) and the
# probe there loads the next copy, which loads at the round's own common second (x4lan-arm-again.txt). Anything not
# certain (no copy left, too little free memory, X4 not at its start menu in time, a take refused, any error) falls back
# to the restart of before, said on the player's page and in the launcher's log. X4MP_INPLACE=0: always the restart.
# 0.26.5.3: a kept X4's page requests count from its start menu on (request_start: never the ended game's LEAVE), and a
# kept X4's round whose host or join ends without a start, or brings none in time, falls back too (InPlaceGuard).
INPLACE_SWITCH = 'X4MP_INPLACE'
INPLACE_COPIES = 32           # the probe's native_gate_again allows 1..64; copies provisioned lazily on demand
INPLACE_FREE_GIB = 3          # each game kept in an X4 holds about 1.2 GB more (10 Dec: 9.5, 10.9, 12.0 GB)
FREE_AFTER_MENU_SWITCH = 'X4MP_INPLACE_FREE_AFTER_MENU'   # that check at the start menu, the game unloaded (default on)
FREE_AT_MENU_WAIT_S = 5       # at the menu: how long the free memory may take to come back before X4 restarts
# The memory safety net (norestart-14): before a round in place, this PC's X4 is restarted for that round instead (the
# restart of before, on this PC only; the others stay kept) when the next load would likely not fit. Measured 12 Dec
# (B1c, rc4, three clients, the gate's MEMORY rows): each in-place load added 1.43..1.61 GB of private bytes per X4
# (11.6 -> 14.8 GB after two loads); the gate's gate.release gives most of its part back from the next kit on, but the
# margin stays the measured growth until a live run shows the new one.
INPLACE_GROWTH_GIB = 1.7      # private bytes one more load in place may add to this X4
INPLACE_COMMIT_SPARE_GIB = 1  # beyond that: the load's own peak (peak_ws runs ~0.35 GB over ws), the rest of the PC
INPLACE_RAM_SHARE = 0.9       # this X4's private bytes after the next load at most this share of the PC's RAM
# Those figures were measured from one game to the next. Since 18 Dec the check stands at the start menu, the game unloaded,
# and from there a load takes the whole world again: 25 Dec, 1.9 to 2.9 GB in a new game, 3.1 GB with a busy save, more with
# a bigger one. A PC with 2.8 GB of commit left passed and ran out in the load. So at the menu a resync asks Windows' commit
# for what this X4 held with the round before it less what it holds now, the spare, and:
INPLACE_STAYS_GIB = 1         # what one round more leaves behind in X4 for good (25 Dec: 0.8 to 1.0 GB a round)
MEMORY_RESTART_TEXT = 'X4 restarts once on this PC to free memory.'
# X4MP_HOST_SAME_X4 (host-norestart-1, 18 Dec): a new session's capture is made by the X4 that waits on the Multiplayer
# page itself (no second X4, no close for memory): new-session hands it over (session.CAPTURE_HANDOFF_ENV), this X4 takes
# the capture overlay in place as a session's (LobbyGame.capture_install), the page's 'capture' phase runs its files,
# X4's NewGame of the start with the capture seed, the fixture, the save; then the page's config back and X4 leaves for
# its start menu (native_gate_snapshot_menu_after). Refused (the capture X4 of before): what a take refuses, other mods.
# Off by default until the live proof (the save's census equal to a second X4's capture of the same start).
SAME_X4_ENV = 'X4MP_HOST_SAME_X4'
# X4MP_ZERO_RESTART=1: umbrella opt-in enabling full zero-restart hosting, capture-keep, and drop-in join-resync in
# place (leaves every individual switch's default untouched when unset so existing tests stay 100% compatible).
ZERO_RESTART_SWITCH = 'X4MP_ZERO_RESTART'
MODS_RESTART_S = 45           # X4's restart at Host (host-fast-1, the reports' median: 43 s)
CAPTURE_AUTOSTART = 'ui/x4ls_autostart.lua'
SAME_X4_TIMEOUT_S = 900       # the capture's own bound (session.capture_snapshot's)
SAME_X4_MENU_S = 120          # X4 back in its start menu after the save within this, else it is closed and started again
SAME_X4_LINES = ('This X4 makes the new game itself now: you see it start, then it comes back to this page by itself.',
                 'No second X4 and no restart.')


def zero_restart_on(environ=None):
    """Whether zero-restart hosting, capture-keep, and drop-in join-resync in place are enabled (experimental default ON;
    set X4MP_ZERO_RESTART=0 as an explicit kill-switch to disable all of them)."""
    return str((os.environ if environ is None else environ).get(ZERO_RESTART_SWITCH, '1')).strip() != '0'


def page_trimmable(game_):
    """What the page's X4 gives back while it waits (LobbyGame.trimmable), 0 for a game without it."""
    trimmable = getattr(game_, 'trimmable', None)
    return trimmable() if callable(trimmable) else 0


def same_x4_on(environ=None):
    """Whether a new session's capture is made by the page's own X4 (SAME_X4_ENV or X4MP_ZERO_RESTART=1)."""
    env = os.environ if environ is None else environ
    raw = str(env.get(SAME_X4_ENV, '')).strip()
    if raw:
        return raw == '1'
    return zero_restart_on(env)


# X4MP_HOST_SAME_X4_KEEP (host-norestart-2, 18 Dec): the X4 that made the capture also plays the session. Off: it starts
# again once for the session (one X4 and one restart, never a second X4 beside it). Live hn2: the session's runtime-ID arm
# is refused in an X4 whose ID map a whole universe (the capture's new game, made without runtime IDs) has used
# ('runtime ids refused ... stage=again_head': runtime_ids/map.h rid_again / rid_apply refuse a free-list head past the
# base); on only with a gate DLL whose arm takes that X4 (cfg native_gate_again_foreign).
SAME_X4_KEEP_ENV = 'X4MP_HOST_SAME_X4_KEEP'
FOREIGN_UNIVERSE = 'this X4 made the new game of the capture: its runtime IDs need X4 started again for the session'
# A players' report (0.27.1, 18 Dec): an X4 kept open (the take in place) whose ID map other work had used before (many
# extensions, a custom start) refused its runtime IDs at the game's start ('runtime ids refused ... head_past_base'):
# the round ended before step 1. note_ids_refused marks that X4 so its next take is refused: X4 starts again once with
# the session (the page says so) instead of the same refusal again. The engine's relaxed arm for it: 0.27.3.
IDS_SPENT = 'this X4 refused its runtime IDs at the last game\'s start: X4 restarts once to load this game'
IDS_REFUSED = session.IDS_REFUSED
# with it kept, the session's runtime-ID arm restarts the free list at the base when nothing up there is used (its
# status row: again=.../foreign:<path>:<head before>-><head after>; live objects past it: refused, the load stops)
FOREIGN_LINE = 'X4LAN_CONFIG.native_gate_again_foreign = true\n'


def foreign_lines(lobby_game, environ=None, again=None):
    """The session config's line enabling the fail-closed floor rebuild (native_gate_again_foreign) whenever this X4
    is reused across rounds (`again`) or made a capture's universe (`foreign`) with capture-keep on, else ''."""
    is_again = bool(getattr(lobby_game, 'again', False)) if again is None else bool(again)
    if is_again:
        return FOREIGN_LINE
    return FOREIGN_LINE if getattr(lobby_game, 'foreign', False) and same_x4_keep(environ) else ''


def same_x4_keep(environ=None):
    """Whether the X4 that made a fresh-session capture takes the session in place (explicit X4MP_HOST_SAME_X4_KEEP=1
    opt-in only; never inherited from X4MP_ZERO_RESTART because a capture NewGame leaves live engine IDs past the
    lockstep base in X4's ID table -> runtime ids refused stage=again_foreign_used, GitHub #42)."""
    env = os.environ if environ is None else environ
    return str(env.get(SAME_X4_KEEP_ENV, '')).strip() == '1'
INPLACE_MENU_WAIT_S = 120     # from the menu word to X4's start menu
INPLACE_ROUND_WAIT_S = 900    # a kept X4's round: its start within this, else the restart of before (InPlaceGuard)
INPLACE_GONE_S = 3            # a kept X4's round without a live host or join job this long: the restart of before
AGAIN_FAR = 4000000000        # the files' second field (gate.arm_early's 'arm second' of these files)
HOST_END_WAIT_S = 30          # a host's SESSION_ENDED row after its round ended (hand_over: host_end_seen)
SESSION_ENDED_ROW = 'NATIVE_GATE SESSION_ENDED slot='
MENU_AT_START_ROW = 'MP_MENU_AT_START'
MENU_NOW_FILE, ARM_AGAIN_FILE = 'x4lan-menu-now.txt', 'x4lan-arm-again.txt'
HANDED = [None]               # the LobbyGame kept for the next round (hand_over -> run_rounds)
INPLACE_PAGE_STATE = ("return {phase = 'starting', lines = {'Resync: the continued game loads in this X4: it stays "
                      "open.'}}\n")
TO_PAGE_STATE = "return {phase = 'idle', lines = {'Back on the Multiplayer page.'}}\n"
# The leave for the start menu (to_start_menu), live 13 Dec (0.26.5.9): X4 reloaded its UI 0.4 s after the resync's end, the
# probe lost its ended page and never read the menu word, and the player saw nothing for 120 s before the restart. Now the
# page says what happens every few seconds, and the wait ends early when X4 will not get there by itself.
INPLACE_MENU_ROW_S = 45       # the probe's 'AGAIN menu_now' row (it leaves) within this of the menu word, else give up
INPLACE_RELOAD_GRACE_S = 15   # a probe booted again after the word: its ended page back (SESSION_ENDED_RESUMED) by then
INPLACE_PAGE_EVERY_S = 5      # the page's line while X4 leaves, with the seconds so far
INPLACE_STUCK_EVERY_S = 2     # how often the log is read for the rows above
MENU_NOW_ROW = 'NATIVE_GATE AGAIN menu_now'
PROBE_BOOT_ROW = 'NATIVE_GATE DEFAULTS version='
RESUMED_ROW = 'NATIVE_GATE SESSION_ENDED_RESUMED'
# X4 at its start menu already (the player left the game by X4's own exit, or pressed Restart there): the interface there
# was built with the ended round's settings. It reads the same menu word and loads itself again, now with the page's
# (native_gate_probe.lua X4LAN_AGAIN_ARM_AT: the first row), and the page says it is there (native_gate_lobby.lua: the
# second). Until 24 Dec such an X4 was taken as ready: it started the continued game with the ended round's settings, the
# gate refused it (code 10) and no step ever ran (two players' reports).
PAGE_RELOAD_ROW = 'NATIVE_GATE AGAIN page_reload'
PAGE_READY_ROW = 'LOBBY READY files='
INPLACE_PAGE_AGAIN_S = 20     # that page within this of the word, else X4 starts again: it always holds
# The ended round's report and end record (game_over, made beside a resync's next round) wait until that round's game
# loads (its start taken: X4 loads for a minute, the launcher has nothing to do), until that round ends without a start,
# or until the launcher's last round is over; at most REPORT_HOLD_S. Live 19 Dec (resync-prep-5, his save, second PC,
# a stack sampler in the host's launcher): between X4's start menu and the continue taken (10.5 s) the end record's
# thread (netplay-host-record: the run folder's texts and the X4 log's gate rows scrubbed in Python) used 9.2 s of CPU
# and the CONTINUE's own job 0.5 s: they share one Python, the job waited for it; after a desync (the census records in
# the record) 38.9 s of CPU and a wait of 40 s. The fingerprint after it: 3-7 s, 0.2 s with nothing beside it.
# X4MP_REPORT_AFTER_START=0: made at once beside, as before.
REPORT_HOLD_SWITCH = 'X4MP_REPORT_AFTER_START'
REPORT_HOLD_S = 300
HELD_REPORTS = []             # the Events of the reports waiting now (hold_report -> release_reports)
HELD_LOCK = threading.Lock()


def report_hold_on(environ=None):
    return (os.environ if environ is None else environ).get(REPORT_HOLD_SWITCH, '1').strip() != '0'


def hold_report():
    """An Event the ended round's report waits for before it is made (release_reports sets it)."""
    event = threading.Event()
    with HELD_LOCK:
        HELD_REPORTS.append(event)
    return event


def release_reports(log=None, why=''):
    """The reports held for the next round made now (why: what happened). Returns how many were waiting."""
    with HELD_LOCK:
        events = list(HELD_REPORTS)
        HELD_REPORTS.clear()
    for event in events:
        event.set()
    if events and log is not None:
        log(f'netplay: the ended round\'s report is made now ({why})')
    return len(events)


# The Host form's Start table (hoststarts.load: the game data's starts, each one's session spec tried), read once in this
# launcher for each X4, mode and set of active mods, and taken again from here: every lobby round (a resync's next round
# makes a new Flow) read it twice more (the Flow's start, the host's mods), seconds of parsing in the process of that
# round's CONTINUE or join (live 19 Dec, resync-prep-5: both reads ended 13-15 s after the round began, on the host and
# on the joiner). X4MP_STARTS_ONCE=0: read every time, as before. A failed read is not kept (read again next time).
STARTS_ONCE_SWITCH = 'X4MP_STARTS_ONCE'
STARTS_READ = {}              # (X4 folder, mode, mods.key()) -> the table
STARTS_LOCKS = {}             # the same key -> its lock: a second read of it waits for the first and takes its table
STARTS_LOCK = threading.Lock()


def copy_table(found):
    """A copy of a Start table whose rows a reader may change without changing the kept one."""
    if isinstance(found, hoststarts.Table):
        return hoststarts.Table([dict(row) for row in found[0]], dict(found[1]), found.labels, found.listed)
    return found


def starts_table(install, mode, log=print, environ=None, load=None):
    """hoststarts.load's table for this X4 folder and mode with the mods active now and without the DLC packs turned off
    (dlcs.py), read once in this launcher."""
    load = hoststarts.load if load is None else load
    if (os.environ if environ is None else environ).get(STARTS_ONCE_SWITCH, '1').strip() == '0':
        return load(install, mode=mode, log=log)
    key = (str(install), str(mode), mods.key(environ), dlcs.key(environ))
    with STARTS_LOCK:
        lock = STARTS_LOCKS.setdefault(key, threading.Lock())
    with lock:
        known = STARTS_READ.get(key)
        if known is None:
            known = load(install, mode=mode, log=log)
            if known is None:
                return None
            STARTS_READ[key] = known
        else:
            log('host starts: the table read before in this launcher is taken')
    return copy_table(known)


# A lost graphics device that X4 rebuilt with NVIDIA Streamline active (the Watch saw X4's SLHelper row): the gate turns
# Streamline off for that X4 and never shuts it down (lockstep_streamline.h), and both X4 survived forced rebuilds in place
# (live 13 Dec, norestart-14 F2). A resync stays in place by default (the owner's word: zero restart resyncs); the player
# is told once that DLSS / frame generation stay off until X4 restarts. X4MP_LOST_DEVICE_RESTART=1: this PC's X4 restarts
# at that resync instead (the rule of norestart-14's 1d8e6fd6a).
LOST_DEVICE_RESTART_SWITCH = 'X4MP_LOST_DEVICE_RESTART'
LOST_DEVICE_TEXT = 'NVIDIA DLSS / frame generation is off until you restart X4.'


def lost_device_restart_on(environ=None):
    """Whether a seen lost graphics device (with Streamline) restarts this PC's X4 at the resync: off unless
    X4MP_LOST_DEVICE_RESTART=1."""
    return str((os.environ if environ is None else environ).get(LOST_DEVICE_RESTART_SWITCH, '0')).strip() == '1'


AGAIN_JOIN_SWITCH = 'X4MP_INPLACE_JOIN'   # '1': an X4 kept from the last round plays a drop-in join in place (J2 13 Dec:
# the join resync's player 2 came back into the host's running game, but its X4 closed and started again for it)


def again_join_on(environ=None):
    """Whether a kept X4 plays a drop-in join / join-resync in place (default ON; opt-out X4MP_INPLACE_JOIN=0 or
    X4MP_ZERO_RESTART=0)."""
    env = os.environ if environ is None else environ
    raw = str(env.get(AGAIN_JOIN_SWITCH, '')).strip()
    if raw:
        return raw == '1'
    zr = str(env.get(ZERO_RESTART_SWITCH, '')).strip()
    if zr:
        return zr == '1'
    return True


def inplace_on(environ=None):
    # On unless X4MP_INPLACE=0. 0.26.5.4 / 0.26.5.5 had it off (a kept joiner's X4 crashed in its first save of the next
    # round: the first session's script groups in X4's process-wide list; the gate detaches them at the take since
    # 0.26.5.5, lockstep_again_values.h). 0.26.5.6 rc2 / rc3 had it off again (after resyncs in place the PCs' X4 numbered
    # build tasks differently: a cancel found its task on one PC only); rc4: on again, the order and account ID maps made
    # the same at every load and CancelConstruction naming its task by place (lockstep_id_maps.h, proven live with a
    # control, 12 Dec). Off: a resync closes this PC's X4 and brings it back; its session's config still names the kit's
    # switches (inplace_lines: the same on every PC of a game, whatever one PC's switch says).
    return str((os.environ if environ is None else environ).get(INPLACE_SWITCH, '1')).strip() != '0'


def inplace_lines(left):
    """The session config's in-place lines: the kit's three switches (every session of the release, the same on every
    PC, X4MP_INPLACE=0 or not: the gate's ID table work at a session's start and stop follows them, so one PC without
    them would play a different session) and the words' count of continued games left in this X4
    (native_gate_inplace_left: words only; 0 while in place is off on this PC: inplace_prepare)."""
    return (f'X4LAN_CONFIG.native_gate_again = {INPLACE_COPIES}\n'
            'X4LAN_CONFIG.native_gate_again_evict = true\n'
            'X4LAN_CONFIG.native_gate_again_release_players = true\n'
            + (f'X4LAN_CONFIG.native_gate_inplace_left = {int(left)}\n' if left > 0 else ''))


def copy_name(n, native_so=False):
    return f'libx4lan_gate_64_{n}.so' if native_so else f'x4lan_gate_64_{n}.dll'


def make_copies(target, log=print, played=None):
    """Provision missing gate library copies lazily beside the primary gate (never overwrites one X4 may have loaded):
    only ensures `played + 1` and `played + 2` (clamped to 2..INPLACE_COPIES+1) exist instead of copying all
    INPLACE_COPIES upfront. Supports both Windows/Proton x4lan_gate_64.dll and native Linux libx4lan_gate_64.so.
    True when every needed copy is there."""
    from . import linuxplat
    native = Path(target) / 'native'
    use_so = linuxplat.is_native_linux() or ((native / 'libx4lan_gate_64.so').is_file() and not (native / 'x4lan_gate_64.dll').is_file())
    gate_lib = native / ('libx4lan_gate_64.so' if use_so else 'x4lan_gate_64.dll')
    if not gate_lib.is_file():
        return False
    base = 1 if played is None else max(1, int(played))
    needed = [n for n in (base + 1, base + 2) if 2 <= n <= INPLACE_COPIES + 1]
    if not needed:
        return True
    made = 0
    lib_size = gate_lib.stat().st_size
    for n in needed:
        copy = native / copy_name(n, native_so=use_so)
        if copy.is_file() and copy.stat().st_size == lib_size:
            continue
        part = copy.with_name(copy.name + '.part')
        shutil.copyfile(gate_lib, part)
        part.replace(copy)
        made += 1
    if made:
        kind = 'gate .so' if use_so else 'gate DLL'
        log(f'lobby: {made} {kind} copy/copies made for the resyncs in place (copy {", ".join(map(str, needed))}; '
            f'up to {INPLACE_COPIES} in all)')
    return all((native / copy_name(n, native_so=use_so)).is_file() for n in needed)


def log_size(path):
    try:
        return Path(path).stat().st_size
    except OSError:
        return 0


def log_has(path, text, start=0):
    """True when the log at `path` has `text` after byte `start`."""
    return log_find(path, text, start) is not None


def log_find(path, text, start=0):
    """The byte offset just after the first `text` in the log at `path` after byte `start`, or None."""
    try:
        with open(path, 'rb') as f:
            f.seek(start)
            data = f.read()
    except OSError:
        return None
    at = data.find(text.encode())
    return None if at < 0 else start + at + len(text.encode())


class LogScan:
    """log_find for a wait that asks again and again: each call reads only the bytes the log gained since the last one
    (19 Dec: host_end_seen read the round's whole log, 100+ MB, every 0.5 s). `text` may be one string or a tuple of
    strings; find() -> the byte offset just after the earliest match after `start` (recording `matched`), or None."""
    def __init__(self, path, text, start=0):
        needles = (text,) if isinstance(text, str) else tuple(text)
        self.path, self.texts, self.pos, self.found = path, tuple(t.encode() for t in needles), int(start or 0), None
        self.text = self.texts[0] if self.texts else b''
        self.matched = None
        self.max_len = max((len(t) for t in self.texts), default=0)
        self.keep = b''

    def find(self):
        if self.found is not None:
            return self.found
        try:
            with open(self.path, 'rb') as f:
                f.seek(self.pos)
                data = f.read()
        except OSError:
            return None
        if not data:
            return None
        window = self.keep + data
        best = None
        for needle in self.texts:
            at = window.find(needle)
            if at >= 0 and (best is None or at < best[0]):
                best = (at, needle)
        if best is not None:
            at, needle = best
            self.matched = needle.decode()
            self.found = self.pos - len(self.keep) + at + len(needle)
            return self.found
        self.pos += len(data)
        self.keep = window[-(self.max_len - 1):] if self.max_len > 1 else b''
        return None


def read_from(path, start=0):
    """The log at `path` from byte `start` as text ('' when it cannot be read)."""
    try:
        with open(path, 'rb') as f:
            f.seek(start)
            return f.read().decode('utf-8', 'replace')
    except OSError:
        return ''


@dataclass(frozen=True)
class Form:
    """What this lane's X4 runs: the Multiplayer page alone (overlay None), or a session's overlay in lobby form with its
    save staged."""
    overlay: Path | None = None
    snapshot: Path | None = None
    clients: int = 0
    # X4 stands on the page with it and no game is under way: its save is not in X4's folder (LobbyGame.save_there), where
    # X4's own menu would list it, and as the newest its Continue would find it instead of the player's own
    waits: bool = dataclasses.field(default=False, compare=False)

    def same(self, other):
        if other is None:
            return False
        return (resolved(self.overlay), resolved(self.snapshot)) == (resolved(other.overlay), resolved(other.snapshot))

    def seed(self):
        return session.snapshot_seed(self.snapshot) if self.snapshot else session.SESSION_SEED


def resolved(path):
    return str(Path(path).resolve()).lower() if path else ''


def other_mods(lobby_game):
    """Why the running X4 must start again for the game's mods, or None: it reads its extensions, and what their menus keep
    on the PC, only at its start."""
    if mods.key() != lobby_game.mods_key:
        return 'the game\'s mods are not the ones this X4 started with'
    return modoptions.start_again_why(profile.profile_dir(lobby_game.profile_id))


# What an overlay installed in lobby form has that X4 reads when the session starts, not when X4 starts: the page runs
# the overlay's ui files from the extension folder (loadfile), the probe loads the gate DLL (package.loadlib) and the
# staged save (LoadGame save_009), config.lua is written then, and the launcher's own files are not X4's. md/,
# aiscripts/ and libraries/ X4 reads again at every load too (reports/INPLACE-STUDY-20261126.txt 2.1); what it fixes
# at its start is the extension set with its load order and the patch paths it has found missing (LobbyGame.refusal).
RUNTIME_PREFIXES = ('ui/', 'native/')
LAUNCHER_FILES = frozenset(('play-recipe.json', 'session.json', 'player-identity-plan.json', 'ui.xml.files',
                            'x4lane-manifest.json'))
NOT_COPIED = frozenset(('x4lane-manifest.json', 'ui.xml.files', 'ui/config.lua.append'))   # as extension.compose


GAME_EXTENSIONS_ROW = "lobby: X4's extensions for this game: "   # + the view's extension folders (reportsummary reads it)
PLOT_COPY_PREFIX = 'md/x4lan_plot_'   # the per-player copies of stock plots (extension.plot_copies) a form writes
PLACEHOLDER = '<?xml version="1.0" encoding="utf-8"?>\n<diff/>\n'   # a patch that changes nothing
ROOT_TAG = re.compile(rb'<([A-Za-z_][\w.-]*)')


def overlay_install_files(overlay):
    """The overlay's files as compose installs them (relative paths), but the launcher's own and the ui file list."""
    overlay = Path(overlay)
    return {path.relative_to(overlay).as_posix() for path in overlay.rglob('*')
            if path.is_file() and path.relative_to(overlay).as_posix() not in NOT_COPIED}


def root_tag(path):
    """The first element of an XML file (comments and the declaration skipped), or ''."""
    head = Path(path).read_bytes()[:8192]
    head = re.sub(rb'<\?.*?\?>|<!--.*?-->', b'', head, flags=re.S)
    match = ROOT_TAG.search(head)
    return match.group(1).decode('ascii', 'replace') if match else ''


def starts_late_ok(name, path, loaded_once=False):
    """A file X4 finds when it is put into the extension after X4 started: anything X4 reads only when the session
    starts (ui/, native/, the launcher's files), a new MD script (md/, not a <diff>: listed live), an MD patch
    before any game has loaded (not cached in g_FileIO+0xc0 before the first load; once a game or capture has loaded,
    an MD <diff> patch not in start_files is fail-closed because g_FileIO+0xc0 cached its absence), and a new AI script
    (aiscripts/, not a <diff>: listed live). Not: a patch of an AI script, a library, or another extension's file
    (their paths are looked up, and a missing one is remembered)."""
    if name.startswith(RUNTIME_PREFIXES) or name in LAUNCHER_FILES or '/' not in name and not name.endswith('.xml'):
        return True
    parts = name.split('/')
    if parts[0] == 'md' and len(parts) == 2:
        if not loaded_once:
            return True
        try:
            return root_tag(path) != 'diff'
        except OSError:
            return False
    if parts[0] == 'aiscripts' and len(parts) == 2:
        try:
            return root_tag(path) != 'diff'
        except OSError:
            return False
    return False


LAST_FORM = 'last-played.json'   # in the kit's sessions folder: the game this kit played last (LobbyBackend.note_played)

# Every stock base and DLC start-story script path (tools/dev/native_gate_session_start.py story_files): empty <diff/>
# placeholders are placed at startup so hosting/joining any story start after a non-story start needs 0 restarts.
STOCK_STORY_PATCH_PATHS = (
    'md/gs_boso.xml',
    'md/gs_discover.xml',
    'md/gs_fight.xml',
    'md/gs_intro.xml',
    'md/gs_scientist.xml',
    'md/gs_trade.xml',
    'md/gs_tutorial.xml',
    'md/gs_workshop.xml',
    'extensions/ego_dlc_boron/md/gs_boron1.xml',
    'extensions/ego_dlc_boron/md/gs_boron2.xml',
    'extensions/ego_dlc_mini_01/md/gs_hyperion.xml',
    'extensions/ego_dlc_mini_02/md/gs_dlc_mini_02.xml',
    'extensions/ego_dlc_pirate/md/gs_pirate1.xml',
    'extensions/ego_dlc_pirate/md/gs_pirate2.xml',
    'extensions/ego_dlc_split/md/gs_split1.xml',
    'extensions/ego_dlc_split/md/gs_split2.xml',
    'extensions/ego_dlc_terran/md/gs_terran1.xml',
    'extensions/ego_dlc_terran/md/gs_terran2.xml',
)


def story_overlay(overlay):
    """True for a story session's overlay: X4 loads its extension after the DLCs (extension.CONTENT_STORY)."""
    return bool(overlay) and (Path(overlay) / extension.STORY_MD).is_file()


def release_patch_paths():
    """Every patch path of this release's sessions that X4 may look up: ALL paths in native_gate_defaults.MD_PATCHES
    (including md/*.xml, since g_FileIO+0xc0 negatively caches missing md/*.xml paths after the first game load) plus
    all stock base and DLC start-story patch paths (extensions/ego_dlc_*/md/gs_*.xml). LobbyGame.launch and
    steamplay.write_menu put an empty <diff/> at each missing path before X4 starts."""
    dev = str(session.ROOT / 'tools/dev')
    if dev not in sys.path:
        sys.path.insert(0, dev)
    import native_gate_defaults
    return tuple(sorted(set(native_gate_defaults.MD_PATCHES) | set(STOCK_STORY_PATCH_PATHS)))


def start_manifest(target, names):
    """{name: sha256} of the extension's files X4 reads only at its start (starts_late_ok says no): what an X4 started
    with (LobbyGame.note_start), compared at every take in place (started_with_refusal)."""
    out = {}
    for name in sorted(names):
        path = Path(target) / name
        if starts_late_ok(name, path):
            continue
        try:
            out[name] = hashlib.sha256(path.read_bytes()).hexdigest()
        except OSError:
            pass
    return out


def session_start_files(view):
    """{name: text} of the files every session's extension gets that do not come from its overlay and that X4 reads only
    at its start: the figure macros (extension.figure_macros, made from this view's game files; none without catalogs)."""
    text = extension.figure_macros_text(view)
    return {extension.FIGURE_MACROS: text} if text else {}


MODS_NOTICE_S = 8   # GETMODS: the page says this long why X4 closes (Cancel keeps it)
MODS_NOTICE = (f'This X4 closes now. Your own X4 starts once, fetches the mods and closes again; then {MOD_NAME} comes '
               'back here. It takes a few minutes.')
START_FILES_RESTART = 'X4 restarts once to load this game\'s files'   # the page's line (restart_why) for the guard


def started_with_refusal(start_hashes, view):
    """The guard of a take in place: the files a session needs that X4 reads only at its start (session_start_files)
    against the ones this X4 started with (start_hashes: start_manifest at its start). Any difference (a file missing,
    one more, other bytes): why X4 starts again with the session, never a silent mismatch (18 Dec: a page-started
    joiner without the figure macros took a fresh game in place and split at step 1800). None when equal."""
    needed = {name: hashlib.sha256(text.encode('utf-8')).hexdigest() for name, text in session_start_files(view).items()}
    names = set(needed) | {name for name in start_hashes if name == extension.FIGURE_MACROS}
    differ = sorted(name for name in names if needed.get(name) != start_hashes.get(name))
    if differ:
        return f'{START_FILES_RESTART} ({", ".join(differ)}: read only when X4 starts)'
    return None


def add_placeholders(target, names=None):
    """An empty <diff/> (PLACEHOLDER: changes nothing) at every release patch path the extension `target` lacks; the
    names written. X4 then knows the path exists, and a session's patch put there later is read at its load
    (reports/INPLACE-STUDY-20261126.txt 2.1: measured with libraries/wares.xml)."""
    added = []
    for name in release_patch_paths() if names is None else names:
        path = Path(target) / name
        if path.exists():
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(PLACEHOLDER, encoding='utf-8')
        added.append(name)
    return added


def install_page_only(extensions, show=False, single=False, pipe=None):
    """The extension of an X4 that waits on the Multiplayer page without a session (a release kit): the base files,
    the page, an empty lobby config, and the files every session gets that do not depend on the session and that X4
    reads only at its start: the figure macros of every start (extension.figure_macros, as compose writes them). A
    session taken in place then plays with the very files of an X4 started with it (18 Dec: without the figure macros a
    joiner's figure bodies took other created IDs and every fresh game split at step 1800)."""
    target = Path(extensions) / extension.EXTENSION_ID
    if target.exists():
        raise SystemExit(f'{target} already exists')
    shutil.copytree(extension.BASE, target)
    extension.figure_macros(target, Path(extensions).parent)
    shutil.copyfile(lobby.LOBBY_LUA, target / lobby.LOBBY_UI)
    (target / 'content.xml').write_text(extension.content_text(), encoding='utf-8')
    (target / 'ui.xml').write_text(extension.ui_xml([*extension.BASE_UI, lobby.LOBBY_UI]), encoding='utf-8')
    (target / 'ui' / 'config.lua').write_text(lobby.lobby_config([], show, netplay=True, single=single, pipe=pipe), encoding='utf-8')
    (target / 'lobby').mkdir()
    return target, []


class LobbyGame:
    """This lane's X4 (see the module text): started in its view and profile, started again with another session."""
    hosted_rows = False   # a release's launcher: its games have the thinner log (session.log_rows_line)

    def __init__(self, o, install, view, lane, run_dir, record, save_record, log):
        self.o = o
        self.install = install
        self.view = view
        self.lane = lane
        self.profile_id = profile.PROFILES[lane - 1]
        self.log_name = f'x4ls-c{lane}.log'
        self.run_dir = run_dir
        self.record = record
        self.save_record = save_record
        self.log = log
        self.lock = threading.RLock()
        self.proc = None
        self.form = None
        self.target = None
        self.files = []
        self.generation = 0
        self.started_at = None     # when the X4 of this generation was started (its log is read from then: lobby.Request)
        self.spawn_t0 = None       # monotonic start of X4 spawn (perflog launch.x4_spawn_to_lobby_ready)
        self.menu_logged = False
        self.busy = False      # stopped or starting on purpose: its exit is not the player closing X4
        self.started_once = False
        self.start_files = set()   # the extension's files when X4 started (note_start)
        self.start_hashes = None   # {name: sha256} of its start-only files then (start_manifest; None: not started yet)
        self.form_files = set()    # the files of the form it runs now (its overlay's, its plot copies)
        self.story = False
        self.seed = session.SESSION_SEED
        self.leave = ()            # the installed DLCs this X4's view leaves out (its form's save was made without them)
        self.mods_key = ''         # the game's mods this X4's view links (mods.key() at its start; '' none)
        self.played = 0            # the sessions this X4 process played (one gate DLL or copy each)
        self.foreign = False       # this X4 process made a capture's new game (same_x4_capture): see SAME_X4_KEEP_ENV
        self.ids_spent = False     # this X4 process refused its runtime IDs at a game's start (note_ids_refused)
        self.again = False         # kept from the last round (hand_over): its next session takes the next DLL copy
        self.join_again = False    # preserved `again` flag for drop-in join after inplace_prepare clears self.again
        self.capture_import_file = None   # customgamestart/<name>.xml written for same-X4 import_start capture
        self.log_from = None       # (generation, byte offset): this X4's log is read from there (a kept X4)
        self.requests_from = None  # (generation, byte offset): the page's requests count from there (a kept X4: its menu)
        self.own_game = False      # the player opened a game of his own in this X4 (over_again): it may be writing a save
        self.not_loaded = ()       # DLC packs whose folder this PC has and X4 does not run with, by X4's own word (x4_has)

    def view_dlcs(self):
        """{DLC id: version} actually linked into this X4's view/extensions, or None when no view exists."""
        view = getattr(self, 'view', None)
        if not isinstance(view, (str, os.PathLike)) or not (Path(view) / 'extensions').is_dir():
            return None
        return game.installed_dlcs(view)

    def x4_lacks(self, names):
        """X4 names packs it runs without (its start's rows, or a save it refuses)."""
        self.not_loaded = dlcs.clean({*getattr(self, 'not_loaded', ()), *names})

    def x4_has(self, here, off):
        """X4's own word on the packs (netplay.Backend.x4_has), against the ones its view gave it."""
        given = self.view_dlcs()
        if given is None:
            given = game.installed_dlcs(self.install)
        self.not_loaded = dlcs.not_loaded(given, set(here) - set(off), getattr(self, 'not_loaded', ()))
        return self.not_loaded

    def dlcs_left_out(self):
        """This PC's DLCs the running X4 does not have: its session (the one played last, which the page waits with) was made
        without them, or they came since it started. A new game made by this X4 would be without them too."""
        loaded, install = self.view_dlcs(), getattr(self, 'install', None)
        if loaded is None or not isinstance(install, (str, os.PathLike)):
            return ()
        return tuple(sorted(set(game.installed_dlcs(install)) - set(loaded)))

    def other_dlcs(self):
        """Why a new game made by the running X4 would have other DLCs than it should (this PC's without the ones the
        host turned off, dlcs.py), or None."""
        here, wanted = set(self.dlcs_left_out()), set(dlcs.off())
        install = getattr(self, 'install', None)
        if isinstance(install, (str, os.PathLike)):
            wanted &= set(game.installed_dlcs(install))
        if here - wanted:
            return f'this X4 runs without {game.dlc_names(sorted(here - wanted))}'
        if wanted - here and self.view_dlcs() is not None:
            return f'this X4 runs with {game.dlc_names(sorted(wanted - here))}'
        return None

    def _recipe_dlcs(self, overlay):
        if overlay is None:
            return None
        try:
            recipe = json.loads((Path(overlay) / netkit.RECIPE).read_text(encoding='utf-8'))
        except (OSError, ValueError, TypeError):
            return None
        dlcs = recipe.get('dlcs') if isinstance(recipe, dict) else None
        return dlcs if isinstance(dlcs, dict) else None

    def leave_out(self, form):
        """The installed DLCs X4 leaves out for this form: the ones its save (or overlay play-recipe.json 'dlcs' when
        snapshot is absent, e.g. early hot-join) was made without (game.leave_out_for / game.leave_out_used). A save
        that uses a DLC this PC does not run still leaves out any extra installed DLCs not in that save."""
        say = lambda text: self.log(f'lobby: {text}')
        if not form.snapshot and form.overlay is None:   # the page alone: as the next new game here (dlcs.py)
            return dlcs.left_out(game.installed_dlcs(self.install))
        try:
            if form.snapshot:
                leave = game.leave_out_for(form.snapshot, self.install, say)
                if leave or game.save_dlcs(form.snapshot) is not None:
                    return leave
            recipe_dlcs = self._recipe_dlcs(form.overlay)
            if recipe_dlcs is not None:
                return game.leave_out_used(recipe_dlcs, self.install, Path(form.overlay).name, say)
            return ()
        except SystemExit as error:
            self.log(f'lobby: {error}')
            used = game.save_dlcs(form.snapshot) if form.snapshot else self._recipe_dlcs(form.overlay)
            if used is not None:
                _, extra, _ = game.dlc_mismatch(used, game.installed_dlcs(self.install))
                return tuple(extra)
            return ()

    @property
    def log_path(self):
        return profile.profile_dir(self.profile_id) / self.log_name

    def runs(self, form):
        """This X4 runs that session. The same paths alone do not say so: an X4 started anew waits with the game played last,
        and that game's mods come only with the join."""
        with self.lock:
            return self.proc is not None and self.proc.poll() is None and form.same(self.form) and other_mods(self) is None

    def exited(self):
        with self.lock:
            return self.proc is not None and self.proc.poll() is not None and not self.busy

    def single(self):
        """Steam's Play started this X4 through X4 Online: its page offers Single-player."""
        return bool(getattr(self.o, 'single_player_mark', None))

    def open(self):
        """True while this lane's X4 runs (the player looks at it)."""
        with self.lock:
            return self.proc is not None and self.proc.poll() is None

    def hold(self, why='it is held while a session is made'):
        """Close X4 for a while (a session is being made); start() brings it back."""
        with self.lock:
            self.busy = True
            self.stop_process(why)

    def take(self, form):
        """The running X4 takes another session without a restart: every file of its overlay into the installed extension
        (md/, aiscripts/ and libraries/ too: X4 reads them again at every load, reports/INPLACE-STUDY-20261126.txt 2.1),
        the previous form's own files out again, its file list into the lobby config, its seed (force_seed) and its save
        staged. Refused (and X4 starts again) only for what X4 does fix at its start: a patch path it had not got then
        (refusal), the extension's load order (a story session's content.xml), a seed it cannot be told. True when done."""
        with self.lock:
            if self.proc is None or self.proc.poll() is not None or self.target is None or form.overlay is None:
                return False
            overlay = Path(form.overlay)
            why = self.take_refusal(form)
            if why is not None:
                self.log(f'lobby: X4 starts again for the session {overlay.name}: {why}')
                return False
            try:
                files = self.install_in_place(overlay, form.seed())
                lobby.write_atomic(self.target / 'ui' / 'config.lua',
                                   lobby.lobby_config(files, self.o.show, False, netplay=True, single=self.single()))
                if form.snapshot:
                    self.stage(form.snapshot)
            except Exception as error:   # noqa: BLE001 - a file X4 holds open (a loaded DLL), a seed not taken, any other
                self.log(f'lobby: X4 starts again for the session {overlay.name}: {type(error).__name__}: {error}')
                return False
            self.files = files
            self.form = form
            self.log_extensions()
            self.log(f'lobby: X4 pid {self.proc.pid} takes the session {overlay.name} in place: no restart')
            rejoin.resync_step(self.log, 'in_place')
            return True

    def take_refusal(self, form):
        """Why the running X4 cannot take this form in place (take: X4 then starts again with it), or None. Reads only:
        what the page says before such a restart (restart_why) is what take decides."""
        try:
            why = self.refusal(Path(form.overlay), form.seed())
            want_leave = self.leave_out(form) if why is None else ()
            if why is None and want_leave != self.leave:   # the DLCs X4 runs are fixed at its start
                why = 'the session\'s save was made with other DLCs than this X4 runs'
            if why is None:
                loaded = self.view_dlcs()
                install = getattr(self, 'install', None)
                if loaded is not None and isinstance(install, (str, os.PathLike)):
                    expected = set(game.installed_dlcs(install)) - set(want_leave)
                    if set(loaded) != expected:
                        why = 'the session\'s save was made with other DLCs than this X4 runs'
            if why is None:
                why = other_mods(self)
        except Exception as error:   # noqa: BLE001 - any failure: X4 starts again with the session, said
            why = f'the session could not be read ({type(error).__name__}: {error})'
        return why

    def restart_why(self, form):
        """Why X4 must close and start again for this form, or None (it runs it already, it takes it in place, or no X4
        runs here: then X4 only starts)."""
        with self.lock:
            if self.proc is None or self.proc.poll() is not None or form.overlay is None or self.runs(form):
                return None
            if self.target is None:
                return 'this X4 cannot take a session in place'
            return self.take_refusal(form)

    def refusal(self, overlay, seed):
        """Why this X4 cannot take the overlay in place, or None. X4 fixes at its start only the set of enabled
        extensions with their load order (content.xml) and the patch paths it found missing (its negative existence
        cache, INPLACE-STUDY 2.1): a file of the overlay this X4 did not have when it started is fine as a new MD script or
        an MD patch (MD is listed live at every load; an MD patch path is not cached by the start menu's game, measured)
        and as a new AI script, not as a patch elsewhere (aiscripts/, libraries/, a story's patches of other
        extensions). The seed is told (force_seed) when it differs."""
        if getattr(self, 'ids_spent', False):
            return IDS_SPENT
        if getattr(self, 'foreign', False) and not same_x4_keep():
            return FOREIGN_UNIVERSE
        story = (overlay / extension.STORY_MD).is_file()
        if story != self.story and not extension.one_order():   # one order: every X4 of this release loads it so
            return ('a story session needs X4 to load this extension after the DLCs (content.xml, read at its start)'
                    if story else 'this X4 started with a story session\'s load order')
        hashes = getattr(self, 'start_hashes', None)   # None: a test's bare game (note_start never ran)
        if hashes is not None:
            why = started_with_refusal(hashes, self.view)
            if why is not None:
                return why
        loaded_once = bool(getattr(self, 'played', 0) or getattr(self, 'foreign', False))
        for name in sorted(overlay_install_files(overlay)):
            if name not in self.start_files and not starts_late_ok(name, overlay / name, loaded_once=loaded_once):
                return f'{name} is a patch path this X4 did not have when it started'
        if int(seed) != self.seed and not self.can_force_seed():
            return 'the session has another seed, and this X4 cannot be told it'
        return None

    def install_in_place(self, overlay, seed):
        """The overlay's files (and its plot copies) into the extension, the previous form's own ones out (a patch path X4
        had at its start becomes a placeholder <diff/>: X4 knows it exists), the seed told. The overlay's ui files."""
        if int(seed) != self.seed:
            self.force_seed(int(seed))
            self.seed = int(seed)
        wanted = overlay_install_files(overlay)
        for name in sorted(wanted):
            source, installed = overlay / name, self.target / name
            if installed.is_file() and filecmp.cmp(source, installed, shallow=False):
                continue
            installed.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, installed)
        # The running form's plot copies out before the new ones are written (copies.write never writes over a file): two
        # story sessions one after the other have the same copy names, so without this every take between them (the
        # host's and a joiner's resync in place, a Continue after a story game) was refused and X4 started again (11 Dec,
        # the owner's Continue: 25 s). An MD file is listed live at every load (starts_late_ok).
        for name in sorted(self.form_files):
            if name.startswith(PLOT_COPY_PREFIX) and name not in wanted:
                (self.target / name).unlink(missing_ok=True)
        # extension.plot_copies names its files relative to the extension (copies.write): resolved, they were the
        # launcher's working folder's (a ValueError out of take, hidden until now behind the refusal above)
        generated = {(Path(path).resolve().relative_to(self.target.resolve()) if Path(path).is_absolute() else Path(path)).as_posix()
                     for path in extension.plot_copies(overlay, self.target, self.view) or ()}
        new_form = wanted | generated | set(modfirsts.write(self.target))
        self.drop_files(self.form_files - new_form)
        self.form_files = new_form
        return lobby.overlay_files(overlay)

    def drop_files(self, names):
        """The installed form files `names` out of the extension: a base file back, a patch path X4 knew at its start a
        placeholder, any other removed."""
        for name in sorted(names):
            path = self.target / name
            if not path.is_file():
                continue
            if (extension.BASE / name).is_file():   # the base's own file, which the previous overlay had replaced
                shutil.copyfile(extension.BASE / name, path)
            elif name in self.start_files and not starts_late_ok(name, path, loaded_once=True):
                path.write_text(PLACEHOLDER, encoding='utf-8')   # X4 knows this path: it stays, and does nothing
            else:
                path.unlink()

    # X4MP_HOST_SAME_X4 (host-norestart-1): the capture of a new session by this X4 itself (LobbyBackend.same_x4_capture)
    def capture_refusal(self, overlay, seed):
        """Why this X4 cannot make the capture of the capture overlay `overlay` itself, or None: what a take refuses
        (the load order, a patch path X4 did not have at its start, a seed it cannot be told) and other mods."""
        with self.lock:
            if self.proc is None or self.proc.poll() is not None:
                return 'no X4 of this lobby runs'
            if self.target is None:
                return 'this X4 cannot take files in place'
            try:
                why = self.refusal(Path(overlay), int(seed))
            except Exception as error:   # noqa: BLE001 - any failure: the capture X4 of before makes it
                return f'the capture could not be read ({type(error).__name__}: {error})'
            if why is None:
                why = other_mods(self)
            if why is None:
                why = self.other_dlcs()   # a new game has every DLC of this PC but the ones the host turned off
            return why

    def capture_install(self, overlay, gamestart, seed, tail='', import_start=None):
        """The capture overlay's files into the running extension (the previous form's own ones out), its seed told,
        and ui/config.lua the capture's: a session config, so the page's Lua runs its files at the 'capture' phase and
        again in the new game's UI; x4ls_autostart starts the new game from the start menu (with x4ls_autostart_import
        when slot 1 has a custom start card)."""
        with self.lock:
            files = self.install_in_place(Path(overlay), int(seed))
            shutil.copyfile(Path(session.__file__).with_name('autostart.lua'), self.target / CAPTURE_AUTOSTART)
            self.form_files.add(CAPTURE_AUTOSTART)
            import_line = ''
            if import_start:
                name, xml_text = str(import_start[0]), str(import_start[1])
                if not name or '/' in name or '\\' in name or '..' in name:
                    raise ValueError(f'unsafe import_start name: {name!r}')
                missing = self.unknown_plans(import_start[2]) if len(import_start) > 2 else []
                if missing:   # declined: the capture X4 starts with them in its profile
                    raise ValueError(f'{len(missing)} building plan(s) of this start are not in the multiplayer profile')
                folder = profile.profile_dir(self.profile_id) / 'customgamestart'
                folder.mkdir(parents=True, exist_ok=True)
                xml_path = folder / f'{name}.xml'
                xml_path.write_text(xml_text, encoding='utf-8')
                self.capture_import_file = xml_path
                import_line = f'X4LAN_CONFIG.x4ls_autostart_import = "{name}"\n'
            tail = (f'X4LAN_CONFIG.x4ls_autostart = "{gamestart}"\n' + (tail or '')
                    + import_line
                    + 'X4LAN_CONFIG.native_gate_snapshot_menu_after = true\n')
            text = (extension.config_text(overlay, 1, 0, '0' * 32, 1, profile_id=self.profile_id, config_tail=tail)
                    + f'X4LAN_CONFIG.lobby = {{files = {lobby.lua_list([*files, CAPTURE_AUTOSTART])}, session = true}}\n')
            lobby.write_atomic(self.target / 'ui' / 'config.lua', text)
            self.form, self.files = None, []   # the form it ran is gone from the extension: the next session is a take

    def unknown_plans(self, plans):
        """The building plans of a start (the text of a <plans> file) this X4 does not have: it read its profile's own ones
        at its start and saves those drawn in it there; one of another profile is not added to it."""
        from . import customstarts
        try:
            own = customstarts.plan_contents((profile.profile_dir(self.profile_id) / profile.STATION_PLANS)
                                             .read_text(encoding='utf-8', errors='replace'))
        except (customstarts.CardError, OSError):
            own = {}
        return sorted(name for name, body in customstarts.plan_contents(plans).items() if own.get(name) != body)

    def capture_back(self):
        """The page's config back: the capture's Lua leaves the new game for the start menu once it reads it."""
        with self.lock:
            if self.target is not None:
                lobby.write_atomic(self.target / 'ui' / 'config.lua', lobby.lobby_config(
                    [], self.o.show, False, netplay=True, single=self.single(),
                    pipe=PREVIEW_PIPE if getattr(self.o, 'preview_pipe', False) else None))

    def capture_clear(self):
        """The capture's files out of the extension (X4 is back in its start menu)."""
        with self.lock:
            if self.target is not None:
                self.drop_files(self.form_files)
                self.form_files = set()
            import_file = getattr(self, 'capture_import_file', None)
            if import_file is not None:
                Path(import_file).unlink(missing_ok=True)
                self.capture_import_file = None

    # A capture X4 beside this one (host-norestart-1): the page's X4 waits in its start menu, and most of its working set
    # can go to the page file while it waits (its commit stays charged: only RAM is given back).
    def trimmable(self):
        """Bytes of RAM this X4 can give back while it waits on the page (its working set less TRIM_KEEP_GIB), or 0."""
        with self.lock:
            if self.proc is None or self.proc.poll() is not None:
                return 0
            pid = self.proc.pid
        used = netkit.process_memory(pid)
        return max(0, int(used['ws']) - netkit.TRIM_KEEP_GIB * (1 << 30)) if used else 0

    def trim(self):
        """This X4's working set emptied (Windows' EmptyWorkingSet / SetProcessWorkingSetSizeEx; this lobby's own X4
        process only). Its pages come back as it touches them again."""
        with self.lock:
            if self.proc is None or self.proc.poll() is not None:
                return False
            pid = self.proc.pid
        before = netkit.process_memory(pid)
        done = netkit.empty_working_set(pid)
        if not done and sys.platform == 'win32' and pid:
            done = _empty_working_set_win32(pid)
        after = netkit.process_memory(pid)
        if before and after:
            self.log(f'host: page X4 pid {pid} working set {before["ws"] / (1 << 30):.1f} -> {after["ws"] / (1 << 30):.1f} GB'
                     f' (trimmed: {"yes" if done else "no"})')
        return done

    def can_force_seed(self):
        return sys.platform == 'win32'

    def force_seed(self, seed):
        """This X4 loads the session with this seed, as -seed: gives (x4mem.force_seed: pinned build only)."""
        from . import x4mem
        try:
            x4mem.force_seed(self.proc.pid, self.view / 'X4.exe', seed, log=self.log)
        except x4mem.Refused as error:
            raise SystemExit(f'its seed cannot be told ({error})') from None

    def take_join(self, overlay, slot, port, token, clients, relay_host, seed, window=None, adaptive=False, snapshot=None):
        """A drop-in join played by this X4 without a restart (session.join_running): either an early joiner's overlay
        (save staged later by hotjoin.EarlyJoin) or a late hot-joiner's overlay + save (snapshot staged immediately).
        False, with nothing changed, when it cannot."""
        with self.lock:
            if self.proc is None or self.proc.poll() is not None or self.target is None:
                return False
            overlay = Path(overlay)
            try:
                why = self.refusal(overlay, seed)
                if why is None:
                    join_form = Form(overlay, Path(snapshot) if snapshot is not None else None, clients)
                    want_leave = self.leave_out(join_form)
                    if want_leave != self.leave:
                        why = "the session's save was made with other DLCs than this X4 runs"
                    else:
                        loaded = self.view_dlcs()
                        install = getattr(self, 'install', None)
                        if loaded is not None and isinstance(install, (str, os.PathLike)):
                            expected = set(game.installed_dlcs(install)) - set(want_leave)
                            if set(loaded) != expected:
                                why = "the session's save was made with other DLCs than this X4 runs"
                if why is None and mods.key() != self.mods_key:
                    why = "the game's mods are not the ones this X4 started with"
            except Exception as error:   # noqa: BLE001 - any failure: the hot join's own X4, said
                why = f'the joiner\'s overlay could not be read ({type(error).__name__}: {error})'
            if why is not None:
                self.log(f'lobby: the drop-in join starts X4 again: {why}')
                return False
            try:
                files = self.install_in_place(overlay, seed)
                if snapshot is not None:
                    profile.stage(self.profile_id, Path(snapshot), game=self.view)
                config = lobby.session_config(overlay, files, slot, port, token, clients, self.profile_id, None, relay_host,
                                              adaptive=bool(adaptive), window=window,
                                              chat_name=player_name(self.o, self.profile_id)[0] or None,
                                              chat_keys=own_chat_lines(self.o, self.profile_id, self.log),
                                              timelines=timelines.own_line(self.log), hosted_rows=self.hosted_rows)
                # the in-place switches, as every session of the release (the host's too): with them the probe of a kept
                # X4 takes its next gate DLL copy (J4 14 Dec: without them the spent copy refused the join)
                config += inplace_lines(int(getattr(self, 'inplace_left', 0) or 0))
                config += foreign_lines(self, again=getattr(self, 'join_again', False)) + getattr(self, 'split_sides', '')
                self.join_again = False
                if mods.borrowed():
                    modoptions.plays_borrowed(profile.profile_dir(self.profile_id))
                lobby.write_atomic(self.target / 'ui' / 'config.lua', config)
            except Exception as error:   # noqa: BLE001 - any failure: the hot join's own X4, said
                self.log(f'lobby: the drop-in join starts X4 again: {type(error).__name__}: {error}')
                return False
            self.files = files
            self.form = Form(overlay, Path(snapshot) if snapshot is not None else None, clients)
            self.log_extensions()
            self.log(f'lobby: X4 pid {self.proc.pid} plays the drop-in slot {slot} in place: no restart')
            return True

    def start(self, form):
        """X4 with this form: the view made again, the extension installed, the profile wiped and staged."""
        spawn_t0 = time.monotonic()
        was_open = False
        with self.lock:
            self.busy = True
            was_open = self.proc is not None and self.proc.poll() is None
            try:
                what = f'the session {Path(form.overlay).name}' if form.overlay else 'the Multiplayer page'
                self.stop_process(f'it starts again with {what}')
                self.started_at = time.time()
                self.spawn_t0 = spawn_t0
                self.menu_logged = False
                self.played, self.again, self.log_from = 0, False, None   # a new X4 process: its own DLL first
                self.foreign = False
                self.ids_spent = False
                self.requests_from = None
                self.tried_again = False
                self.proc = self.launch(form)
                self.note_process()
                self.note_start(form)
                self.form = form
                self.generation += 1
                self.started_once = True
                self.log(f'lobby: X4 pid {self.proc.pid}, profile {self.profile_id}, view {self.view}: {what}')
                progress.event('x4_started', pid=self.proc.pid)
            except BaseException:
                self.busy = False
                raise
        if self.wait_start_menu() is False:
            return   # closed here on purpose (hold, another start): whoever closed it says what comes next
        menu_ms = (time.monotonic() - spawn_t0) * 1000.0
        perflog.record('launch', 'x4_spawn_to_start_menu', menu_ms, restart=was_open)
        if getattr(self.o, 'rejoin', None):
            perflog.record('resync', 'reload_or_restart_ms', menu_ms, inplace=False)
        progress.event('x4_menu')
        with self.lock:
            self.busy = False

    def note_start(self, form):
        """What X4 found when it started: the extension's files (its patch paths), its load order (a story session's
        content.xml), its seed; and which files are the form's own (taken out again when another form comes)."""
        self.start_files = {path.relative_to(self.target).as_posix() for path in self.target.rglob('*') if path.is_file()}
        self.start_hashes = start_manifest(self.target, self.start_files)
        self.story = bool(form.overlay) and (Path(form.overlay) / extension.STORY_MD).is_file()
        try:
            self.seed = form.seed()
        except (OSError, ValueError, SystemExit):   # a save without a readable header: unknown, told before a take
            self.seed = None
        own = overlay_install_files(form.overlay) if form.overlay else set()
        plots = {name for name in self.start_files if name.startswith(PLOT_COPY_PREFIX)}
        self.form_files = own | plots

    def launch(self, form):
        """The view made again, the extension installed (self.target, self.files), the profile wiped and staged, X4
        started: its process."""
        if self.view.exists():
            holders = game.view_holders(self.view)
            if holders:   # another session's live game on this lane's view (a hot join of the same PC): never removed
                raise SystemExit(f'{self.view} is in use by a running X4 (pid {", ".join(map(str, holders))}) of another '
                                 'session on this PC: start this lobby on another lane (--lane)')
            game.remove_view(self.view)
        self.leave = self.leave_out(form)
        listed = dlcs.shown_off(self.leave)   # off by the host's choice: X4's Extensions page still lists them
        game.create_view(self.install, self.view, leave_out=self.leave, **({'turned_off': listed} if listed else {}))
        if listed:
            self.log(f'lobby: X4 starts without {game.dlc_names(listed)}; its Extensions page lists them as off')
        self.mods_key = mods.key()
        if self.mods_key:
            self.log('lobby: X4 starts with the game\'s mods: ' + ', '.join(m['folder'] for m in mods.active_record()))
        if str(self.view) not in self.record['views']:
            self.record['views'].append(str(self.view))
        extensions = self.view / 'extensions'
        if form.overlay:
            self.target, self.files = lobby.install_lobby(form.overlay, extensions, form.clients, self.profile_id,
                                                          self.o.show, False, netplay=True, single=self.single())
        else:
            self.target, self.files = install_page_only(extensions, self.o.show, single=self.single(),
                                                        pipe=PREVIEW_PIPE if getattr(self.o, 'preview_pipe', False) else None)
        placed = add_placeholders(self.target)   # before X4 starts: any session of the release is then taken in place
        if placed:
            self.log(f'lobby: {len(placed)} empty patch file(s) for the sessions to come: {", ".join(placed)}')
        profile.prepare(self.profile_id, [*game.dlc_ids(self.view), extension.EXTENSION_ID], self.o.width,
                        self.o.height, None if form.waits else form.snapshot, own=lobby.own_settings(self.o),
                        game=self.view, disabled=self.leave)   # the player's own settings (ownsettings.py)
        if profile.last_note:
            self.log(f'lobby: {profile.last_note}')
        self.bring_back()
        # the extensions this X4 loads (its view's: the DLCs, ours, the game's mods; nothing else of the X4 folder): a
        # report's summary compares this row between the players (reportsummary GAME_EXTENSIONS_ROW), not the X4 folder's
        self.log_extensions()
        return self.spawn(form)

    def bring_back(self):
        """The player's own saves of earlier versions' days, once (profile.bring_back)."""
        runs = Path(self.run_dir).parent
        if lobby.own_settings(self.o) is None:
            return
        try:
            got = profile.bring_back(self.profile_id, runs, self.lane)
        except OSError as error:   # tried again at the next start
            self.log(f"lobby: the player's own saves of earlier runs: {type(error).__name__}")
            return
        if got is not None and any(got):
            self.log(f'lobby: own saves back={got[0]} from earlier runs, left={got[1]} in {runs}')

    def spawn(self, form):
        """X4 started in the view and with the profile that launch() has made ready: its process."""
        preview = bool(getattr(self.o, 'page_preview', None))
        # as before a play client's start: another session's launcher client may hold X4's instance mutex (one started
        # a moment ago, or one whose launcher keeps it), and X4 would then say "Game is already running" and quit (3 Dec:
        # a page preview beside other sessions' clients)
        session.release_beside({self.proc.pid} if getattr(self, 'proc', None) is not None else set(), self.log)
        steam_now = steamwhy.facts()   # an X4 that does not reach Steam: the log then says how both run
        if steam_now is not None:
            self.log(f'lobby: before X4 starts: {steamwhy.row(steam_now)}')
        proc = subprocess.Popen(session.client_command(self.view, self.profile_id, self.lane, form.seed()),
                                cwd=self.view, env=steam.client_environment(),
                                startupinfo=session.no_activate_startup() if preview and os.name == 'nt' else None)
        self.spawned_at = time.monotonic()
        session.full_speed(proc)
        fardrive.check(self.view, proc, self.log)
        if getattr(self.o, 'display', None) or preview:
            place_window(proc, self.o, keep_focus_away=preview)
        return proc

    def log_extensions(self):
        """Record the exact extensions exposed by this X4's view (called on launch and in-place takes so resync rounds
        keep session.extensions in summary.json) and warn loudly if any unexpected extension leaked into the view."""
        exts = mods.view_extensions(self.view)
        self.log(GAME_EXTENSIONS_ROW + ', '.join(exts))
        unexpected = mods.unexpected_view_extensions(self.view)
        if unexpected:
            self.log(f'lobby: WARNING unexpected extension(s) in view (not part of active game mods): {", ".join(unexpected)}')

    def wait_start_menu(self):
        """Until X4 stands in its start menu. False: this launcher itself closed that X4 before (a host whose new game began
        the moment X4 had started: 'X4 exited before its start menu' ended the launcher and the game, 26 Dec)."""
        proc = self.proc
        watch = menuwait.MenuWait(self.log, progress.menu_late, progress.load_asked, stuck=self.stuck_watch())
        with awake.begin(lambda: getattr(self, 'proc', None), self.log):   # minimized, X4 never gets there
            while True:
                try:
                    session.wait_for_log(self.log_path, 'Entering startmenu', proc, getattr(self, 'start_wait', START_MENU_WAIT_S),
                                         watch=watch)
                    break
                except menuwait.StartAgain as why:
                    watch.begin()
                    proc, first = self.start_anew(proc, why), proc
                    if proc is None:
                        self.log(f'lobby: X4 pid {first.pid} was closed here before its start menu')
                        return False
                except SystemExit:
                    second = self.start_again(proc) if getattr(self, 'closed_here', None) is not proc else None
                    if second is None and getattr(self, 'closed_here', None) is not proc:
                        raise
                    if second is None:
                        self.log(f'lobby: X4 pid {proc.pid} was closed here before its start menu')
                        return False
                    proc = second
        watch.over()
        self.log(f'lobby: released {instance.freed(proc.pid)} instance mutex handle(s)')
        return True

    def stuck_watch(self):
        """Linux: an X4 that never begins is started once more by itself (stuckstart)."""
        return stuckstart.StuckStart(self.profile_id, self.log) if sys.platform.startswith('linux') else None

    def note_process(self):
        """The X4 of this launcher in its record: whoever clears up behind it finds it."""
        self.record['pids'].append(self.proc.pid)
        lobby.stamp_pid(self.record, self.proc.pid)
        self.save_record()

    def start_again(self, proc):
        """Under Proton a start now and then ends after two to five seconds, with code 225 or 1 and before X4 has opened its
        log: Wine's services come up, X4 never begins, and nobody says why (five in some 3,500 starts of test games). Such a
        start is made once more, once: the new process; None when it was another end, the second one, or X4 was closed here."""
        code, log = proc.poll(), self.log_path
        if (sys.platform == 'win32' or self.tried_again or code not in NEVER_BEGAN_CODES or
                time.monotonic() - self.spawned_at > NEVER_BEGAN_S or log.is_file() and log.stat().st_size):
            return None
        time.sleep(NEVER_BEGAN_PAUSE_S)   # as between two X4 of one lane (end_process)
        with self.lock:
            if self.proc is not proc:
                return None
            self.tried_again = True
            self.proc = self.spawn(self.form)
            self.note_process()
            self.log(f'lobby: X4 pid {proc.pid} ended ({code}) before it began: started once more, pid {self.proc.pid}')
            progress.event('x4_started', pid=self.proc.pid)
            return self.proc

    def start_anew(self, proc, why):
        """An X4 that does not come to its start menu is ended and started once more, with the same view and profile
        (menuwait.StartAgain): the new process, or None when somebody here closed X4 meanwhile. Its log is kept."""
        with self.lock:
            if self.proc is not proc:
                return None
            self.log(f'lobby: X4 pid {proc.pid} is ended before its start menu and started again: {why}')
            if proc.poll() is None:
                session.kill(proc.pid)
                try:
                    proc.wait(30)
                except subprocess.TimeoutExpired:   # no second X4 beside it, on the same profile
                    raise SystemExit(menuwait.STAYS) from None
            if why.stood is not None:   # without Steam's container X4 is no child of the process started here any more
                session.kill(why.stood.x4, recorded_at=why.stood.created)
        stuckstart.clear_wine(why.stood, self.log)
        time.sleep(NEVER_BEGAN_PAUSE_S + why.pause_s)
        with self.lock:
            if self.proc is not proc:
                return None
            if self.log_path.is_file():
                out = self.run_dir / f'client{self.lane}-before{proc.pid}'
                menuwait.keep_log(self.log_path, out)
            self.proc = self.spawn(self.form)
            self.note_process()
            self.log(f'lobby: X4 pid {self.proc.pid}, started again')
            progress.event('x4_started', pid=self.proc.pid)
            return self.proc

    def stage(self, snapshot):
        profile.stage(self.profile_id, snapshot, game=self.view)

    def save_there(self, form):
        """A game begins with the session X4 waits with: its save goes into X4's folder now. False when it cannot."""
        with self.lock:
            if self.form is None or not self.form.waits:
                return True
            try:
                if form.snapshot:
                    self.stage(form.snapshot)
            except OSError as error:
                self.log(f'lobby: X4 starts again for the session: its save was not put into X4\'s folder: {error}')
                return False
            self.form = form
            return True

    def no_game(self):
        """X4 stays open on the page and no game is under way: the session's save leaves X4's own list."""
        with self.lock:
            if self.form is not None:
                self.form = dataclasses.replace(self.form, waits=True)
            try:
                profile.unstage(self.profile_id)
            except OSError as error:   # X4 holds it: it goes at X4's end
                self.log(f'lobby: the ended session\'s save stays in X4\'s folder until X4 ends: {error}')

    def stop_process(self, why=''):
        """End X4 (if it runs) and keep its log: a restart wipes the profile. An X4 that still runs is one the player
        looks at: its end is a restart (netkit.RESTART_MARK, counted by netkit.count_restarts)."""
        if self.proc is None:
            return
        if self.proc.poll() is None:
            self.log(f'{netkit.RESTART_MARK}: lobby X4 pid {self.proc.pid} closes: {why or "it starts again"}')
        self.closed_here = self.proc   # a start that still waits for this X4's menu ends in silence (wait_start_menu)
        self.end_process()

    def give_up(self, why):
        """A start outside of wait_for_start that failed: what is left of it ends, and that loop starts X4 once more or ends
        with the reason (it does neither while busy stands, and an ended proc is to it an X4 that its player closed)."""
        self.log(f'lobby: {why}')
        with self.lock:
            try:
                self.stop_process(why)
            except Exception as error:   # noqa: BLE001 - the next start does not wait for it
                self.log(f'lobby: that X4 was not cleared away: {type(error).__name__}: {error}')
            self.proc, self.busy, self.started_once = None, False, False

    def end_process(self):
        if self.own_game:
            self.own_game = False
            loadguard.let_save_finish(profile.profile_dir(self.profile_id) / 'save', self.log)
        if self.proc.poll() is None:
            session.kill(self.proc.pid)
            try:
                self.proc.wait(30)
            except subprocess.TimeoutExpired:
                pass
        time.sleep(2)
        out = self.run_dir / f'client{self.lane}-start{self.generation}'
        profile.collect(self.profile_id, self.log_name, out)
        profile.unstage(self.profile_id)
        self.proc = None


PLACE_S = 60   # --display: the window is put on its monitor this long after X4 starts (it opens on the primary one)


def place_window(proc, o, keep_focus_away=False):
    """--display: X4's window goes to that monitor once it exists (session.tile, as x4ls play's placer). keep_focus_away
    (--page-preview, a test X4 beside a person at work): the window also gives the keyboard focus back for as long as it
    runs (session.yield_focus), so X4 never takes the cursor."""
    def loop():
        end = time.time() + PLACE_S
        while proc.poll() is None and (keep_focus_away or time.time() < end):
            try:
                if o.display and time.time() < end:
                    session.tile([proc.pid], o.width, o.height, 1, o.display)
                if keep_focus_away:
                    session.yield_focus({proc.pid})
            except Exception:   # noqa: BLE001 - a window that went away between two calls, or no Windows here
                pass
            time.sleep(0.05 if keep_focus_away else 0.2)
    thread = threading.Thread(target=loop, name='lobby-window', daemon=True)
    thread.start()
    return thread


# --page-preview (a test switch): the page alone, the states of a file in turn, a picture of the window per state.
PREVIEW_HOLD_S = 4.0       # a state stays this long before its picture (the page reads the state a few times a second)
PREVIEW_OPEN_S = 8.0       # ... and the first one this much longer: the page opens by itself then (lobby.show)
PREVIEW_START_WAIT_S = 900   # a preview X4 below normal priority beside busy test clients: its start menu may take minutes
BELOW_NORMAL_PRIORITY = 0x4000
PREVIEW_PIPE = 'x4mp-preview'   # --preview-pipe: the page's pipe prefix (not a release's: no real helper answers it)
PREVIEW_KEYS = ('name', 'phase', 'lines', 'hold')


def preview_states(path):
    """--page-preview's file: a JSON list of states, each {name, phase, lines, hold (seconds, optional), ...the state
    table's fields}; as [(name, phase, lines, fields, hold)]. 'session' cannot be shown in the launcher's X4 (the page
    runs the session's config on it), so it is refused here; 'starting' shows only after the page has opened once."""
    try:
        rows = json.loads(Path(path).read_text(encoding='utf-8'))
    except (OSError, ValueError) as error:
        raise SystemExit(f'--page-preview {path}: {error}') from None
    if not isinstance(rows, list) or not rows:
        raise SystemExit(f'--page-preview {path}: a JSON list of states is needed')
    states = []
    for index, row in enumerate(rows, 1):
        phase = row.get('phase') if isinstance(row, dict) else None
        if not isinstance(phase, str) or not phase:
            raise SystemExit(f'--page-preview {path}: state {index} has no phase')
        if phase == 'session':
            raise SystemExit(f'--page-preview {path}: state {index}: the page runs the session on phase session')
        lines = row.get('lines') or []
        if not isinstance(lines, list):
            raise SystemExit(f'--page-preview {path}: state {index}: lines must be a list')
        name = re.sub(r'[^A-Za-z0-9_-]+', '-', str(row.get('name') or phase)).strip('-') or f'state{index}'
        fields = {key: value for key, value in row.items() if key not in PREVIEW_KEYS}
        states.append((name, phase, [str(line) for line in lines], fields, float(row.get('hold') or PREVIEW_HOLD_S)))
    if states[0][1] == 'starting':
        raise SystemExit(f'--page-preview {path}: the first state opens the page, which waits while it is starting')
    return states


def window_shot():
    """A picture of a process's window (PrintWindow; tools/dev/station_walk_test.window_shot)."""
    sys.path.insert(0, str(session.ROOT / 'tools/dev'))
    from station_walk_test import window_shot as shot
    return shot


class PreviewPipes:
    """--preview-pipe: the preview's states through named pipes, as the Steam helper answers a Steam-started page
    (steamplay.TextPipes, the same names), and the page's requests (spelled, or by their old pipe names) logged."""

    def __init__(self, log, pipes=None):
        from . import steamplay
        self.log = log
        self.text = lobby.state_text(0, 'starting', [])
        self.requests = []
        self.spelled = steamplay.TextRequests(log)
        self.text_names = steamplay.TEXT_NAMES
        names = tuple(dict.fromkeys(('state', *steamplay.TEXT_NAMES, *steamplay.LEGACY_NAMES)))
        self.pipes = pipes(self.answer, names) if pipes else steamplay.TextPipes(PREVIEW_PIPE, self.answer, names)

    def answer(self, name):
        if name in self.text_names:
            text = self.spelled.open(name)
            if text is not None:
                self.requests.append(text)
                self.log(f'lobby: preview request {text[:80]}')
        elif name != 'state':
            self.requests.append(name.upper())
            self.log(f'lobby: preview request {name.upper()} (its own pipe)')
        return self.text

    def close(self):
        close = getattr(self.pipes, 'close', None)
        if callable(close):
            close()


def run_preview(o, lobby_game, log, shoot=None, wait=time.sleep, pipes=None):
    """--page-preview: X4 with the page alone, opened by itself, below normal priority; every state of the file written
    to lobby/state.lua in turn (stamps 1, 2, ...), or with --preview-pipe answered through named pipes, held, and with
    --shots pictured (NN-name.png). No flow, no network, no request is answered (a pipe preview logs them)."""
    states = preview_states(o.page_preview)
    served = PreviewPipes(log, pipes) if getattr(o, 'preview_pipe', False) else None
    try:
        return preview_loop(o, lobby_game, log, states, served, shoot, wait)
    finally:
        if served is not None:
            served.close()


def preview_loop(o, lobby_game, log, states, served, shoot, wait):
    shots = Path(o.shots) if o.shots else None
    if shots is not None:
        shots.mkdir(parents=True, exist_ok=True)
        shoot = shoot or window_shot()
    o.show = True
    lobby_game.start_wait = PREVIEW_START_WAIT_S
    lobby_game.start(Form())
    pid = lobby_game.proc.pid
    from . import hotjoin
    log(f'lobby: preview X4 pid {pid}, below normal: {hotjoin.set_priority(pid, BELOW_NORMAL_PRIORITY)}')
    taken = []
    for index, (name, phase, lines, fields, hold) in enumerate(states, 1):
        if lobby_game.exited():
            return {'outcome': 'closed', 'ended': 'X4 was closed during the preview', 'shots': taken}
        text = lobby.state_text(index, phase, lines, **fields)
        lobby.write_atomic(lobby_game.target / 'lobby' / 'state.lua', text)
        if served is not None:
            served.text = text
        wait(hold + (PREVIEW_OPEN_S if index == 1 else 0))
        if shots is None:
            log(f'lobby: preview {index}/{len(states)} {name} ({phase})')
            continue
        path = shots / f'{index:02d}-{name}.png'
        shot = shoot(pid, path)
        log(f'lobby: preview {index}/{len(states)} {name} ({phase}): ' + (str(path) if shot else 'no picture'))
        if shot:
            taken.append(str(path))
    result = {'outcome': 'preview', 'states': len(states), 'shots': taken}
    if served is not None:
        result['requests'] = list(served.requests)
    return result


def start_machine_facts(local, kit, install, log):
    """The PC's facts for problem reports (machine.json), collected now in the background at the lowest priority
    when the cache in .local is a day old or made for another X4 or release (machine.refresh_soon)."""
    from . import machine
    try:
        machine.refresh_soon(Path(local), install, kit.release, kit.gate_dll, log)
    except (Exception, SystemExit) as error:   # noqa: BLE001 - reports go out without the PC's facts
        log(f'report: the PC facts for reports not started ({type(error).__name__})')


def own_lobby(o):
    """This is the player's own lobby and not a test lane (--lane K). run_once notes it before a lane is chosen: after that
    the options name a lane in both."""
    noted = getattr(o, 'own_lobby', None)
    return not getattr(o, 'lane', 0) if noted is None else bool(noted)


def player_name(o, profile_id):
    """(name, source) of this lobby's player (playername.resolve): the Steam name only in the player's own lobby, not on
    a test lane (--lane K), so that the lanes of one PC keep their own names."""
    from . import playername, savedgames
    try:
        kept = savedgames.profile_chat_name(profile.profile_dir(profile_id))
    except (OSError, ValueError, SystemExit):
        kept = ''
    return playername.resolve(getattr(o, 'chat_name', None) or '', kept, own_lobby=own_lobby(o))


def chat_key_lines(o, profile_id, log):
    """This player's chat key lines of the session config (chatkeys.session_lines: --chat-key, the page's, a /chatkey of its
    profile, else / and \\; a key its own controls bind, as the own-settings import copied them in, swapped)."""
    from . import chatkeys
    try:
        return chatkeys.session_lines(getattr(o, 'chat_key', None) or '', profile.profile_dir(profile_id), log=log)
    except (OSError, ValueError, SystemExit):
        return ''


def own_chat_lines(o, profile_id, log):
    """What this PC's own chat gets in the session config: the player's keys, colour and names over ships, and the word on X4's frame generation on
    Linux (framegen)."""
    from . import chatlook, framegen
    try:
        told = framegen.chat_line(profile.profile_dir(profile_id), log=log)
    except (OSError, ValueError, SystemExit):
        told = ''
    return chat_key_lines(o, profile_id, log) + chatlook.config_lines() + told


def sides_line(flow):
    """report.sides_line with this player's report settings."""
    from . import report
    return report.sides_line(getattr(flow, 'report_settings', None))


def again_line(flow):
    """The config line of a round that goes on with a game this PC was in (a Resync, a restart, a friend who came), else '':
    its chat then says the colour its player had before a new player's wish for it counts (native_gate_chat.lua tell_color)."""
    return 'X4LAN_CONFIG.native_gate_chat_again = true\n' if getattr(getattr(flow, 'config', None), 'rejoin', None) else ''


class LobbyBackend(netplay.Backend):
    """netplay's backend in x4ls lobby: sessions are made and installed here, in this lane's X4."""

    def __init__(self, o, kit, lobby_game, run_dir, log):
        self.o = o
        self.kit = kit
        self.game = lobby_game
        self.run_dir = run_dir
        self.log = log
        self.own = None
        self.flow = None              # the flow this backend serves (run_once): the page's lines for a session made alone
        self.notice = None            # a test's stand-in for steamplay.Notice
        self.close_notice_s = None    # how long the page says why X4 closes (steamplay.CLOSE_NOTICE_S)
        self.started_at = time.time()   # census records older than this lobby belong to an earlier game (report_sources)

    def kit_session(self):
        if self.own is None:
            self.own = self.kit.own_session()
        return self.own

    # saved games (savedgames.py): the page's "Continue a game"
    def saved_games_folder(self):
        return Path(self.o.runs)

    def set_saves_folder(self, folder):
        chosen = game.save_saves_folder(folder)
        self.o.runs = chosen if chosen is not None else (session.ROOT / '.local/runs')
        return self.o.runs

    def chat_name(self):
        """This player's name (playername.resolve): --chat-name, the page's, a /name of its profile, its Steam name."""
        return self.player_name()[0]

    def player_name(self):
        return player_name(self.o, self.game.profile_id)

    def steam_username(self):
        from . import playername
        return playername.steam_username(own_lobby=own_lobby(self.o))

    def chat_keys_view(self):
        """The page's "Chat key" row (chatkeys.page_view): the keys that open this player's chat at the next start."""
        from . import chatkeys
        return chatkeys.page_view(getattr(self.o, 'chat_key', None) or '', profile.profile_dir(self.game.profile_id))

    def continue_session(self, saved, progress, cancelled, players=None, new_start=None, open_slots=(),
                         slot_cards=None, slot_starts=None, card_rules=None):
        """The session of a game continued from a save of this PC (netkit.milestone_session: x4ls continue, kept in the
        kit's sessions folder; no X4 runs for it). players: more than the save has (new players, who start with
        new_start, one start or {slot: start}; default the game's own start); open_slots: the new players who join while
        the game runs; slot_cards / slot_starts: per-slot custom starts chosen by joining players."""
        self.log(f"lobby: the game continues from {saved['save']}" + (f' with {players} players' if players else '')
                 + (f" (slot(s) {', '.join(map(str, open_slots))} join while it runs)" if open_slots else ''))
        return netkit.milestone_session(self.kit, saved['save'], players or saved['players'], tuple(open_slots), progress,
                                        self.log, new_start=new_start, game=getattr(self.game, 'install', None),
                                        slot_cards=slot_cards, slot_starts=slot_starts, card_rules=card_rules)

    def prepare_ahead(self, saved):
        """The host's resync: the continued game of the desync save `saved` (savedgames entry) made now, beside the
        leave to the start menu (netkit.prepare_ahead), and packed ahead for master upload; the next round's CONTINUE
        takes it (continue_session)."""
        if not netkit.ahead_on():
            return None
        saved_players = int(saved['players'])
        ahead_players = saved_players
        ahead_open = ()
        info = (getattr(self, 'flow', None) and getattr(self.flow, 'session_info', None) or {}).get('rejoin')
        if isinstance(info, dict) and info.get('open'):
            info_players = int(info.get('players') or 0)
            if info_players > saved_players:
                host_slot = int(info.get('slot') or 1)
                new = range(saved_players + 1, info_players + 1)
                ahead_players = info_players
                if host_slot == 1:
                    ahead_open = tuple(sorted(int(k) for k in info['open']
                                              if str(k).isdigit() and int(k) in new))
        pack_dir = None
        o = getattr(self, 'o', None)
        if isinstance(getattr(o, 'master_url', None), str) and o.master_url and callable(getattr(self, 'work_folder', None)):
            try:
                pack_dir = self.work_folder() / 'upload'
            except (OSError, AttributeError):
                pack_dir = None
        self.log(f"resync: the continued game is prepared ahead from {Path(saved['save']).name}, beside the leave")
        kw = {'game': getattr(self.game, 'install', None)}
        if ahead_open:
            kw['open_slots'] = ahead_open
        if pack_dir is not None:
            kw['pack_dir'] = pack_dir
        door = (getattr(self, 'flow', None) and getattr(self.flow, 'session_info', None) or {}).get('wait_room')   # letin.Door
        friends = door.coming() if door is not None else []
        if isinstance(info, dict):
            friends = [*rejoin.played_since({'save_players': saved_players, 'save_id': saved.get('id')}, info, friends), *friends]
        if friends:   # the next round is made with them (rejoin.next_round's shape): here too, or it would be made twice
            from . import nethost
            new = rejoin.new_friends({'friends': friends, 'never': getattr(door, 'never', ()), 'save_players': saved_players})
            if new and max(new) > saved_players:   # (such a round has no open place)
                ahead_players = max(new)
                kw.pop('open_slots', None)
            starts = {k: one['start'] for k, one in new.items() if k > saved_players and one.get('start') and not one.get('card')}
            kw.update(nethost.friend_starts({'friends': rejoin.friend_rows(new)}, saved_players), **({'new_start': starts} if starts else {}))
        return netkit.prepare_ahead(self.kit, saved['save'], ahead_players, self.log, **kw)

    def installed_dlcs(self):
        return self.loaded(game.installed_dlcs(self.game.install))

    def loaded(self, packs):
        """packs without the ones X4 does not run with, whatever lies on the disk."""
        lacks = getattr(self.game, 'not_loaded', ())
        return {name: version for name, version in packs.items() if name not in lacks}

    def x4_has(self, here, off):
        return self.game.x4_has(here, off)

    def x4_lacks(self, names):
        self.game.x4_lacks(names)

    def not_loaded_dlcs(self):
        return tuple(getattr(self.game, 'not_loaded', ()))

    def active_dlcs(self, files=None):
        """{DLC id: version} actually linked into this lobby's running X4 view once `files` is installed, or None."""
        with self.game.lock:
            if not self.game.open() or self.game.busy:
                return None
            if files is not None and not self.game.runs(Form(files.overlay, files.snapshot, files.players)):
                return None
            packs = self.game.view_dlcs()
            return None if packs is None else self.loaded(packs)

    def installed_mods(self):
        """{folder: entry} of the mods this PC has for its X4 (mods.installed)."""
        return mods.installed(self.game.install)

    def x4_install(self):
        return Path(self.game.install)

    def x4_page(self):
        return getattr(self.game, 'profile_id', None) if dlcs.counts(lobby.own_settings(getattr(self.game, 'o', None))) else None

    def default_form(self):
        """What this X4 starts with before a game is chosen: the kit's own session (a playtest kit), else a host session
        the kit keeps (a release ships them; netkit.host_sessions) in lobby form, so that a game hosted or joined later
        is taken in place (LobbyGame.take: the same start-time files), else the Multiplayer page alone."""
        own = self.kit_session()
        if own is not None:
            return Form(own.overlay, own.snapshot, own.players, waits=True)
        kept = self.kept_session()
        if kept is not None:
            return Form(kept.overlay, kept.snapshot, kept.players, waits=True)
        return Form()

    def kept_session(self):
        """The kit's kept session this X4 waits with, so that a game hosted or joined later is taken in place.
        The game this kit played last (LAST_FORM, written by install_session) when it is still kept, else one of its kind
        (a story session or not: X4 fixes the extension's load order at its start, LobbyGame.refusal); without a record,
        a host session (the default start's and mode's first, the fewest players, no drop-in slots first), else a game this
        kit joined or continued before (any session of the release has the same start-time files); None without one.
        9 Dec: a player of a story start waited with the default start's session, and every story game started X4 again."""
        try:
            found = list(netkit.host_sessions(self.kit).values())
            joined = list(netkit.joined_sessions(self.kit).values())
            continued = list(netkit.continued_sessions(self.kit).values())
        except (OSError, SystemExit, ValueError) as error:
            self.log(f'lobby: the kept sessions could not be read: {error}')
            return None
        start = self.o.base_start or netkit.HOST_SESSION_START
        mode = self.o.mode or netkit.HOST_SESSION_MODE
        found.sort(key=lambda files: ((files.recipe.get('session') or {}).get('base_start') != start,
                                      files.recipe.get('mode') != mode, bool(files.recipe.get('open')), files.players))
        usable = found + joined + continued
        if dlcs.off():   # the host turned packs off: an X4 waiting with them would start again at Host
            usable = [files for files in usable if not netkit.dlc_differs(files.snapshot, self.game.install)]
        last = self.last_form()
        if last is not None:
            same = [files for files in usable if Path(files.overlay).parent.name == last.get('folder')]
            if same:
                return same[0]
            usable.sort(key=lambda files: story_overlay(files.overlay) != bool(last.get('story')))   # stable: the order above
        return usable[0] if usable else None

    def last_form(self):
        """{'folder': the kept session's folder name, 'story': bool} of the game this kit played last, or None."""
        try:
            data = json.loads((self.kit.sessions / LAST_FORM).read_text(encoding='utf-8'))
        except (OSError, ValueError):
            return None
        return data if isinstance(data, dict) and isinstance(data.get('story'), bool) else None

    def note_played(self, files):
        """Remember the session X4 runs now (LAST_FORM): the next X4 of this kit waits with it or one of its kind."""
        folder = Path(files.overlay).parent
        record = {'folder': folder.name if folder.parent.resolve() == self.kit.sessions.resolve() else '',
                  'story': story_overlay(files.overlay)}
        try:
            self.kit.sessions.mkdir(parents=True, exist_ok=True)
            lobby.write_atomic(self.kit.sessions / LAST_FORM, json.dumps(record, sort_keys=True) + '\n')
        except OSError as error:
            self.log(f'lobby: the game played last could not be noted: {error}')

    def work_folder(self):
        folder = self.run_dir / 'netplay'
        folder.mkdir(parents=True, exist_ok=True)
        return folder

    def report_sources(self):
        """Send report: the checkout's .local (the helper's logs), the runs, this lobby's game folder first, and while
        X4 runs its log, its crash note and its census records as they are now (profile.collect copies them only at the
        end): a report sent during the game names the objects of a split (census_record_diff.py) only with both players'
        records of the captures around it (3 Dec had none). report.collect picks them by step
        (Sources.census: around the desync step when there is one, else the newest)."""
        from . import report
        live, census, live_from = [], [], ()
        game_ = self.game
        try:   # machine.json's settings: this lane's disposable profile (its config.xml)
            machine = {'profile': profile.profile_dir(game_.profile_id)}
        except (SystemExit, OSError):
            machine = {}
        if game_.proc is not None and game_.proc.poll() is None:
            folder = profile.profile_dir(game_.profile_id)
            live = [(f'client{game_.lane}/engine-output.log', game_.log_path),
                    (f'client{game_.lane}/x4lan-crash.txt', folder / 'x4lan-crash.txt')]
            live += [(f'client{game_.lane}/{name}', folder / name) for name in report.RING_FILES]   # the desync rings
            census = [(f'client{game_.lane}', folder, self.started_at)]
            machine['log'] = game_.log_path
            if log_start(game_):   # an X4 kept from the last round: this round's rows start there (the desync window)
                live_from = ((f'client{game_.lane}/engine-output.log', log_start(game_)),)
        # .local is the runs folder's parent (repo/.local/runs in a release, where helper.log is; a test's own folder)
        runs = Path(self.o.runs)
        form = getattr(game_, 'form', None)   # the session's overlay and save: its switches, the base save's SHA-256
        played = (form.overlay, form.snapshot) if form is not None and form.overlay is not None else ()
        return report.Sources(local=runs.parent, runs=runs, current=self.run_dir, live=tuple(live), census=tuple(census),
                              machine=machine, live_from=live_from, session=played)

    def idle_lines(self):
        own = self.kit_session()
        lines = []
        if own is not None:
            recipe = own.recipe
            lines.append(f'{own.players} players, {recipe.get("mode", "coop")}{session.length_text(recipe)}.')
        lines.append(netplay.IDLE_LINES[0])
        changed = self.mods_changed_line()
        if changed:
            lines.append(changed)
        held = ownsettings.held_notice()
        if held:
            lines.append(held)
        if not self.o.master_url:
            lines.append('No master server for this kit: games on the LAN, by invite code or by address.')
        return lines

    def mods_changed_line(self):
        """Said BEFORE the press (host-norestart-1): the game's mods are not the ones this X4 started with, so hosting
        restarts X4 once (X4 reads its extensions only at its start); None otherwise."""
        try:
            if not self.game.open() or mods.key() == self.game.mods_key:
                return None
        except Exception:   # noqa: BLE001 - not known: nothing said
            return None
        return (f'This game\'s mods differ from the ones X4 is running: hosting will restart X4 once '
                f'(about {MODS_RESTART_S} s).')

    def host_starts(self, mode):
        """The starts a game hosted here may have, from this PC's game data (the X4 this lobby runs); read once in this
        launcher for that X4, mode and mods (starts_table)."""
        return starts_table(self.game.install, mode, self.log)

    def host_session(self, players, progress, cancelled, open_slots=(), base_start='', story=None, mode=''):
        if getattr(self.o, 'milestone', None):   # x4ls host --milestone: the game goes on from that save (no X4 needed for it)
            self.log(f'lobby: the game continues from {self.o.milestone}')
            return netkit.milestone_session(self.kit, self.o.milestone, players, open_slots, progress, self.log,
                                            session=getattr(self.o, 'milestone_session', None),
                                            overlay=getattr(self.o, 'milestone_overlay', None),
                                            keep_flight=bool(getattr(self.o, 'milestone_keep_flight', False)),
                                            game=getattr(self.game, 'install', None))
        mode = mode or self.o.mode or netkit.HOST_SESSION_MODE
        base_start = base_start or self.o.base_start or netkit.HOST_SESSION_START
        asked = time.time()
        asked_mono = time.monotonic()
        cached = netkit.cached_session(self.kit, players, mode, base_start, open_slots, story,
                                       install=getattr(self.game, 'install', None), log=self.log)
        if cached is not None:
            made = Path(getattr(cached, 'overlay', '') or '.').parent.name
            self.log(f'host: kept session reused {int((time.time() - asked) * 1000)} ms ({made})')
            netprep.note_hosted(self.kit, players, mode, base_start, open_slots, story)
            out = netkit.current_session(self.kit, cached, self.log)   # an older release's: built by this one
            perflog.record('host', 'new_session_total', (time.monotonic() - asked_mono) * 1000.0,
                           cache_hit=True, start=base_start, players=players)
            return out
        self.log(f'host: kept session missing: made now (about {int(netkit.capture_seconds(self.kit))} s on this PC)')
        opened = f' (drop-in slots {", ".join(map(str, open_slots))})' if open_slots else ''
        if base_start != netkit.HOST_SESSION_START:
            opened += f' at the start {base_start}'

        def make(beside, same=None):
            files = netkit.make_session(self.kit, players, mode, base_start, progress, self.log, cancelled,
                                        steam_fix=self.o.steam_fix, open_slots=open_slots,
                                        game=self.o.game or getattr(self.game, 'install', None),   # the X4 this lobby found
                                        lanes=self.o.lanes, beside=beside, story=story,
                                        **({'same_x4': same} if same is not None else {}))
            netprep.note_hosted(self.kit, players, mode, base_start, open_slots, story)
            perflog.record('host', 'new_session_total', (time.monotonic() - asked_mono) * 1000.0,
                           cache_hit=False, start=base_start, players=players,
                           same_x4=same is not None, beside=bool(beside))
            return files
        notice = None
        other = getattr(self.game, 'other_dlcs', lambda: None)()
        if other and self.game.open():   # 25 Dec: a host turned two DLCs on again, and every new game was made without them
            self.log(f'lobby: {other}: another one makes the new game, with the DLCs chosen for it')
        elif self.game.open() and same_x4_on() and getattr(self.game, 'target', None) is not None:
            self.log(f'lobby: no session for {players} players{opened} yet: this X4 makes it itself (no second X4)')
            job = self.flow.job if self.flow is not None else None
            if job is not None:
                job.show('preparing', *SAME_X4_LINES, netkit.miss_text(self.kit), progress={'what': 'session', 'done': 0.0})
            try:   # a refusal of this X4 (declined): new-session's capture X4 beside it, or none when that does not fit
                return make(beside=netkit.beside_fits(reclaim=page_trimmable(self.game)),
                            same=lambda request: self.same_x4_capture(request, cancelled))
            except netkit.KitError as error:
                if cancelled is not None and cancelled.is_set():
                    raise
                if not netkit.retry_alone(error):
                    raise
                self.log(f'lobby: this X4 did not make the session ({error}): the way of before')
        if self.game.open():
            if netkit.NO_SECOND_X4:
                self.log(f'lobby: no second X4 on this PC ({netkit.NO_SECOND_X4})')
                why = netkit.NO_SECOND_X4
            elif netkit.beside_fits(reclaim=page_trimmable(self.game), log=self.log):   # the page stays and shows the progress;
                self.log(f'lobby: no session for {players} players{opened} yet: x4ls new-session makes one beside this X4')
                getattr(self.game, 'trim', lambda: False)()   # the waiting page's working set given back first: the capture X4 needs the RAM
                job = self.flow.job if self.flow is not None else None
                if job is not None:   # said before the second X4 starts (docs/NETPLAY.md "Second X4 and restart notices")
                    from . import nethost
                    what = nethost.counts_text(players, tuple(sorted(open_slots)))
                    job.show('preparing', netkit.second_x4_text(f'a new game for {what}'),
                             'It closes itself when the game is saved; this X4 stays here and hosts it then.' if not other else
                             'The new game has other DLC packs than this X4, which starts again with them then.',
                             'Cancel stops it.', netkit.miss_text(self.kit), progress={'what': 'session', 'done': 0.0})
                try:
                    return make(beside=True)
                except netkit.KitError as error:
                    if cancelled is not None and cancelled.is_set():
                        raise
                    if not netkit.retry_alone(error):   # refused before its capture X4 started, or behind its save
                        self.log(f'lobby: the session could not be made beside this X4 ({error}): '
                                 + ('its save was made, our own files for the game were not'
                                    if getattr(error, 'own_files', False) else 'its capture X4 never started')
                                 + ', so X4 stays open (with X4 closed it would fail the same way)')
                        raise
                    self.log(f'lobby: the session could not be made beside this X4 ({error}): once more with X4 closed')
                    why = 'preparing it beside X4 did not work'
            else:
                self.log(f'lobby: less than {netkit.BESIDE_FREE_GIB} GB of memory free for a second X4')
                why = f'this PC has less than {netkit.BESIDE_FREE_GIB} GB of memory free for a second X4'
            self.log(f'host: X4 restart: {why}')
            self.log(f'lobby: no session for {players} players{opened} yet: X4 closes while x4ls new-session makes one')
            notice = self.say_alone(players, open_slots, why, cancelled)
            self.game.hold()
        else:   # no X4 runs yet (x4ls host, or the Steam helper's hand-over when it could not make the session)
            self.log(f'lobby: no session for {players} players{opened} yet: x4ls new-session makes one before X4 starts')
        try:
            return make(beside=False)
        except BaseException:
            self.game.start(self.default_form())   # back to the page, which says why
            raise
        finally:
            if notice is not None:
                notice.close()

    def say_alone(self, players, open_slots, why, cancelled=None):
        """Before X4 closes for a session made without it (too little memory for a second X4): the page says why, how
        long, and that X4 comes back by itself (steamplay.CLOSE_NOTICE_S), then a small window of Windows' own stands in
        while no X4 is open (steamplay.Notice). Returns the notice (closed by the caller)."""
        from . import nethost, steamplay
        what = nethost.counts_text(players, tuple(sorted(open_slots)))
        job = self.flow.job if self.flow is not None else None
        if job is not None:
            job.show('preparing', f'X4 will restart into the multiplayer profile to host a new game for {what}.',
                     *steamplay.alone_lines(what, why), progress={'what': 'session', 'done': 0.0})
            wait = steamplay.CLOSE_NOTICE_S if self.close_notice_s is None else self.close_notice_s
            if cancelled is not None and cancelled.wait(wait):
                raise netkit.KitError('cancelled')
        if progress.showing():   # the launcher's own progress window says it, with the steps (progress.py)
            return None
        notice = (self.notice or steamplay.Notice)(steamplay.RELEASE.title, steamplay.alone_notice_text(what))
        notice.show()
        return notice

    def same_x4_capture(self, request, cancelled=None, timeout=None, poll_s=1.0, settle_s=5.0, menu_s=None):
        """A capture new-session handed over (session.capture_handed_off) made by this lobby's X4 (SAME_X4_ENV): the
        capture overlay taken in place, the page's 'capture' phase (its Lua runs the capture's files: NewGame of the
        start), the fixture's save copied, the page's config back (the capture's Lua leaves for the start menu), its
        files out. The answer for new-session: {'outcome': 'saved' | 'failed' | 'refused' | 'timeout' | 'declined',
        'save': the copy, 'rows': [...]}. An X4 that does not come back to its start menu is started again (said)."""
        game_ = self.game
        overlay, gamestart, seed = Path(request['overlay']), str(request['gamestart']), int(request['seed'])
        why = game_.capture_refusal(overlay, seed)
        if why is not None:
            self.log(f'host: this X4 makes the capture: no ({why})')
            return {'outcome': 'declined', 'rows': [why]}
        offset = game_.log_path.stat().st_size if game_.log_path.is_file() else 0
        started = time.time()
        try:
            staged = self.save_folder() / profile.SNAPSHOT_SLOT   # hn3 live: a session save staged in the page profile
            profile.free_slot(staged)        # the player's own over it stays
            staged.unlink(missing_ok=True)   # stops the capture's Lua ('snapshot slot occupied'); a take stages it again
            profile.note_saves(staged.parent.parent, staged, ours=True)
            import_start = request.get('import_start')
            if import_start:
                game_.capture_install(overlay, gamestart, seed, request.get('tail', ''), tuple(import_start))
            else:
                game_.capture_install(overlay, gamestart, seed, request.get('tail', ''))
        except Exception as error:   # noqa: BLE001 - nothing started yet: the page back, the capture X4 of before
            profile.note_saves(self.save_folder().parent, self.save_folder() / profile.SNAPSHOT_SLOT)
            self.log(f'host: this X4 makes the capture: no ({type(error).__name__}: {error})')
            game_.capture_back()
            game_.capture_clear()
            return {'outcome': 'declined', 'rows': [f'{type(error).__name__}: {error}']}
        pid = game_.proc.pid
        self.log(f'host: X4 pid {pid} makes the capture itself ({gamestart}, seed {seed}): no second X4')
        job = self.flow.job if self.flow is not None else None
        if job is not None:
            job.show('capture', *SAME_X4_LINES, progress={'what': 'session', 'done': 0.15})
        outcome, save, rows, text = 'timeout', None, [], ''
        try:
            while time.time() - started < (timeout or SAME_X4_TIMEOUT_S):
                if cancelled is not None and cancelled.is_set():
                    outcome = 'failed'
                    break
                if not game_.open():
                    outcome, rows = 'failed', ['X4 closed during the capture']
                    break
                text = read_from(game_.log_path, offset)
                if 'NATIVE_SNAPSHOT SAVED' in text:
                    time.sleep(settle_s)   # X4 finishes writing the file
                    source = self.save_folder() / profile.SNAPSHOT_SLOT
                    save = Path(request.get('save_to') or (Path(request['overlay']).parent / 'same-x4-save.xml.gz'))
                    shutil.copyfile(source, save)
                    outcome = 'saved'
                    try:   # the seed it was told (force_seed) is the save's: else a world other than a capture X4's
                        got = session.snapshot_seed(save)
                    except Exception:   # noqa: BLE001 - a header not read: the register step reads it again
                        got = None
                    if got is not None and int(got) != seed:
                        outcome = 'failed'
                        rows.append(f'the save has the seed {got}, not {seed}')
                    break
                if session.capture_failed(text):
                    outcome = 'refused' if session.CAPTURE_SAVE_REFUSED in text else 'failed'
                    break
                time.sleep(poll_s)
            rows += [row.split('NATIVE_SNAPSHOT ', 1)[-1].strip() for row in text.splitlines()
                     if any(mark in row for mark in session.CAPTURE_SAID)]
        finally:
            if job is not None:   # before the page's config is back: the start menu's page must not see 'capture'
                job.show('preparing', 'This X4 comes back to this page now.',
                         progress={'what': 'session', 'done': 0.7})
            mark = game_.log_path.stat().st_size if game_.log_path.is_file() else offset
            left = 'X4LS_AUTOSTART new game' in read_from(game_.log_path, offset)   # the new game was asked
            if left:
                game_.foreign = True   # its ID map held the capture's universe (SAME_X4_KEEP_ENV)
            game_.capture_back()
            if left and outcome == 'saved' and not same_x4_keep():
                # X4 starts again for the session anyway (take_refusal: FOREIGN_UNIVERSE): no wait for its start menu
                game_.capture_clear()
            elif not left or not game_.open() or self.capture_menu_wait(mark, menu_s):
                game_.capture_clear()
                profile.note_saves(self.save_folder().parent, self.save_folder() / profile.SNAPSHOT_SLOT)   # X4 writes no more for us
            else:   # never left the new game: the one way back left is X4 started again (said, counted)
                self.log('host: X4 restart: this X4 did not come back to its start menu after the capture')
                game_.capture_clear()
                game_.start(self.default_form())
        seconds = time.time() - started
        self.log(f'host: capture in this X4 {int(seconds * 1000)} ms: {outcome}')
        return {'outcome': outcome, 'save': str(save) if save else None, 'rows': rows}

    def capture_menu_wait(self, offset, wait_s=None):
        """True once this X4's log says it entered its start menu after `offset` (the capture's quit to the menu)."""
        end = time.time() + (SAME_X4_MENU_S if wait_s is None else wait_s)
        while time.time() < end:
            if 'Entering startmenu' in read_from(self.game.log_path, offset):
                return True
            if not self.game.open():
                return False
            time.sleep(0.5)
        return False

    def save_folder(self):
        return profile.profile_dir(self.game.profile_id) / 'save'

    # how this PC's Steam starts X4 (steamlib.SteamSetup: the helper writes Steam's files once Steam is closed)
    def steam_setup(self):
        from . import steamlib
        return steamlib.SteamSetup(self.kit.root, log=self.log) if self.kit.root else None

    def steam_view(self):
        if shop.HERE == shop.GOG:   # Steam's Play has nothing to do with GOG's X4
            return None
        setup = self.steam_setup()
        return setup.view() if setup is not None and setup.installed() else None

    def steam_play(self, on):
        setup = self.steam_setup()
        if setup is None or not setup.installed():
            return f'Only an installed copy of {MOD_NAME} changes how Steam starts X4.'
        setup.want_play(on)
        return ('It takes effect once Steam is closed (the helper writes it then; Steam keeps that setting while it '
                'runs).')

    def single_player(self):
        """Single-player: this lobby ends, and helper.pyw --steam-play starts X4 with Steam's own command line."""
        mark = getattr(self.o, 'single_player_mark', None)
        if not mark:
            return 'Single-player is for an X4 that Steam\'s Play started: start X4 from Steam for that.'
        Path(mark).write_text('single-player\n', encoding='utf-8')
        self.single = True
        return 'X4 starts again in your own profile, for single-player.'

    def workshop_sync(self, install, items, say, cancelled=lambda: False, start=None, wait=None, sleep=time.sleep):
        """GETMODS' second step (netplay.Flow.get_mods): this X4 closes after a notice, the player's own X4 starts once from
        its folder, and its Workshop sync fetches the items ([{workshop, name, version}]). In its start menu that sync is
        over: it is closed, and this lane's X4 comes back on the Multiplayer page, whatever came of it.
        workshop.WorkshopError with the why. start, wait: a test's stand-ins for workshop.start_own_x4 and wait_installed."""
        from . import workshop
        if any(not ours for _pid, ours in session.other_clients()):   # two X4s would fetch into one folder
            raise workshop.WorkshopError('your own X4 is open: close it first')
        say(MODS_NOTICE)
        for _ in range(2 * MODS_NOTICE_S):
            sleep(0.5)
            if cancelled():
                raise workshop.WorkshopError('cancelled: X4 stays open')
        listed = ', '.join(workshop.names(items))
        process, done = None, False
        try:
            self.game.hold('the player\'s own X4 fetches the game\'s mods')
            workshop.forget_sync_logs()
            began = time.time()
            self.log(f'lobby: Workshop: the player\'s own X4 starts from {install} for its Workshop sync ({listed})')
            process = (start or workshop.start_own_x4)(install, log=True)

            def over():
                nonlocal done
                done = done or workshop.in_start_menu(began)
                return done
            (wait or workshop.wait_installed)(install, items, process=process, over=over)
            self.log(f'lobby: Workshop: X4\'s sync installed {listed}')
        except OSError as error:
            raise workshop.WorkshopError(f'X4 did not start: {error}') from None
        finally:
            try:
                if done:   # one that never came to its menu stays: its player may be reading something
                    workshop.close_own_x4(process)
                sleep(2)
                workshop.forget_sync_logs()
            except Exception as error:   # noqa: BLE001 - the page comes back all the same
                self.log(f'lobby: Workshop: the player\'s own X4 did not close: {type(error).__name__}: {error}')
            progress.begin('page')
            try:
                self.game.start(self.default_form())
            except (Exception, SystemExit) as error:   # noqa: BLE001
                self.game.give_up(f'X4 did not come back after the Workshop sync: {type(error).__name__}: {error}')

    def restart_why(self, files):
        """Why X4 closes and starts again for this session (install_session), or None: the page says it first."""
        return self.game.restart_why(Form(files.overlay, files.snapshot, files.players))

    def runs_story(self):
        return bool(self.game.open() and (self.game.story or extension.one_order()))

    def install_session(self, files, progress, check=None):
        """X4 runs this session: it does already, it takes it in place (LobbyGame.take: no restart), or it starts with
        it (the first start of this lobby, or a restart when the start-time files or the seed differ). check: the job's
        (netplay.Job.wanted), called right before X4 takes the session and again right before a restart: a cancelled
        job never closes, restarts or changes X4 (lobbyfix-1, 11 Dec: a Continue cancelled at once closed X4 30 s
        later, for its story overlay)."""
        form = Form(files.overlay, files.snapshot, files.players)
        t0 = time.monotonic()
        if self.game.runs(form) and self.game.save_there(form):
            self.note_played(files)
            perflog.record('load', 'x4_launch_or_reload', (time.monotonic() - t0) * 1000.0,
                           inplace=True, already_running=True)
            return
        extension.verify_overlay(files.overlay)
        progress(0.1)
        if check is not None:
            check()
        took_inplace = self.game.take(form)
        if not took_inplace:
            if check is not None:
                check()
            if self.game.open():   # every restart that remains is said by its reason (host-norestart-1)
                getattr(self, 'log', print)(f'host: X4 restart: {self.game.restart_why(form) or "the session could not be taken in place"}')
            self.game.start(form)
        perflog.record('load', 'x4_launch_or_reload', (time.monotonic() - t0) * 1000.0,
                       inplace=bool(took_inplace), already_running=False)
        self.note_played(files)
        progress(1.0)

    def page_up(self, wait_s, check=None):
        """This lane's X4 built its first UI state with the page (PAGE_ROWS' READY row in its log), waiting at most
        wait_s: what a player's ready says from 9 Dec on (netplay.LOAD_LEAD_S)."""
        return page_up(self.game, wait_s, self.log, check)


class Pump:
    """The page and the flow, every 0.2 s: requests from the game's log to the flow, the state to lobby/state.lua."""

    def __init__(self, lobby_game, flow, mirror, log, kit=None):
        self.game = lobby_game
        self.flow = flow
        self.mirror = Path(mirror) if mirror else None
        self.log = log
        # a release kit's launcher: its phase is marked for the background preparation (netprep: never while a game is
        # hosted, joined or played), and the idle page shows that preparation while it runs
        self.kit = kit if kit is not None and kit.kind == 'release' else None
        self.busy = netprep.BusyMark(self.kit) if self.kit is not None else None
        self.stopped = threading.Event()
        self.left = False   # the page asked LEAVE or CANCEL in this round (wait_for_start: no in-place fallback then)
        self.thread = threading.Thread(target=self.run, name='netplay-pump', daemon=True)

    def start(self):
        self.thread.start()
        return self

    def stop(self):
        self.stopped.set()
        self.thread.join(5)
        if self.busy is not None:
            self.busy.clear()

    def background(self):
        """The busy mark of this launcher's phase, and the background preparation's lines on the idle page."""
        if self.busy is None:
            return
        try:
            self.busy.update(self.flow.state.phase)
            self.flow.background(*netprep.page_view(self.kit))
        except Exception as error:   # noqa: BLE001 - the page goes on without them
            self.log(f'lobby: background preparation view: {type(error).__name__}: {error}')

    def watch_x4_page(self):
        """A press on X4's own Extensions page reaches the Host form (netplay.Flow.watch_x4_page)."""
        watch = getattr(self.flow, 'watch_x4_page', None)
        try:
            if callable(watch):
                watch()
        except Exception as error:   # noqa: BLE001 - the page goes on without it
            self.log(f"lobby: X4's Extensions page: {type(error).__name__}: {error}")

    def run(self):
        reader = None
        generation = None
        written = None
        observed = None
        lacks = ()
        rounds = 0
        while not self.stopped.wait(PUMP_S):
            rounds += 1
            if rounds % 5 == 1:   # once a second
                self.background()
                self.watch_x4_page()
            target = self.game.target
            # The log of an X4 this launcher started (generation 1 on), from that start on. Not before: the target is
            # set inside launch(), before the profile is wiped and X4 starts, and the log there then is another X4's
            # (29 Nov, #112: its LEAVE made a joiner leave the new game). lobby.Request also skips a log whose first
            # line names an earlier X4 start.
            if self.game.generation != generation and target is not None and self.game.generation > 0:
                generation = self.game.generation
                reader = lobby.Request(self.game.log_path, started_after=getattr(self.game, 'started_at', None))
                kept = request_start(self.game)
                if kept is not None:   # an X4 kept from the last round: its earlier requests are done
                    reader.offset, reader.checked = kept, True
                written = None
            text = reader.poll() if reader is not None else None
            if reader is not None and reader.not_owned != lacks:   # (a new X4's rows say it anew)
                lacks = reader.not_owned
                if lacks:
                    self.flow.x4_lacks(lacks)
            if text and text.strip().upper() == 'LEAVE' and reader.ids_refused \
                    and may_start_over(self.game, self.flow.session_info.get('rejoin')):
                # the ended page of an X4 that refused its runtime IDs asks it by itself. That X4 starts again into the same
                # round (start_over): its player has not left (24 Dec, ib3: the server had given the slot up)
                self.log('lobby: the page of the X4 that refused asks LEAVE: not passed on, X4 starts again for this round')
                text = None
            if text:
                if text.split('|', 1)[0].strip().upper() in ('LEAVE', 'CANCEL'):
                    self.left = True   # the player's own leave: a kept X4's round that ends so is not a stuck one
                self.log(f'lobby: the page asks {text[:80]}')
                progress.request(text)
                self.flow.request(text, **({'word': reader.word} if reader.word else {}))
            stamp, phase, lines, fields = self.flow.state.view()
            if stamp != observed:   # the progress window follows the page's phases (progress.py)
                observed = stamp
                progress.phase(phase, lines, fields)
            if stamp != written and target is not None:
                written = stamp
                self.write(target / 'lobby' / 'state.lua', self.flow.state.text())

    def write(self, path, text):
        for destination in (path, self.mirror):
            if destination is None:
                continue
            try:
                lobby.write_atomic(destination, text)
            except OSError:   # the view is being made again (a restart): the next stamp writes it
                pass


def auto_request(auto):
    """--auto (an older test switch) as a request: host, join (the clipboard), or an invite code."""
    if not auto:
        return ''
    if auto == 'host':
        return 'HOST'
    if auto == 'join':
        return 'JOIN'
    return 'JOINCODE|' + auto


def master_url(o, kit):
    """--master, else the kit's (masterclient.master_url: X4MP_MASTER, else master.json beside the kit); None with
    --no-master or without package 2's client."""
    if o.no_master:
        return None
    if o.master:
        return o.master
    module = netplay.Network().get('masterclient')
    finder = getattr(module, 'master_url', None) if module else None
    if not callable(finder):
        return None
    return finder(kit.root)


def run(o, log=print):
    """x4ls lobby for every kit without a server: see the module text. With --player-closes, a session whose player
    chose Back to the Multiplayer page on its ended page (the result's to_page) starts X4 again on the page: a new
    lobby run without the first request (an X4 that ran a session holds its gate DLL, so a new game needs a new X4).
    A session that ended for the restart after a desync (rejoin.py; the result's rejoin) goes on in a new round by itself:
    the host continues the desync save, every other PC joins it again. The progress window (progress.py) follows every
    round; an unfinished wait it shows ends with why when the run ends."""
    result = None
    try:
        return run_rounds(o, log)
    except BaseException as error:   # the window says it (progress.Feed.end: a failure with the reason)
        result = {'ended': str(error) or type(error).__name__, 'error': not isinstance(error, KeyboardInterrupt)}
        raise
    finally:
        feed = progress.FEED
        if feed is not None:
            progress.end(result if result is not None else getattr(feed, 'last_result', None))


def run_rounds(o, log=print):
    kept = None
    try:
        while True:
            result = run_once(o, log) if kept is None else run_once(o, log, kept=kept)
            kept, HANDED[0] = HANDED[0], None   # this round's X4, kept open for the next round (hand_over)
            o = next_round_options(o, result, log)
            if o is None:
                return result
    finally:
        from . import nethost
        netkit.drop_packs_ahead()
        nethost.cancel_pre_upload(log)
        release_reports(log, 'no next round')   # a report held for a round that does not come is made before the end
        if kept is not None and kept.proc is not None and kept.proc.poll() is None:   # no round took it: closed
            log(f'{netkit.RESTART_MARK}: lobby X4 pid {kept.proc.pid} kept for a next round that did not come: closed')
            session.kill(kept.proc.pid)


def next_round_options(o, result, log=print):
    """The options of the next lobby round (the restart after a desync, Back to the Multiplayer page), or None: the run
    is over."""
    if progress.FEED is not None:
        progress.FEED.last_result = result
    again = rejoin.next_round(result, result.get('rejoin_info') if isinstance(result, dict) else None)
    if again:
        rejoin.ROUNDS[0] += 1
        info = rejoin.next_info(result, dict(result['rejoin_info']), log)
        host = result['rejoin'].get('role') == 'host'
        log(f"lobby: the restart after a desync ({'host' if host else 'joiner'}): a new round with {again[:60]}")
        progress.event('round', host=host)
        for name in ('X4LS_TEST_DESYNC', 'X4LS_TEST_SCRIPT'):   # a test's forced desync and script: the first session only
            if os.environ.get(name) and not os.environ.get('X4LS_TEST_DESYNC_KEEP'):
                os.environ.pop(name)
                log(f'lobby: {name} applies to the first session only (X4LS_TEST_DESYNC_KEEP=1 keeps it)')
        return dataclasses.replace(o, request=again, auto='', page_first=False, restarted='',
                                   rejoin=info, auto_start=True if host else getattr(o, 'auto_start', False),
                                   start_after=rejoin.START_AFTER_S if host else getattr(o, 'start_after', 0),
                                   load_wait=min(int(getattr(o, 'load_wait', 30) or 30), rejoin.LOAD_WAIT_S))
    if not (getattr(o, 'player_closes', False) and isinstance(result, dict) and result.get('to_page')):
        return None
    if result.get('inplace'):
        log('lobby: back to the Multiplayer page in place: X4 stays open on the page')
    else:
        log('lobby: back to the Multiplayer page: X4 starts again on the page')
        progress.begin('page')   # no X4 window until it is back on the page: the window says so
    changes = {'request': '', 'auto': '', 'page_first': False, 'restarted': ''}
    if getattr(o, 'rejoin', None) is not None:
        changes.update(rejoin=None, auto_start=False, start_after=0)
    elif hasattr(o, 'rejoin'):
        changes['rejoin'] = None
    return dataclasses.replace(o, **changes)


def run_once(o, log=print, kept=None):
    """One lobby: the page, a game, its session (run's loop starts the next one). kept: the last round's X4, open at its
    start menu for this round (hand_over: the resync in place)."""
    if getattr(o, 'shots', None) and not getattr(o, 'page_preview', None):
        raise SystemExit('--shots needs --page-preview')
    if getattr(o, 'preview_pipe', False) and not getattr(o, 'page_preview', None):
        raise SystemExit('--preview-pipe needs --page-preview')
    if getattr(o, 'page_preview', None):
        preview_states(o.page_preview)   # a bad file stops here, before X4 starts
    kit = netkit.Kit(o.kit or netkit.kit_root_of_checkout(), overlay=o.overlay, snapshot=o.snapshot)
    own = kit.own_session()
    if own is not None:
        extension.verify_overlay(own.overlay)
    if not 0 <= o.lane <= len(profile.PROFILES):
        raise SystemExit(f'--lane must be 1..{len(profile.PROFILES)} (0: the first free one)')
    install = game.install_of(o.game)   # first: X4 from GOG needs no Steam
    ok, message = steam.status()
    if not ok and not o.steam_fix:
        raise SystemExit(message)
    game.verify_exe(install)
    lanes = Path(o.lanes) if o.lanes else game.lanes_root(install)
    o.own_lobby = own_lobby(o)   # it takes the Steam name (player_name), in every later round too (next_round_options)
    if kept is not None:   # this lane's own X4, kept open by the last round (its record names it)
        pass
    elif not o.lane:
        o.lane = lobby.free_lane(o.state, lanes, log)
    elif lobby.lane_in_use(o.state, o.lane, log):
        raise SystemExit(f'lane {o.lane} is in use: its X4 window is still open')
    o.master_url = master_url(o, kit)
    if Path(o.runs) == session.ROOT / '.local/runs':
        o.runs = game.default_runs(session.ROOT)
    run_dir = o.runs / (time.strftime('%Y%m%d-%H%M%S') + f'-lobby{o.lane}')
    run_dir.mkdir(parents=True)
    perflog.set_run_dir(run_dir)
    perflog.set_local_dir(Path(o.runs).parent)
    log = run_log(run_dir, log)
    o.state.mkdir(parents=True, exist_ok=True)
    if not getattr(o, 'page_preview', None):   # the launcher's progress window (progress.py), one feed for every round
        progress.feed_for(o.state / f'progress-{o.lane}.json', log=log, lane=o.lane, log_path=run_dir / 'launcher.log')
        log = progress.logger(log)
        # the X4 Online icon's wait (its first stage began it at the click) goes on here: X4's profile, X4, its menu
        progress.go_on(o.request or auto_request(o.auto))
    state_file = o.state / f'lobby-{o.lane}.json'
    record = lobby.launcher_record(run_dir)   # the pid with its stamp: a reused pid is not this launcher (12 Dec)

    def save_record():
        state_file.write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
    if kept is not None:
        lobby_game = kept
        lobby_game.o, lobby_game.run_dir, lobby_game.record, lobby_game.save_record, lobby_game.log = (
            o, run_dir, record, save_record, log)
        record['views'].append(str(lobby_game.view))
        record['pids'].append(lobby_game.proc.pid)
        lobby.stamp_pid(record, lobby_game.proc.pid)
        if o.request or auto_request(o.auto):
            log(f'resync in place: this round plays in X4 pid {lobby_game.proc.pid} (kept open, session '
                f'{lobby_game.played + 1} of this X4)')
        else:
            log(f'lobby: back on the Multiplayer page in X4 pid {lobby_game.proc.pid} (kept open, session '
                f'{lobby_game.played + 1} next)')
    else:
        lobby_game = LobbyGame(o, install, lanes / f'c{o.lane}', o.lane, run_dir, record, save_record, log)
    save_record()
    if getattr(o, 'page_preview', None):
        result = {'outcome': 'failed'}
        if o.steam_fix:
            steam.fix(o.state / 'steam-fix.json')
        try:
            result = run_preview(o, lobby_game, log)
        finally:
            finish(o, lobby_game, run_dir, state_file, result, log)
        return result
    lobby_game.hosted_rows = kit.kind == 'release'
    if kit.kind == 'release':   # an upgrade's installer set the sessions of the release before aside (host-*.kept)
        netkit.restore_kept_sessions(kit, log)
    backend = LobbyBackend(o, kit, lobby_game, run_dir, log)
    start_machine_facts(Path(o.runs).parent, kit, install, log)
    config = netplay.FlowConfig(kit=kit, release=kit.release, master_url=o.master_url, port=o.port, advertise=o.bind,
                                load_wait=o.load_wait, mode=o.mode or netkit.HOST_SESSION_MODE,
                                base_start=o.base_start or netkit.HOST_SESSION_START,
                                auto_start=bool(getattr(o, 'auto', '') or getattr(o, 'auto_start', False)),
                                start_after=int(getattr(o, 'start_after', 0) or 0), rejoin=getattr(o, 'rejoin', None),
                                lane=int(getattr(o, 'lane', 0) or 0),
                                relay_only=bool(getattr(o, 'relay_only', False)),
                                dropin_direct=bool(getattr(o, 'dropin_direct', False)))
    flow = netplay.Flow(config, backend, log=log)
    backend.flow = flow
    restarted = str(getattr(o, 'restarted', '') or '').strip()
    if restarted:   # the Steam helper started this X4 for a game: its page says so in every phase
        flow.state.stick(restarted=f'Restarted into the multiplayer profile for {restarted}'[:netplay.LINE_MAX_CHARS])
    log(f'lobby: kit {kit.kind} {kit.root or session.ROOT}, release {kit.release}, master '
        f'{"none (LAN only)" if not o.master_url else "configured"}')
    try:
        from . import playername
        pname, psource = player_name(o, lobby_game.profile_id)
        sname = pname if psource == 'steam' else playername.steam_username(own_lobby(o))
        log(playername.identity_line(name=pname, steam_name=sname))
    except Exception:   # noqa: BLE001
        pass
    pump = Pump(lobby_game, flow, o.state_mirror, log, kit=kit)
    relay = None
    relay_log = None
    result = {'outcome': 'failed'}
    start = None
    if o.steam_fix:
        steam.fix(o.state / 'steam-fix.json')
    try:
        pump.start()
        result, start = round_start(o, flow, lobby_game, backend, log, pump=pump)
        if start is not None and start.late:
            result = late_join(o, flow, lobby_game, start, log)
        elif start is not None:
            relay, relay_log = start_relay(o, start, run_dir, record, save_record, log)
            result = play_session(o, flow, lobby_game, start, relay, run_dir, log)
            if note_ids_refused(lobby_game, result, log) or load_again(result):
                result = over_again(o, flow, lobby_game, start, relay, run_dir, result, log)
    except SystemExit as error:   # the log's last row and the summary say why, not 'failed' alone (28 Dec)
        if isinstance(result, dict):
            result.setdefault('ended', str(error))
        log(f'lobby: it ends here: {error}')
        raise
    finally:
        flow.end_session(result)
        pump.stop()
        if relay is not None and relay.poll() is None:
            session.kill(relay.pid)
        if relay_log is not None:
            relay_log.close()
        if start is not None and getattr(start, 'turn_bridge', None) is not None:
            try:
                start.turn_bridge.close()
            except OSError:
                pass
        if start is not None and not start.late:
            start_resync_pre_upload(o, flow, lobby_game, result, log)
        handed = start is not None and not start.late and hand_over(o, flow, lobby_game, result, log)
        finish(o, lobby_game, run_dir, state_file, result, log, keep=handed)
        if start is not None:   # a game was played: its automatic report (sent once nobody plays; report.py)
            game_over(flow, result, run_dir, handed, log, beside=resync_follows(result))
    return result


def round_start(o, flow, lobby_game, backend, log, pump=None):
    """wait_for_start, then the reports held for this round (game_over) made: its game loads now, or it has none."""
    result, start = wait_for_start(o, flow, lobby_game, backend, log, pump=pump)
    release_reports(log, 'this round\'s game loads' if start is not None else 'this round ended without a game')
    return result, start


def note_ids_refused(lobby_game, result, log):
    """A round whose X4 refused its runtime IDs at the start (IDS_REFUSED in the probe's refusal): that X4 is marked
    (LobbyGame.ids_spent), so its next take is refused and X4 starts again once with the session (IDS_SPENT). True
    when marked."""
    why = result.get('refused_why') if isinstance(result, dict) else None
    if not why or not any(IDS_REFUSED in str(text) for text in why.values()) or lobby_game is None:
        return False
    lobby_game.ids_spent = True
    log(f'host: X4 restart next: {IDS_SPENT}')
    return True


def may_start_over(lobby_game, info):
    """True when a refusal of this round's runtime IDs is followed by start_over: an X4 kept from an earlier session (one
    in its first session refuses for another reason, and a new one would refuse the same way)."""
    return isinstance(info, dict) and info.get('role') in ('host', 'join') and int(getattr(lobby_game, 'played', 0) or 0) >= 2


def load_again(result):
    """'never' / 'asked' when this round ended because its X4 did not load, 'own_game' because its player had opened another
    game in it (loadguard, session.monitor_play)."""
    return result.get('load_again') if isinstance(result, dict) else None


def load_guard(o, flow, lobby_game, arm_at, log):
    """The watches over this PC's load (loadguard.py): every round's for a game the player opened himself, and a resync's round
    for a load that does not come, but not in the round's second X4 (started again for that once already: never twice)."""
    info = flow.session_info.get('rejoin')
    refused = lambda names: x4_refuses(flow, lobby_game, names, log)   # noqa: E731
    if not getattr(o, 'rejoin', None) or not isinstance(info, dict) or info.get('role') not in ('host', 'join') \
            or getattr(lobby_game, 'over_round', None) == rejoin.ROUNDS[0]:
        return loadguard.OwnGame(refused=refused)
    # (nobody presses the window's button at a headless server: its X4 that hangs in the load is started again at once)
    asked = progress.load_asked if getattr(o, 'server', None) is None else lambda: True
    return loadguard.OwnGame(loadguard.Guard(arm_at, log, hangs=progress.load_hangs, asked=asked), refused=refused)


def x4_refuses(flow, lobby_game, names, log):
    """X4 refuses the session's save for extensions it runs without (loadguard.OwnGame): the others hear it by this player's own
    step while the guard still holds the round (loadview.Share), then the round ends here. (): the load goes on after all."""
    flow.session_info['x4_lacks'] = tuple(names)
    loadview.refuse(dlcs.there(names) if names else '')
    if names:
        log(f'load guard: X4 refuses the save: it runs without {game.dlc_names(names)}')
        lacks = getattr(lobby_game, 'x4_lacks', None)
        if callable(lacks):
            lacks(names)


def start_over(o, flow, lobby_game, start, relay, run_dir, result, log):
    """A kept X4 that refused its runtime IDs at a resync starts again into the SAME round (24 Dec: its player was out for
    good). The others wait for it at the load, as for any slow PC: this launcher tells the relay that its player lives
    (session.Alive) until the new X4's own session does. The page hears 'loading' meanwhile (session_started): a new X4's
    page runs the session's config once, at its first 'session', and it is not written yet. The running game cannot be
    joined instead: every place of it was taken at its start (test game ib2). Returns the new session's result, or
    `result` when there is none: X4 closed by its player, or it did not start (the relay is told: the others play on).
    The same way for an X4 that did not load (load_again, 25 Dec), which then need not be a kept one, and for one whose
    player had opened a game of his own (28 Dec), in every round."""
    why = load_again(result)
    if result.get('exited') or not (why or may_start_over(lobby_game, flow.session_info.get('rejoin'))):
        return result
    if why != 'own_game':
        lobby_game.over_round = rejoin.ROUNDS[0]   # once a round (load_guard)
    if why == 'own_game':
        lobby_game.own_game = True
        log(f'{netkit.RESTART_MARK}: {loadguard.OWN_TEXT} The others wait at the load')
        flow.session_info['load_note'] = loadguard.OWN_TEXT   # the page's line until the load
        progress.load_again(loadguard.OWN_TEXT)
    elif why:
        text = loadguard.NEVER_TEXT if why == 'never' else loadguard.ASKED_TEXT
        log(f'{netkit.RESTART_MARK}: load guard: {text} The others wait at the load')
        flow.state.stick(resync={'phase': 'restarting', 'text': text, 'running': True, 'news': text})
        progress.load_again(text)
    else:
        log('resync in place: this X4 could not take the continued game: X4 starts again for it, the others wait at the load')
    rejoin.resync_step(log, 'x4_restart')
    flow.session_started.clear()   # until play_session has written the config (Flow.session_running)
    alive = session.Alive(start.relay_host, start.port, start.token, {o.lane: start.slot},
                          live=lambda _: not flow.session_started.is_set()).start()
    try:
        lobby_game.start(lobby_game.form)
        page_up(lobby_game, START_OVER_PAGE_S, log)
        again = dataclasses.replace(start, arm_at=int(time.time()) + PAGE_WAIT_MARGIN_S + 3, arm_shift=0)
    except (Exception, SystemExit) as error:   # noqa: BLE001 - the others are not held for a player who cannot come
        log(f'resync in place: X4 did not start again ({type(error).__name__}: {error}): the others play on')
        alive.gone(o.lane)
        alive.stop()
        return result
    try:
        return play_session(o, flow, lobby_game, again, relay, run_dir, log)
    finally:
        alive.stop()


def over_again(o, flow, lobby_game, start, relay, run_dir, result, log):
    """start_over, once a round. A player who opens a game of his own in the new X4, too, is out of this one: the others hear
    it at once, and the window says why."""
    if load_again(result) == 'refused':   # another start of X4 would not change it
        names = flow.session_info.get('x4_lacks') or ()
        return out_of_it(o, start, result, ' '.join(dlcs.lacks_lines(names, 'this game', 'play')), log,
                         'the save needs what X4 does not have here')
    again = start_over(o, flow, lobby_game, start, relay, run_dir, result, log)
    if again is result or load_again(again) != 'own_game':
        return again
    lobby_game.own_game = True
    return out_of_it(o, start, again, loadguard.OWN_TWICE_TEXT, log, 'the player opened a game of his own a second time')


def out_of_it(o, start, result, text, log, why):
    """This player's round ends here, without a game: the relay lets the slot go at once. text: what the window says."""
    log(f'load guard: {why}: this round ends here, the others do not wait')
    alive = session.Alive(start.relay_host, start.port, start.token, {o.lane: start.slot}, live=lambda _: False).start()
    alive.gone(o.lane)
    alive.stop()
    return {**result, 'outcome': 'failed', 'ended': text, 'error': True}


def resync_follows(result):
    """True when a resync's next round follows this one in this launcher (rejoin.next_round) and resync-net is on: the
    ended round's report is then made beside it also when X4 restarts (g9, 18 Dec: the host's continue waited 28 s
    for the desync report's last part and the end report's zip)."""
    if not netplay.resync_net() or not isinstance(result, dict):
        return False
    try:
        return bool(rejoin.next_round(result, result.get('rejoin_info')))
    except Exception:   # noqa: BLE001 - unknown: as before
        return False


def game_over(flow, result, run_dir, handed, log, beside=False):
    """The played round's end: its automatic report and the host's end record (flow.game_over). A round handed over to
    the next one in the same X4 (the resync in place) makes them in a thread at the lowest priority: the next round's
    continue does not wait for them (13 Dec, fastsync-1: the report's zip held the owner's resyncs 12 and 22 s between
    'is at its start menu' and the continue). beside: a resync's next round follows with X4 restarted (resync_follows):
    the same thread. That thread waits first until the next round's game loads (REPORT_HOLD_SWITCH: hold_report,
    release_reports). Returns that thread, else None (made here, before the launcher goes on).
    First of all, for the next X4 may start before the rest: an end inside X4's frame generation (framegen)."""
    if callable(getattr(flow, 'frame_generation_ended', None)):
        try:
            flow.frame_generation_ended(result, run_dir)
        except Exception as error:   # noqa: BLE001 - never stops the report or the next round
            log(f'netplay: the ended round\'s frame generation: {type(error).__name__}: {error}')
    if not handed and not beside:
        flow.game_over(result, run_dir)
        return None
    is_to_page = isinstance(result, dict) and bool(result.get('to_page')) and not result.get('rejoin')
    hold = hold_report() if report_hold_on() and not is_to_page else None
    if hold is not None and callable(getattr(flow, 'end_now', None)):   # its quick part now (netplay.Flow.end_now)
        try:
            flow.end_now(run_dir)
        except Exception as error:   # noqa: BLE001 - game_over does it again later
            log(f'netplay: the ended round\'s end: {type(error).__name__}: {error}')

    def run():
        from . import report
        report.low_priority()
        if hold is not None and not hold.wait(REPORT_HOLD_S):
            log(f'netplay: the ended round\'s report is made now (the next round\'s game did not load within '
                f'{REPORT_HOLD_S} s)')
        made = time.monotonic()
        try:
            flow.game_over(result, run_dir)
        except Exception as error:   # noqa: BLE001 - a report never stops the next round
            log(f'netplay: the ended round\'s report: {type(error).__name__}: {error}')
        if beside and not handed:
            log(f'resync net: the ended round\'s report {int(round((time.monotonic() - made) * 1000))} ms '
                'beside the next round')
    log('netplay: the ended round\'s report is made beside the next round '
        + ('(resync in place)' if handed else '(resync, X4 restarted)')
        + (', once its game loads' if hold is not None else ''))
    worker = threading.Thread(target=run, name='netlobby-game-over', daemon=False)
    worker.start()
    return worker


def run_log(run_dir, printer):
    """The launcher's own lines are part of the run folder; no line, whatever it names, ends the game (console.kept)."""
    return console.kept(run_dir / 'launcher.log', printer)


TEST_PICKS_HOLD_S = 180    # the longest a test's first request waits for the page's picks
TEST_PICKS_QUIET_S = 8.0   # the picks are through when none came for this long after the last one (a host's budget
                           # row turns active only once its rule came back)


def hold_for_page_picks(o, flow, lobby_game, log, picks=None, clock=time.monotonic, sleep=time.sleep):
    """A test only (X4LS_TEST_PAGE_PICKS with --page-first): the first request (a join's code, a host) waits until the
    page's picks went through its own dropdowns (their CARD| / CARDRULES| / LOADING| requests), as a player picks a custom
    start or the host's rules before pressing Join or Host: the page's pick rows are active only while it is idle. Without the
    test switch nothing waits. 'taken', 'timeout', 'closed' or None (no hold)."""
    picks = lobby.test_page_picks() if picks is None else picks
    if not picks or not getattr(o, 'page_first', False):
        return None
    log(f'lobby: test: the first request waits for the page picks {";".join(picks)[:80]}')
    begun = clock()
    while clock() - begun < TEST_PICKS_HOLD_S:
        if lobby_game.exited():
            return 'closed'
        at = getattr(flow, 'page_pick_at', None)
        if at is not None and clock() - at >= TEST_PICKS_QUIET_S:
            log('lobby: test: the page picks went through; the first request goes on')
            return 'taken'
        sleep(PUMP_S)
    log(f'lobby: test: no page pick within {TEST_PICKS_HOLD_S} s; the first request goes on')
    return 'timeout'


def _empty_working_set_win32(pid):
    """Best-effort working-set trim on Windows via psapi.EmptyWorkingSet / SetProcessWorkingSetSizeEx."""
    if sys.platform != 'win32' or not pid:
        return False
    import ctypes
    from ctypes import wintypes
    try:
        kernel = ctypes.windll.kernel32
        kernel.OpenProcess.restype = wintypes.HANDLE
        handle = kernel.OpenProcess(0x0400 | 0x0100, False, int(pid))   # QUERY_INFORMATION | SET_QUOTA
        if not handle:
            return False
        try:
            try:
                psapi = ctypes.windll.psapi
                if psapi.EmptyWorkingSet(wintypes.HANDLE(handle)):
                    return True
            except (OSError, AttributeError):
                pass
            size_max = ctypes.c_size_t(-1)
            return bool(kernel.SetProcessWorkingSetSizeEx(wintypes.HANDLE(handle), size_max, size_max, 0))
        finally:
            kernel.CloseHandle(wintypes.HANDLE(handle))
    except (OSError, AttributeError):
        return False


def activate_chosen_mods(install, log=print):
    """When x4ls lobby boots to the Multiplayer page with no initial request, activate the user's persisted
    mods.chosen() before launching X4 if non-empty and all chosen mods are installed & valid, so repeat modded hosting
    needs 0 mod-change restarts. Returns the activated record (or [] if skipped / missing)."""
    if mods.key():
        return mods.active_record()
    if not install or not Path(install).is_dir():
        return []
    try:
        names = mods.chosen()
    except OSError:
        return []
    if not names:
        return []
    try:
        cache = mods.default_cache()
        entries, missing = mods.host_entries(install, names, cache)
        cache.save()
    except (OSError, mods.ModError) as error:
        log(f'lobby: chosen mods not pre-activated at boot ({error})')
        return []
    if missing or not entries:
        return []
    record = mods.activate_ticked(entries)
    if record is None:   # a game was asked for meanwhile, and has its own
        return mods.active_record()
    log('lobby: pre-activated chosen mods at boot: ' + ', '.join(m['folder'] for m in record))
    return record


def activate_chosen_dlcs(flow, log=print):
    """The page's X4 starts without the DLC packs the host turned off (dlcs.py), so that the new game is made and hosted
    in it without another start of X4."""
    activate = getattr(flow, 'activate_host_dlcs', None)
    if not callable(activate):
        return ()
    try:
        return activate(beside=True)
    except (OSError, SystemExit, ValueError) as error:
        log(f'lobby: the DLC packs turned off were not read at boot ({error})')
        return ()


def wait_for_start(o, flow, lobby_game, backend, log, pump=None):
    """The menu: X4 started (unless the first request hosts: its job starts X4 with the session), the requests, until
    a session starts or X4 is closed. (result, SessionStart or None). A round in an X4 kept from the last one (resync in
    place) whose host or join ends without a start, or brings none within INPLACE_ROUND_WAIT_S, falls back once to the
    restart of before (InPlaceGuard): never a player left at 'Joining the game'."""
    first = o.request or auto_request(o.auto)
    first_request = netplay.parse_request(first) if first else None
    kept_open = getattr(lobby_game, 'again', False) is True and lobby_game.open()
    kept = first and getattr(lobby_game, 'again', False) is True   # an X4 kept from the last round (hand_over)
    guard = InPlaceGuard(flow, lobby_game, first, log, pump) if kept else None
    # A first host, continue or join (the Steam helper's hand-over, x4ls host, x4ls join, the round after a restart after
    # a desync: rejoin.py) starts no X4 of its own here: its job
    # starts X4 with the session, so the player's one restart goes straight into the game. (A first join used to start
    # the page first and then X4 again with the session: two X4s for one join.) If the job fails before that, the page
    # is started below to say why. When returning to the Multiplayer page in place (kept_open), X4 is already open at
    # its start menu so no restart or lobby_game.start() is needed.
    if not kept_open and (first_request is None or not (first_request.kind in ('HOST', 'CONTINUE') or first_request.joins)
                          or getattr(o, 'page_first', False)):
        if first_request is None:
            activate_chosen_mods(getattr(lobby_game, 'install', None), log)
            activate_chosen_dlcs(flow, log)
        lobby_game.start(backend.default_form())
    if first:
        hold_for_page_picks(o, flow, lobby_game, log)
        log(f'lobby: first request {first[:80]}')
        progress.request(first)
        flow.request(first)
    started = time.time()
    while True:
        time.sleep(PUMP_S)
        start = flow.take_start()
        if start is not None:
            return {'outcome': 'failed'}, start
        if lobby_game.exited():
            return {'outcome': 'closed', 'ended': 'X4 was closed in the menu'}, None
        keep = getattr(o, 'server', None)   # x4ls server: a stop was heard only once the round had begun (RESTART waits for that)
        if keep is not None and keep.stopped_between(of=('STOP',)):
            return {'outcome': 'closed', 'ended': 'the server was stopped'}, None
        if getattr(backend, 'single', False):   # Single-player (helper.pyw --steam-play starts X4 for it)
            return {'outcome': 'closed', 'ended': 'single-player'}, None
        if guard is not None:
            guard.check(backend)
        if not lobby_game.started_once and not lobby_game.busy and flow.state.phase in ('idle', 'error', 'hosting', 'waiting'):
            lobby_game.start(backend.default_form())   # failed before X4 started, or lobby-first waiting room needs X4 open
        if o.lobby_timeout and time.time() - started > o.lobby_timeout:
            return {'outcome': 'failed', 'ended': f'no game within {o.lobby_timeout} s'}, None


class InPlaceGuard:
    """A round in an X4 kept from the last round (hand_over): when its host or join job ends without a start (and the
    player did not ask LEAVE or CANCEL), or no start comes within INPLACE_ROUND_WAIT_S, the round falls back once to the
    restart of before: said on the page and in the log, the job cancelled, the kept X4 closed, the round's first request
    asked again (its job starts a new X4 with the session, as in 0.26.5.1). Live 11 Dec (0.26.5.2): a joiner's round
    whose join had ended stood at 'Joining the game' with X4 at its start menu until the player closed it."""

    def __init__(self, flow, lobby_game, first, log, pump=None, wait_s=None, gone_s=None):
        self.flow, self.game, self.first, self.log, self.pump = flow, lobby_game, first, log, pump
        self.began = time.time()
        self.wait_s = INPLACE_ROUND_WAIT_S if wait_s is None else wait_s
        self.gone_s = INPLACE_GONE_S if gone_s is None else gone_s
        self.gone_since = None
        self.fell_back = False
        self.page_shown = False

    def job_alive(self):
        job = getattr(self.flow, 'job', None)
        try:
            return job is not None and bool(job.alive())
        except Exception:   # noqa: BLE001 - a job that cannot say counts as gone
            return False

    def check(self, backend=None):
        if self.fell_back:
            # the restarted round's job failed before its X4 started: the page shows why (as a first host's failure does)
            if (not self.page_shown and backend is not None and getattr(self.game, 'proc', None) is None
                    and not self.job_alive() and self.flow.state.phase in ('idle', 'error')):
                self.page_shown = True
                self.game.start(backend.default_form())
            return
        if self.pump is not None and getattr(self.pump, 'left', False):
            return   # the player left on the page: the page stays, as in any round
        now = time.time()
        if self.job_alive():
            self.gone_since = None
        elif self.gone_since is None:
            self.gone_since = now
        if self.gone_since is not None and now - self.gone_since >= self.gone_s:
            self.fall_back(f'its {"host" if self.first.upper().startswith(("HOST", "CONTINUE")) else "join"} ended '
                           f'without a start (phase {self.flow.state.phase})')
        elif now - self.began >= self.wait_s:
            self.fall_back(f'no start within {self.wait_s:.0f} s')

    def fall_back(self, why):
        self.fell_back = True
        self.log(f'{netkit.RESTART_MARK}: resync in place: this round {why}: X4 closes and comes back by itself with the '
                 'continued game')
        try:
            text = f'X4 closes this time and comes back by itself with the continued game ({why}).'
            self.flow.state.stick(resync={'phase': 'restarting', 'text': text[:netplay.LINE_MAX_CHARS], 'running': True,
                                          'news': text[:netplay.LINE_MAX_CHARS]})
        except Exception as error:   # noqa: BLE001 - the words are never worth more than the restart
            self.log(f'resync in place: the page was not told: {type(error).__name__}: {error}')
        job = getattr(self.flow, 'job', None)
        if job is not None:
            try:
                job.cancel()
            except Exception as error:   # noqa: BLE001
                self.log(f'resync in place: the job was not cancelled: {type(error).__name__}: {error}')
        with self.game.lock:   # X4 closed (its log kept); the request's job starts a new one with the session
            self.game.busy = True
            try:
                self.game.stop_process('the resync in place falls back to the restart')
            finally:
                self.game.busy = False
            self.game.again, self.game.log_from, self.game.requests_from = False, None, None
        progress.request(self.first)
        self.flow.request(self.first)


def start_relay(o, start, run_dir, record, save_record, log):
    """Direct and LAN modes: the relay on this PC (netplay.host_address), allowing what the host's lobby saw."""
    if start.relay is None:
        return None, None
    plan = start.relay
    play = play_options(o, start)
    # every slot but this PC's (1, or in a continued game the player who continued it here: hostslot, 7 Dec)
    # and the drop-in slots: those join while the game runs (11 Dec: the join path on this PC's relay, --join --absent,
    # this PC the saver; nethost.serve_drop_ins serves the join files)
    play.open_slots = tuple(sorted(getattr(start, 'open_slots', ()) or ()))
    # a slot is a slot (hotjoin-1): a session built with rejoin slots (build_play_overlay --rejoin) runs them as such on
    # this PC's relay; the ones nobody took at the Start are dropped from tick 0 and joined while the game runs
    play.rejoin_slots = tuple(sorted(recipe_rejoin(start.overlay)))
    play.gone_at_start = tuple(sorted(k for k in (getattr(start, 'gone_at_start', ()) or ()) if k in play.rejoin_slots))
    play.remote_slots = tuple(k for k in range(1, start.clients + 1) if k != start.slot and k not in play.open_slots)
    play.host_slot = start.slot
    play.bind = netplay.host_address()
    play.allow_from = tuple(dict.fromkeys(('127.0.0.1', *plan.allow_from)))
    play.stand_in = tuple(getattr(start, 'stand_in', ()) or ())   # a continued game's missing players: their ships stay parked
    play.net_delay_ms = session.explicit_net_delay_ms()   # a test rig's emulated round trip only (X4LS_NET_DELAY_MS)
    play.host_left_s = session.HOST_LEFT_S   # the game ends with its host, after the others saved it
    play.control_file = run_dir / session.RELAY_CONTROL   # the host's kick (nethost.kick writes 'kick K')
    play.control_file.write_text('', encoding='ascii')
    command = session.relay_command(play, plan.port, plan.token, run_dir) + ['--allow-file', str(plan.allow_file)]
    if '--stall-drop-ms' in command and '--adaptive' in command:   # this release's DLLs wait 900 s for the first permit
        command += ['--load-alive-drop-ms', str(session.OWN_RELAY_LOAD_ALIVE_MS)]
    relay_log = (run_dir / 'relay.log').open('w', encoding='utf-8')
    priority.raise_own(log=log)   # the host's launcher and relay ahead of other programs on its PC (priority.py)
    relay = subprocess.Popen(command, cwd=session.ROOT, stdout=relay_log, stderr=subprocess.STDOUT,
                             creationflags=priority.relay_flags())
    record['relay_pid'] = relay.pid
    save_record()
    log(f'lobby: relay pid {relay.pid} on UDP {plan.port} (every interface), allowed {", ".join(play.allow_from)}')
    return relay, relay_log


def recipe_rejoin(overlay):
    """The rejoin slots of a play overlay's recipe (build_play_overlay --rejoin; a slot is a slot), () for none or an older
    overlay."""
    try:
        recipe = json.loads((Path(overlay) / 'play-recipe.json').read_text(encoding='utf-8'))
    except (OSError, ValueError, TypeError):
        return ()
    slots = recipe.get('rejoin') if isinstance(recipe, dict) else None
    return tuple(k for k in slots if type(k) is int and 2 <= k <= 8) if isinstance(slots, list) else ()


def play_options(o, start):
    lookahead, tick_hz, last = session.play_settings(start.overlay, start.clients)
    if not last or not lookahead:
        raise SystemExit('the overlay has no pilot window or no lookahead: build it with tools/build_play_overlay.py')
    return session.Options(clients=start.clients, overlay=start.overlay, snapshot=start.snapshot,
                           ticks=last + session.PLAY_TAIL_TICKS, tick_hz=tick_hz, lookahead=lookahead, timeout=o.timeout,
                           width=o.width, height=o.height, play=True, stall_drop_ms=1000 * o.stall_drop,
                           close_when_over=o.close_when_over, ended_waits=getattr(o, 'player_closes', False), port=start.port,
                           adaptive=start.adaptive, window=start.window, own_window=lobby.own_settings(o) is not None)


def log_start(lobby_game):
    """Where this lane's X4 log is read from: 0, or for an X4 kept from the last round the end of that round's rows."""
    kept = getattr(lobby_game, 'log_from', None)
    return kept[1] if kept and kept[0] == getattr(lobby_game, 'generation', None) else 0


def request_start(lobby_game):
    """Where the page's requests of a kept X4 count from (Pump), or None (an X4 of this round: lobby.Request's own rule).
    After X4's 'Entering startmenu' of the menu step, never before: the ended game's page writes its LEAVE when the game
    ends (native_gate_probe.lua mp_menu_end), and that row can come after the launcher's menu word (live 11 Dec, 0.26.5.2:
    a joiner's round ended for the resync a moment before its X4 ended the game; the next round read that LEAVE as the
    player's and left the continued game it had just joined)."""
    generation = getattr(lobby_game, 'generation', None)
    for name in ('requests_from', 'log_from'):
        kept = getattr(lobby_game, name, None)
        if kept and kept[0] == generation:
            return kept[1]
    return None


def page_ran(log_path, limit=64 << 20, start=0):
    """The page row of X4's first UI state in its log (PAGE_ROWS), or None: read from the start (the row is among its
    first ones; a kept X4: from `start`, its start menu after the last round), at most `limit` bytes."""
    try:
        with open(log_path, 'rb') as f:
            f.seek(start)
            done, tail = 0, b''
            while done < limit:
                chunk = f.read(1 << 20)
                if not chunk:
                    return None
                text = tail + chunk
                for row in PAGE_ROWS:
                    if row in text:
                        return row.decode()
                tail, done = text[-64:], done + len(chunk)
    except OSError:
        return None
    return None


def wait_for_page(lobby_game, deadline, log, poll_s=0.5):
    """Until this lane's X4 has built its first UI state with the extension (PAGE_ROWS), at most until `deadline`.
    Live 3 Dec 2026 (0.25.2): an X4 started again for a story session's load order, and a joiner's first X4 when the
    join was quick, came up after the session's config was in place: that UI state had no page, and the player saw X4's
    main menu until the load instead of the Multiplayer page with the join's state. Written once the page is there,
    the config is read when the page hears 'session' (its --show opens it then). True when the page ran."""
    proc, path = getattr(lobby_game, 'proc', None), getattr(lobby_game, 'log_path', None)
    if proc is None or path is None:
        return False
    waited = time.time()
    while True:
        row = page_ran(path, start=log_start(lobby_game))
        if row is not None:
            if getattr(lobby_game, 'spawn_t0', None) is not None and not getattr(lobby_game, 'menu_logged', False):
                lobby_game.menu_logged = True
                perflog.record('launch', 'x4_spawn_to_lobby_ready',
                               (time.monotonic() - lobby_game.spawn_t0) * 1000.0, ready=row.endswith('READY'))
            if time.time() - waited >= 1:
                log(f'lobby: X4 built its menu ({row.split()[-1]}) {time.time() - waited:.0f} s after the start: '
                    'the session\'s config now')
            return row.endswith('READY')
        if proc.poll() is not None or time.time() >= deadline:
            log('lobby: no menu of this X4 yet: the session\'s config now (its first UI state has no page)')
            return False
        time.sleep(poll_s)


def page_up(lobby_game, wait_s, log, check=None, poll_s=0.5):
    """True once this lane's X4 has run the page (its READY row), within wait_s; False when it did not (X4 gone, no
    X4, the row of an X4 that started with the session's files, the time up). check() between looks (a cancel)."""
    proc, path = getattr(lobby_game, 'proc', None), getattr(lobby_game, 'log_path', None)
    if proc is None or path is None:
        return False
    began = time.time()
    while True:
        row = page_ran(path, start=log_start(lobby_game))
        if row is not None:
            if getattr(lobby_game, 'spawn_t0', None) is not None and not getattr(lobby_game, 'menu_logged', False):
                lobby_game.menu_logged = True
                perflog.record('launch', 'x4_spawn_to_lobby_ready',
                               (time.monotonic() - lobby_game.spawn_t0) * 1000.0, ready=row.endswith('READY'))
            if time.time() - began >= 1:
                log(f'lobby: the page is up {time.time() - began:.0f} s after X4\'s start menu')
            return row.endswith('READY')
        if proc.poll() is not None or time.time() - began >= wait_s:
            if wait_s > 0:
                log(f'lobby: no page of this X4 within {wait_s:.0f} s: the load keeps the long wait')
            return False
        if check is not None:
            check()
        time.sleep(poll_s)


def play_session(o, flow, lobby_game, start, relay, run_dir, log):
    """The start: the session into config.lua (once X4's first UI state has the page, before the page hears 'session'),
    then x4ls play's monitor."""
    if not Form(start.overlay, start.snapshot, start.clients).same(lobby_game.form):
        raise SystemExit('the session to load is not the one this X4 runs (the flow installs it before the start)')
    arm_at = netplay.local_arm(start)   # a master game's second by this PC's clock (armclock), else the start's
    with awake.begin(lambda: getattr(lobby_game, 'proc', None), log) as awakened:   # minimized, X4 never hears of the session
        return play_awake(o, flow, lobby_game, start, relay, run_dir, log, arm_at, awakened)


def play_awake(o, flow, lobby_game, start, relay, run_dir, log, arm_at, awakened):
    """The start and the session of an X4 that is watched until its library is armed (awake.py)."""
    wait_for_page(lobby_game, arm_at - PAGE_WAIT_MARGIN_S, log)
    away = nothere.slots(start, getattr(o, 'rejoin', None))
    if away:
        log(f'lobby: nobody plays place(s) {", ".join(map(str, away))} of this game: not named as gone')
    progress.not_here(away)
    text = lobby.session_config(start.overlay, lobby_game.files, start.slot, start.port, start.token, start.clients,
                                lobby_game.profile_id, arm_at, start.relay_host, adaptive=start.adaptive,
                                window=start.window, chat_name=player_name(o, lobby_game.profile_id)[0] or None,
                                chat_keys=own_chat_lines(o, lobby_game.profile_id, log) + again_line(flow),
                                timelines=timelines.own_line(log), hosted_rows=getattr(lobby_game, 'hosted_rows', False),
                                host_slot=getattr(start, 'host_slot', 1) or 1, not_here=away)
    again = bool(getattr(lobby_game, 'again', False))
    log_from = log_size(lobby_game.log_path) if again else None   # a kept X4: the last round's rows are read already
    left = inplace_prepare(lobby_game, start, again, log)
    text += inplace_lines(left)
    text += sides_line(flow)
    text += foreign_lines(lobby_game, again=again)   # fail-closed floor rebuild for reused or capture-kept X4
    if mods.borrowed():   # from here on X4 keeps the game's mod options in this profile, not the player's own
        modoptions.plays_borrowed(profile.profile_dir(lobby_game.profile_id))
    lobby.write_atomic(lobby_game.target / 'ui/config.lua', text)
    installed = run_dir / f'client{o.lane}' / 'installed'
    installed.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(lobby_game.target / 'ui/config.lua', installed / 'x4_lan_lab-config.lua')
    status_file = run_dir / 'desync-status.json'
    flow.session_running(run_dir=run_dir, tick=lambda: relay_tick(status_file))
    log(f'lobby: player {start.slot} of {start.clients}, {start.mode}, relay {start.relay_host}:{start.port}, '
        f'loads in {arm_at - int(time.time())} s')
    play = play_options(o, start)
    # its saves' sidecars name the game, and this PC's player in it (a joiner's Continue says it plays player 1)
    play.saved_game = {'name': str(flow.session_info.get('game_name') or ''), 'slot': int(start.slot)}
    flow.state.stick(save_notice=None)
    play.save_notice = lambda text: flow.state.stick(save_notice=text)   # an autosave the disk did not take: the chat says it
    # a desync seen by this client (its sync view's row) or by this PC's relay: the desync report at once
    play.client_hook = flow.client_line
    play.relay_hook = flow.relay_line
    flow.relay_control = None
    if relay is not None:   # this PC's relay (direct, LAN): it serves the others after the host's X4 closed, while they save
        play.host_left_s = session.HOST_LEFT_S
        flow.relay_control = run_dir / session.RELAY_CONTROL   # the host's kick reaches it there (nethost.kick)
    info = flow.session_info.get('rejoin')
    play.refused_ends = may_start_over(lobby_game, info)   # then a refused session ends at once, the relay is not told
    play.load_guard = load_guard(o, flow, lobby_game, arm_at, log)   # and an X4 that does not load starts again too
    watch = rejoin_watch(flow, start, relay, run_dir, log, info)
    if watch is not None:   # the restart after a desync (rejoin.py): it hears every line too
        play.client_hook = both(flow.client_line, watch.client_line)
        play.relay_hook = both(flow.relay_line, watch.relay_line)
        play.rejoin = watch
        watch.inplace = left > 0   # its words: X4 stays open (rejoin.inplace_words)
        flow.session_info['rejoin_watch'] = watch
        if getattr(o, 'server', None) is not None:   # x4ls server: its game kept over a crash, ended on request
            def room():
                door = flow.session_info.get('wait_room')
                return door.holder() if door is not None else None
            o.server.began(watch, info, run_dir, start.snapshot, lobby_game.log_path, lobby_game.proc.pid, room=room)
    if isinstance(info, dict):   # who is in this session as it ends, for the round after a Resync
        play.client_hook = both(play.client_hook, nothere.Count(info, start.clients, away).client_line)
    if relay is not None and isinstance(info, dict) and callable(info.get('ask_server')):   # nobody heard: whose line is it?
        play.relay_hook = both(play.relay_hook, ownline.Watch(info['ask_server'], flow.relay_control, log).relay_line)
    play.client_hook = both(play.client_hook, progress.client_line)   # the load's passes, the first steps (progress.py)
    play.client_hook = both(play.client_hook, awakened.client_line)
    play.relay_hook = both(play.relay_hook, progress.relay_line)
    if again:
        play.client_hook = both(play.client_hook, second_used(profile.profile_dir(lobby_game.profile_id) / ARM_AGAIN_FILE, log))
    if not getattr(start, 'late', False):   # every player's load, shown to every player (loadview: until the first steps)
        loadview.begin(start.slot, start.clients, arm_at)
        play.client_hook = both(play.client_hook, loadview.client_line)
        play.relay_hook = both(play.relay_hook, loadview.relay_line)
    if getattr(o, 'rejoin', None) and callable(getattr(flow, 'arm_resync_hold', None)):   # its first steps watched
        flow.arm_resync_hold(int(start.slot) == 1, rejoin.ROUNDS[0], flow.session_info.get('tick'),
                             alone=resynchold.nobody_else(start))
    elif callable(getattr(flow, 'arm_resync_hold', None)):
        flow.resync_hold = None   # a new game, not a resync's: no watch
    if getattr(o, 'rejoin', None):   # this round restarted the game; in sync is said once its first steps ran equal
        news = rejoin.TEXT['started_again']
        dlss = lost_device_news(lobby_game)   # a kept X4's lost graphics device: said once (hand_over)
        flow.state.stick(resync={'phase': 'back', 'text': rejoin.TEXT['started_again'], 'running': False,
                                 'news': f'{news} {dlss}' if dlss else news})
    # busy is not gone: while this PC's X4 lives its launcher says so to the relay (session.Alive), which then waits for a
    # long step (a cold disk after the load, a save) instead of dropping this player after 15 s
    play.alive_to = (start.relay_host, start.port, start.token, {o.lane: start.slot})
    # whose line carries little up gets no sector that nobody is near: measured while X4 loads, told by the game's script. Not the
    # host's, wherever the relay runs (a game over the lobby server has it there)
    linetest.begins(play, flow.state.stick, relay is not None or start.slot == (getattr(start, 'host_slot', 1) or 1),
                    late=bool(getattr(start, 'late', False)))
    kept = {} if log_from is None else {'log_from': {o.lane: log_from}}
    try:
        result = session.monitor_play(play, run_dir, relay, [(o.lane, lobby_game.profile_id, lobby_game.proc)], log, **kept)
    finally:
        loadview.end()
    if watch is not None and getattr(watch, 'server', None) is not None:
        result = watch.server.over(result)
    result.update(slot=start.slot, relay=f'{start.relay_host}:{start.port}', mode=start.mode,
                  log_start=log_start(lobby_game) if log_from is None else log_from)   # this round's rows (hand_over)
    out_of_the_room(flow, result, info)
    if watch is not None and getattr(watch, 'server', None) is not None:
        watch.server.room_closed(info)
    note_next_round(result, info)
    return result


def out_of_the_room(flow, result, info):
    """The session is over: its waiting room closes (nethost.HostJob.in_session opened it). After a Resync the friends who are ready
    there go into the next round, and that round continues the room, which has the join code."""
    door, told = flow.session_info.pop('wait_room', None), result.get('rejoin')   # letin.Door
    friends = door.close() if door is not None else []
    if door is not None and isinstance(info, dict) and door.holder():
        info['code_holder'] = door.holder()
    if door is not None and isinstance(info, dict):
        info['let_in'] = door.history(friends)   # the next round's room does not reload without end (letin.Door)
    if isinstance(told, dict) and isinstance(info, dict) and info.get('role') == 'host':
        friends = [*rejoin.played_since(told, info, friends), *friends]
    if friends and isinstance(told, dict):
        told.update(friends=friends, never=list(getattr(door, 'never', ())))


def written(result):
    """The session's result for its summary.json, which goes into reports: of the waiting room's friends their places alone."""
    told = result.get('rejoin')
    if isinstance(told, dict) and told.get('friends'):
        result = dict(result, rejoin=dict(told, friends=[one.get('slot') for one in told['friends']]))
    if isinstance(result.get('rejoin_info'), dict):   # nor what they brought (nethost.brought_of) and their names' keys
        result = dict(result, rejoin_info={k: v for k, v in result['rejoin_info'].items() if k not in ('brought', 'let_in', 'back')})
    return json.dumps(result, indent=2, default=str) + '\n'


def note_next_round(result, info):
    """What the round after a resync needs of this one (run), and how many there were."""
    if isinstance(result.get('rejoin'), dict) and isinstance(info, dict):
        result['rejoin_info'] = {k: v for k, v in info.items() if not callable(v)}
    result['restarts'] = rejoin.ROUNDS[0]


def inplace_prepare(lobby_game, start, again, log):
    """Before a session's config is written: this X4's sessions counted, a kept X4's load second for its next DLL copy
    (x4lan-arm-again.txt: the copy waits for it, not for the config's), the copies made. Returns the continued games this
    X4 can still take in place after this one (0: none, or in place off on this PC)."""
    lobby_game.played = int(getattr(lobby_game, 'played', 0) or 0) + 1
    lobby_game.again = False
    try:
        if again:   # only a kept X4's profile is written (to_start_menu cleared both files there)
            folder = profile.profile_dir(lobby_game.profile_id)
            (folder / MENU_NOW_FILE).unlink(missing_ok=True)
            at = int(netplay.local_arm(start) or time.time() + 20)   # by this PC's clock (armclock)
            part = folder / (ARM_AGAIN_FILE + '.part')
            part.write_text(f'{at} {AGAIN_FAR}\n', encoding='ascii')
            if os.environ.get(loadguard.TEST_HOLD_ENV) == '1':   # a test only: this X4 never hears its second
                log('load guard: test: the load second is kept from X4')
            else:
                part.replace(folder / ARM_AGAIN_FILE)
            log(f'resync in place: X4 pid {lobby_game.proc.pid} plays its session {lobby_game.played} with gate DLL copy '
                f'{lobby_game.played}, loading at {time.strftime("%H:%M:%S", time.localtime(at))}')
    except OSError as error:
        log(f'resync in place: the load files could not be written: {error}')
    if not inplace_on():
        return 0
    try:
        ok = make_copies(lobby_game.target, log, played=lobby_game.played)
    except OSError as error:
        log(f'resync in place: the gate DLL copies could not be made: {error}')
        ok = False
    return max(0, INPLACE_COPIES + 1 - lobby_game.played) if ok else 0


def start_resync_pre_upload(o, flow, lobby_game, result, log):
    """resync_pre_upload, which only saves time: whatever fails in it, the resync goes on without it (24 Dec: an error here
    ended the host's launcher in the middle of a resync, and nobody could join the continued game)."""
    try:
        return resync_pre_upload(o, flow, lobby_game, result, log)
    except Exception as error:   # noqa: BLE001 - never blocks hand_over
        log(f'resync: the upload ahead could not start ({type(error).__name__}: {error}): the resync goes on without it')
        return None


def resync_pre_upload(o, flow, lobby_game, result, log):
    """After a host resync ends (and flow.end_session has already ended the old game and parked netkeep),
    overlap continued-session packaging, create_game, and master upload with X4's return to the start menu (or
    X4 restart). Returns the running PreUpload or None when not applicable."""
    from . import milestone, nethost, savedgames
    if not isinstance(result, dict) or not isinstance(result.get('rejoin'), dict):
        return None
    if result['rejoin'].get('role') != 'host':
        return None
    if not (isinstance(getattr(o, 'master_url', None), str) and o.master_url):
        return None
    config = getattr(flow, 'config', None)
    if config is None or not nethost.pre_upload_on(config):
        return None
    kit = getattr(config, 'kit', None)
    if kit is None or getattr(kit, 'gate_dll', None) is None:
        return None
    info = result.get('rejoin_info')
    if rejoin.server_opens(info):   # x4ls server: the upload ahead knows no open places of players who were in
        return None
    next_text = rejoin.next_round(result, info)
    if not next_text:
        return None
    req = netplay.parse_request(next_text)
    if req is None or req.kind != 'CONTINUE':
        return None
    saved = None
    save_path = result['rejoin'].get('save')
    if save_path and Path(save_path).is_file():
        saved = savedgames.entry(milestone.sidecar_of(save_path))
    if saved is None and callable(getattr(flow, 'saved_game', None)):
        saved = flow.saved_game(req.save)
    if not isinstance(saved, dict) or not saved.get('save') or not Path(saved['save']).is_file():
        return None
    if not callable(getattr(flow, 'master', None)):
        return None
    backend = getattr(flow, 'backend', None)
    work_dir = backend.work_folder() if callable(getattr(backend, 'work_folder', None)) else Path(lobby_game.run_dir) / 'netplay'
    chat_name = flow.chat_name() if callable(getattr(flow, 'chat_name', None)) else ''
    runs_folder = flow.saved_games_folder() if callable(getattr(flow, 'saved_games_folder', None)) else None
    save_reports = flow.save_reports_on() if callable(getattr(flow, 'save_reports_on', None)) else True
    watch = (getattr(flow, 'session_info', None) or {}).get('rejoin_watch')
    settle = getattr(getattr(watch, 'tell', None), 'settle', None)
    next_rejoin = rejoin.next_info(result, dict(info), log)
    return nethost.start_pre_upload(
        config=config,
        net=getattr(flow, 'net', None),
        master_fn=flow.master,
        saved=saved,
        request=req,
        rejoin_info=next_rejoin,
        work_dir=work_dir,
        chat_name=chat_name,
        runs_folder=runs_folder,
        install=getattr(lobby_game, 'install', None),
        save_reports=save_reports,
        settle=settle,
        log=log,
    )


def hand_over(o, flow, lobby_game, result, log):
    """A round that ended for a resync/restart (result['rejoin']) OR "Back to the Multiplayer page" (result['to_page']
    with --player-closes): this X4 stays open at its start menu and is handed over via HANDED[0] (module text,
    INPLACE_SWITCH). True when it waits at its start menu with the page; False when it closes as before (said on the
    page and in the log: never a silent restart)."""
    is_rejoin = False
    is_to_page = False
    try:
        if not isinstance(result, dict):
            return False
        is_rejoin = isinstance(result.get('rejoin'), dict) and bool(rejoin.next_round(result, result.get('rejoin_info')))
        is_to_page = not is_rejoin and bool(getattr(o, 'player_closes', False)) and bool(result.get('to_page'))
        if not is_rejoin and not is_to_page:
            return False
        if not inplace_on():   # X4MP_INPLACE=0: the restart of 0.26.5.1, with its own words (no 'this time')
            return False
        # NVIDIA Streamline loaded is no reason to restart (plain resyncs stay in place, live 13 Dec P3). Nor is a lost
        # graphics device that X4 rebuilt with Streamline active (the Watch saw the SLHelper row; forced rebuilds survived
        # in place, F2), unless X4MP_LOST_DEVICE_RESTART=1: the player is told once that DLSS stays off (lost_device_seen).
        why = None
        if is_rejoin and result['rejoin'].get('streamline'):
            if lost_device_restart_on():
                why = 'X4 rebuilt its graphics device with NVIDIA Streamline active'
            else:
                lost_device_seen(lobby_game, log)
        after_menu = free_after_menu_on()
        pid = getattr(getattr(lobby_game, 'proc', None), 'pid', None)
        held = netkit.process_memory(pid) if is_rejoin else None   # X4 with the ended round's world still in it
        if why is None and lobby_game.target is not None:
            try:   # lazily provision / self-heal next gate DLL copies before preflight refusal
                make_copies(lobby_game.target, log, played=int(getattr(lobby_game, 'played', 0) or 0))
            except OSError:
                pass
        if why is None:
            why = inplace_refusal(lobby_game, free=not after_menu)
        # A host's Watch can finish on timeouts alone. Only the ended page reads MENU_NOW_FILE.
        # monitor_play has collected the save and drained this round's log. A reused X4 may
        # have old SESSION_ENDED lines. A joiner may still be between RESYNC_END_SEEN and
        # SESSION_ENDED when its Watch ends, so give it the usual time to reach the menu.
        # The host's own SESSION_ENDED row can come after its Watch ended (live 13 Dec, norestart-14: the relay's end
        # at 06:36:01, the row written seconds later, after the save hold): wait for it in this round's rows first.
        if why is None and is_rejoin and result['rejoin'].get('role') == 'host' and result.get('session_ended') == {}:
            if not host_end_seen(lobby_game, result.get('log_start', log_start(lobby_game)), log):
                why = 'X4 did not confirm the end of the saved session'
        if why is None:
            menu_t0 = time.monotonic()
            why = to_start_menu(o, lobby_game, log, since=result.get('log_start'), to_page=is_to_page)
            if why is None and is_rejoin:
                perflog.record('resync', 'reload_or_restart_ms', (time.monotonic() - menu_t0) * 1000.0, inplace=True)
        if why is None and is_rejoin:
            rejoin.resync_step(log, 'start_menu')
        if why is None and after_menu:
            # Not before a resync: its load needs those pages at once. Pushed out (0.28.6.7 to 0.29.2) they counted as free
            # RAM, so the check could not say no, and a PC short of memory read them back from its page file in the load.
            trim = getattr(lobby_game, 'trim', None) if is_to_page else None
            if callable(trim):
                try:
                    trim()
                except Exception:   # noqa: BLE001 - best-effort working-set trim before RAM check
                    pass
            why = free_refusal_at_menu(log, pid=pid, held=held)
        if why is None:
            if is_to_page:
                lobby_game.no_game()
            HANDED[0] = lobby_game
            return True
    except Exception as error:   # noqa: BLE001 - every failure falls back to the restart of before
        why = f'{type(error).__name__}: {error}'
    if is_to_page:
        log(f'{netkit.RESTART_MARK}: back to the Multiplayer page in place not possible this time ({why}): '
            'X4 closes and starts again on the page')
        return False
    log(f'{netkit.RESTART_MARK}: resync in place not possible this time ({why}): X4 closes and comes back by itself')
    rejoin.resync_step(log, 'x4_restart')
    try:
        text = (f'{MEMORY_RESTART_TEXT} It comes back by itself with the continued game.' if memory_refusal(why) else
                f'X4 closes this time and comes back by itself with the continued game ({why}).')
        flow.state.stick(resync={'phase': 'restarting', 'text': text[:netplay.LINE_MAX_CHARS], 'running': True,
                                 'news': text[:netplay.LINE_MAX_CHARS]})
        if lobby_game.target is not None:
            lobby.write_atomic(lobby_game.target / 'lobby' / 'state.lua', flow.state.text())
            time.sleep(3)   # the page and the chat read it before X4 closes
    except Exception as error:   # noqa: BLE001 - the words are never worth more than the restart
        log(f'resync in place: the page was not told: {type(error).__name__}: {error}')
    return False


def lost_device_seen(lobby_game, log):
    """A lost graphics device with Streamline in this X4, its resync in place: said in the log now, and once in the game
    (the next round's resync news, lost_device_news), the first time only for this X4."""
    if getattr(lobby_game, 'lost_device', None) is None:
        lobby_game.lost_device = 'seen'
        log(f'resync in place: X4 rebuilt its graphics device with NVIDIA Streamline active; {LOST_DEVICE_TEXT}')


def lost_device_news(lobby_game):
    """The in-game words for a kept X4's seen lost device, once: LOST_DEVICE_TEXT the first time, '' after."""
    if getattr(lobby_game, 'lost_device', None) != 'seen':
        return ''
    lobby_game.lost_device = 'told'
    return LOST_DEVICE_TEXT


def host_end_seen(lobby_game, start, log, wait_s=None, poll_s=0.5):
    """True when the host's X4 wrote this round's SESSION_ENDED row (after byte `start` of its log), or is already
    at its start menu (MP_MENU_AT_START), within wait_s while it runs. The Watch ends at the relay's end; X4 writes
    SESSION_ENDED when its gate stops, which can be seconds later, whereas pressing RESTART from the start menu logs
    MP_MENU_AT_START instead of a fresh SESSION_ENDED."""
    wait_s = HOST_END_WAIT_S if wait_s is None else wait_s
    end = time.time() + wait_s
    scan = LogScan(lobby_game.log_path, (SESSION_ENDED_ROW, MENU_AT_START_ROW), start)   # single pass per turn
    while True:
        if scan.find() is not None:
            if scan.matched == MENU_AT_START_ROW:
                log('resync in place: X4 is already at its start menu (no SESSION_ENDED wait needed)')
            else:
                log('resync in place: X4 confirmed the end of the saved session (its row came after the round ended)')
            return True
        if lobby_game.proc.poll() is not None or time.time() > end:
            return False
        time.sleep(poll_s)


def free_after_menu_on(environ=None):
    """X4MP_INPLACE_FREE_AFTER_MENU (on unless '0'): the free-memory check of a resync in place is made once X4 is at its
    start menu, its game unloaded, not while it still holds the ended game (the owner's game g9, 18 Dec: a 16 GB host
    with under 3 GB free before the leave restarted X4: 102 s; its in-place joiner was at its menu in 11 s)."""
    return (os.environ if environ is None else environ).get(FREE_AFTER_MENU_SWITCH, '1') != '0'


def inplace_load_bytes(held, now):
    """What a load in place takes from the start menu on, INPLACE_STAYS_GIB included: this X4's private bytes with the
    round that ended (held) less those it has now; both as netkit.process_memory gives them. An X4 that stood at its menu
    already when it was asked says nothing in `held`: then the most it ever had. None: not known."""
    if not held or not now or held.get('private') is None or now.get('private') is None:
        return None
    gib = 1 << 30
    world = held['private'] - now['private']
    if world < gib:
        world = max(world, (held.get('peak') or 0) - now['private'])
    return world + INPLACE_STAYS_GIB * gib if world > 0 else None


def free_refusal_at_menu(log, wait_s=None, poll_s=0.5, clock=time.monotonic, sleep=time.sleep, pid=None, held=None):
    """At X4's start menu: None once this PC has the memory a load in place needs (inplace_free_refusal: free RAM and
    Windows' commit left, plus inplace_memory_refusal(pid) when pid is given, polled up to wait_s while Windows takes
    back the unloaded game's pages; the row says both figures), else that refusal, which names the figure that is
    short. Unknown: None. held: this X4's memory with the ended round (netkit.process_memory), for inplace_load_bytes."""
    wait_s = FREE_AT_MENU_WAIT_S if wait_s is None else wait_s
    end = clock() + wait_s
    while True:
        free, left = inplace_memory_figures()
        load = inplace_load_bytes(held, netkit.process_memory(pid)) if held and pid is not None else None
        why = inplace_free_refusal(free, left, load)
        if why is None and pid is not None:
            why = inplace_memory_refusal(pid)
        if why is None:
            if free is not None:
                gib = 1 << 30
                log(f'resync in place: {free / gib:.1f} GB of memory free at the start menu'
                    + (f', {left / gib:.1f} GB of commit left' if left is not None else '')
                    + (f'; the load takes about {load / gib:.1f} GB' if load is not None else ''))
            return None
        if clock() >= end:
            return why
        sleep(poll_s)


def inplace_memory_figures():
    """(free physical memory, Windows' commit left) in bytes now, each None when unknown; TEST_FREE_ENV (a test): its
    free GB and, when it names it, its commit left."""
    pretend, left = netkit.test_free_gib(), netkit.test_free_gib(commit=True)
    if pretend is not None:
        return int(pretend * (1 << 30)), None if left is None else int(left * (1 << 30))
    return netkit.available_memory(), (netkit.memory_status() or {}).get('commit_available')


def inplace_free_refusal(free, left, load=None):
    """Why this PC's memory is short for a load in place now, or None: free RAM below INPLACE_FREE_GIB, or Windows'
    commit left below what the load itself may promise (INPLACE_GROWTH_GIB + INPLACE_COMMIT_SPARE_GIB, the safety net's
    own figure; not netkit.BESIDE_COMMIT_GIB, the margin of a second capture X4: a host round of 19 Dec restarted its
    X4 on 'less than 3 GB of memory free' with 15 GB of RAM free and a 2 GB page file). load: what this load takes
    (inplace_load_bytes): the commit must hold it with INPLACE_COMMIT_SPARE_GIB, where that is more than its figure above.
    Without commit X4 dies in the load. Short of free RAM it is only slow: Windows pushes out first what earlier rounds left
    in X4 and nobody touches again, and that is all a new X4 would give back; so there the figure stays. The refusal names
    the short figure and says the other. Unknown figures: not short."""
    gib = 1 << 30
    need = max((INPLACE_GROWTH_GIB + INPLACE_COMMIT_SPARE_GIB) * gib,
               0 if load is None else load + INPLACE_COMMIT_SPARE_GIB * gib)

    def other(text, value):
        return '' if value is None else f' ({value / gib:.1f} GB {text})'
    if free is not None and free < INPLACE_FREE_GIB * gib:
        return (f'memory: {free / gib:.1f} GB of RAM free, a load in place needs {INPLACE_FREE_GIB} GB'
                + other('of commit left', left))
    if left is not None and left < need:
        return (f'memory: {left / gib:.1f} GB of commit left, a load in place needs {need / gib:.1f} GB'
                + other('of RAM free', free))
    return None


def inplace_refusal(lobby_game, free=True):
    """Why this X4 cannot take the next round in place, or None. free=False: without the memory checks (both
    inplace_free_refusal and inplace_memory_refusal are deferred to free_refusal_at_menu once X4 has unloaded the
    ended game to its start menu)."""
    if not inplace_on():
        return f'{INPLACE_SWITCH}=0'
    if not lobby_game.open() or lobby_game.target is None:
        return 'X4 is not running'
    if getattr(lobby_game, 'ids_spent', False):
        return IDS_SPENT
    played = int(getattr(lobby_game, 'played', 0) or 0)
    left = INPLACE_COPIES + 1 - played
    if left < 1:
        return f'all {INPLACE_COPIES} gate DLL copies of this X4 are used: a new X4 has {INPLACE_COPIES} again'
    native = Path(lobby_game.target) / 'native'
    next_copy = max(2, played + 1)
    if not (native / copy_name(next_copy)).is_file():
        return 'the gate DLL copies are missing'
    if not free:
        return None
    why = inplace_free_refusal(*inplace_memory_figures())
    if why is not None:
        return why
    return inplace_memory_refusal(getattr(getattr(lobby_game, 'proc', None), 'pid', None))


def zero_restart_status(lobby_game=None, environ=None):
    """Structured diagnostic summary of zero-restart hosting & resync readiness for a lobby X4."""
    env = os.environ if environ is None else environ
    played = int(getattr(lobby_game, 'played', 0) or 0) if lobby_game is not None else 0
    copies_left = max(0, INPLACE_COPIES + 1 - played) if lobby_game is not None else INPLACE_COPIES
    refusal = inplace_refusal(lobby_game, free=False) if lobby_game is not None else None
    return {
        'zero_restart_umbrella': zero_restart_on(env),
        'inplace_resync': inplace_on(env),
        'same_x4_capture': same_x4_on(env),
        'same_x4_keep': same_x4_keep(env),
        'inplace_join': again_join_on(env),
        'played_sessions': played,
        'copies_left': copies_left,
        'ids_spent': bool(getattr(lobby_game, 'ids_spent', False)) if lobby_game is not None else False,
        'foreign_universe': bool(getattr(lobby_game, 'foreign', False)) if lobby_game is not None else False,
        'refusal': refusal,
    }


def inplace_memory_refusal(pid, status=None, x4=None):
    """Why the next load in place would likely not fit in this PC's memory, or None: Windows' commit left (RAM + page
    file not yet promised) below INPLACE_GROWTH_GIB + INPLACE_COMMIT_SPARE_GIB, or this X4's private bytes plus
    INPLACE_GROWTH_GIB above INPLACE_RAM_SHARE of the RAM. status / x4: tests' stand-ins for netkit.memory_status() and
    netkit.process_memory(pid). Unknown figures (off Windows, X4 not readable): None (the load is tried as before)."""
    status = netkit.memory_status() if status is None else status
    x4 = netkit.process_memory(pid) if x4 is None else x4
    gib = 1 << 30
    if status:
        need = (INPLACE_GROWTH_GIB + INPLACE_COMMIT_SPARE_GIB) * gib
        if status.get('commit_available') is not None and status['commit_available'] < need:
            return (f'memory: {status["commit_available"] / gib:.1f} GB of commit left, a load in place needs '
                    f'{need / gib:.1f} GB')
        if x4 and x4.get('private') is not None and status.get('total'):
            after = x4['private'] + INPLACE_GROWTH_GIB * gib
            if after > INPLACE_RAM_SHARE * status['total']:
                return (f'memory: X4 holds {x4["private"] / gib:.1f} GB, {after / gib:.1f} GB after another load in place '
                        f'(this PC has {status["total"] / gib:.1f} GB of RAM)')
    return None


def memory_refusal(why):
    """True for a refusal for want of memory (the page says MEMORY_RESTART_TEXT)."""
    return isinstance(why, str) and (why.startswith('memory: ') or why.endswith('GB of memory free'))


def page_again(path, start):
    """The byte offset after the page's own row, once an interface of the ended round at X4's start menu loaded itself
    again for the menu word (PAGE_RELOAD_ROW, PAGE_READY_ROW after `start`), or None."""
    asked = log_find(path, PAGE_RELOAD_ROW, start)
    return None if asked is None else log_find(path, PAGE_READY_ROW, asked)


def to_start_menu(o, lobby_game, log, wait_s=None, poll_s=0.5, since=None, to_page=False):
    """The page's config back, the menu word to the probe: X4 leaves the ended game for its start menu (Exit to main
    menu); one already there (MP_MENU_AT_START after `since`, or not known) loads its interface again with the page's
    config. None when the page's start menu is there, else why not. to_page: returning to the idle Multiplayer page
    rather than an automatic resync."""
    wait_s = INPLACE_MENU_WAIT_S if wait_s is None else wait_s
    folder = profile.profile_dir(lobby_game.profile_id)
    path = lobby_game.log_path
    menu_state = TO_PAGE_STATE if to_page else joinwords.of(INPLACE_PAGE_STATE)
    with lobby_game.lock:
        start = log_size(path)
        already_at_start = (since is not None and log_find(path, MENU_AT_START_ROW, since) is not None)
        # the page at the start menu: never the ended round's state (its 'session' phase would make the page run the
        # session's files with the page's config: refused, and not tried again in that UI state); the next round's
        # pump writes the new one
        lobby.write_atomic(lobby_game.target / 'lobby' / 'state.lua', menu_state)
        lobby.write_atomic(lobby_game.target / 'ui' / 'config.lua',
                           lobby.lobby_config(lobby_game.files, o.show, False, netplay=True, single=lobby_game.single()))
        (folder / ARM_AGAIN_FILE).unlink(missing_ok=True)
        part = folder / (MENU_NOW_FILE + '.part')
        part.write_text(f'{int(time.time())} {AGAIN_FAR}\n', encoding='ascii')
        part.replace(folder / MENU_NOW_FILE)
    log(f'{"lobby" if to_page else "resync in place"}: X4 pid {lobby_game.proc.pid} '
        + ("is already at its start menu, in the ended game's interface: it loads the page's there and stays open"
           if already_at_start else 'leaves the game for its start menu and stays open'))
    began = time.time()
    end = began + wait_s
    told = checked = 0
    try:
        while True:
            menu = page_again(path, start)
            if menu is None and not already_at_start:
                menu = log_find(path, 'Entering startmenu', start)
            if menu is not None:
                break
            if lobby_game.proc.poll() is not None:
                return 'X4 exited on its way to the start menu'
            now = time.time()
            if now > end:
                stuck_evidence(path, lobby_game.proc.pid, log)
                return f'X4 was not at its start menu after {wait_s} s'
            if already_at_start and now - began >= INPLACE_PAGE_AGAIN_S:
                return "its start menu still holds the ended game's settings"
            if not already_at_start and now - began >= checked + INPLACE_STUCK_EVERY_S:
                checked = now - began
                why = leave_stuck(path, start, now - began)
                if why:
                    log(f'resync in place: {why}')
                    stuck_evidence(path, lobby_game.proc.pid, log)
                    return why
            if now - began >= told + INPLACE_PAGE_EVERY_S:   # the page's line: what happens, how long it took so far
                told = now - began
                lobby.write_atomic(lobby_game.target / 'lobby' / 'state.lua', leaving_state(told, to_page=to_page))
            time.sleep(poll_s)
    finally:
        (folder / MENU_NOW_FILE).unlink(missing_ok=True)
    if told:
        lobby.write_atomic(lobby_game.target / 'lobby' / 'state.lua', menu_state)   # the start menu's page as before
    lobby_game.again = True
    lobby_game.log_from = (lobby_game.generation, start)
    lobby_game.requests_from = (lobby_game.generation, menu)   # the ended game's LEAVE is before it (request_start)
    log(f'{"lobby" if to_page else "resync in place"}: X4 pid {lobby_game.proc.pid} is at its start menu'
        + (': back on the Multiplayer page' if to_page else ': the next round takes the continued game in place'))
    return None


def leaving_text(seconds, to_page=False):
    """The page's words while X4 leaves the ended game for its start menu (plain words for the player)."""
    if to_page:
        return (f'Returning to the Multiplayer page ({int(seconds)} s so far): this X4 stays open. Nothing to press.')
    return joinwords.of(f'Resync: this X4 is leaving the game for its start menu ({int(seconds)} s so far). Then the continued '
                        'game loads in this X4, which stays open. Nothing to press.')


def leaving_state(seconds, to_page=False):
    """lobby/state.lua while X4 leaves: the start menu's phase (never the ended round's 'session') with the resync under
    way and its words, which the ended page shows and a second Resync press or /resync answers with."""
    text = leaving_text(seconds, to_page=to_page)
    if to_page:
        return lobby.state_text(time.time(), 'starting', [text])
    return lobby.state_text(time.time(), 'starting', [text], resync={'phase': 'leaving', 'text': text, 'running': True,
                                                                              **({'join': True} if joinwords.hot() else {})})


def leave_stuck(path, start, waited):
    """Why X4 will not reach its start menu by itself (waiting longer is of no use), or None. The probe's 'AGAIN menu_now'
    row (it left) is enough: the world's teardown can take seconds. Without it: a probe booted again after the menu word (a
    UI reload) whose ended page did not come back, or no row within INPLACE_MENU_ROW_S."""
    if log_find(path, MENU_NOW_ROW, start) is not None:
        return None
    boot = log_find(path, PROBE_BOOT_ROW, start)
    if boot is not None and waited >= INPLACE_RELOAD_GRACE_S and log_find(path, RESUMED_ROW, boot) is None:
        return 'X4 reloaded its interface after the game ended and lost its way to the start menu'
    if waited >= INPLACE_MENU_ROW_S:
        return f'X4 did not start leaving the game within {INPLACE_MENU_ROW_S} s'
    return None


def stuck_evidence(path, pid, log, take=None):
    """X4LS_HANG_STACKS (a test option; hangstacks.py): where every thread of X4 `pid` stands while it does not reach its
    start menu, into a file beside its log `path`, before it is closed. Read-only for X4; evidence not taken is a line,
    never the Resync's end."""
    if not hangstacks.option():
        return
    out = Path(path).with_name(f'hang-stacks-menu-{int(time.time())}.txt')
    try:
        (take or hangstacks.take)(pid, out=str(out), note='on its way to the start menu')
        log(f'resync in place: the stacks of its threads in {out.name}')
    except Exception as error:   # noqa: BLE001 - see above
        log(f'resync in place: the stacks of its threads were not taken ({error})')


def both(first, second):
    """A line hook that hands each line to two (the second never stops the first)."""
    def hook(*args):
        try:
            first(*args)
        finally:
            second(*args)
    return hook


def second_used(path, log):
    """A line hook: once the continued game plays (its first step row after the save's second pass), the file with its load
    second goes away. X4 back in its start menu by its own exit has the ended round's interface: it took that second for a
    new round's and loaded the ended game again (24 Dec, ssg2). The loaded game's interface needs no second (the probe's
    X4LAN_AGAIN_ARM_AT)."""
    seen = []

    def hook(_, line):
        if len(seen) == 2:
            return
        if not seen:
            if progress.LOAD_SECOND.search(line):
                seen.append('loaded')
            return
        found = loadview.GATE_TICK.search(line) if 'tick=' in line else None
        if found and int(found.group(1)) >= 1:
            seen.append('plays')
            try:
                path.unlink(missing_ok=True)
            except OSError as error:
                log(f'resync in place: the used load second stays in its file: {error}')
    return hook


def control_teller(control, log):
    """The restart's word for this PC's relay: one 'resync W' line in its control file (read once a second)."""
    def tell(word):
        with open(control, 'a', encoding='ascii') as f:
            print(f'resync {word}', file=f)
        log(f"rejoin: told this PC's relay '{word[:1]}'")
        return True
    return tell


def control_slot_teller(control, log):
    """The join resync's word for one slot (rejoin.Watch.tell_slot): one 'resync-slot K W' line in this PC's relay's
    control file: slot K alone leaves the session and rejoins its slot (fastsync-2)."""
    def tell(slot, word):
        with open(control, 'a', encoding='ascii') as f:
            print(f'resync-slot {int(slot)} {word}', file=f)
        log(f"rejoin: told this PC's relay: slot {int(slot)} leaves and rejoins (join resync)")
        return True
    return tell


def also_tell(first, second, log):
    """The restart's word to this PC's relay (first: its answer is the restart's) and to the master (second: the game's
    code kept for the continued game; a master that does not take it changes nothing here).

    resync-net (18 Dec, netplay.resync_net, on by default): the master's copy goes on its own thread, the words in their
    order (each waits for the one before), so the restart does not wait for the master: in the players' g9 resync each
    word held the save 10-11 s under a full uplink. The continued game asks for the code a minute later at the earliest."""
    from . import netplay
    chain = [None]   # the thread of the word before

    def send(word, before):
        if before is not None:
            before.join()
        began = time.monotonic()
        try:
            second(word)
            how = 'sent'
        except Exception as error:   # noqa: BLE001 - the master's copy of the word is never worth the restart
            log(f'rejoin: the master was not told {word[:1]}: {type(error).__name__}: {error}')
            how = 'failed'
        if netplay.resync_net():
            log(f"resync net: master word '{word[:1]}' {int(round((time.monotonic() - began) * 1000))} ms {how} "
                '(beside the restart)')

    def tell(word):
        told = first(word)
        if netplay.resync_net():
            worker = threading.Thread(target=send, args=(word, chain[0]), name='rejoin-master-word', daemon=True)
            chain[0] = worker
            worker.start()
        else:
            send(word, None)
        return told

    def settle(timeout=None):
        """Waits for the master's copies sent so far (tests; a launcher never needs to)."""
        if chain[0] is not None:
            chain[0].join(timeout)
    tell.settle = settle
    return tell


def continued_look(flow, info):
    """rejoin.Watch's look(): whether the server names another game under this game's code. None without a code."""
    code, old = info.get('code'), str(info.get('game_id') or '')
    if info.get('role') != 'join' or not code or not old:
        return None

    def look():
        master = flow.master()[0]
        if master is None:
            return False
        errors = netplay.master_error_types(flow.net)
        try:
            found = master.code(code)
        except errors as error:   # no game has the code now
            return getattr(error, 'status', 0) == 404 and host_continues(flow, master, info, errors)
        # (the running game's waiting room stands under its code too: it is no continued game)
        return isinstance(found, dict) and str(found.get('game_id') or '') not in ('', old) and not waitroom.is_room(found)
    return look


HOST_ASK_S = 4   # the host's lobby is asked for this long, in the look's own thread


def host_continues(flow, master, info, errors):
    """No game has the old code. A server that was started again gives the continued game a new one, and a player who fell out
    before has only the old: the host of a game over its own line is asked at its lobby's address. The question takes no place
    there (netlan.GameHost.load_query): the running old game answers it, the continued game's lobby refuses it and names its
    code, a lobby of an ended game says it is over. The server then has to know that code as a game of the same name."""
    address, port, nat = str(info.get('address') or ''), int(info.get('tcp_port') or 0), flow.net.get('nat')
    if info.get('mode') != 'direct' or not address or not port or nat is None:
        return False
    try:
        sock = netlan.connect_first([(address, port)], HOST_ASK_S, lambda text: None)[0]
    except OSError:
        return False
    try:
        answer = netlan.ask(sock, {'loads': str(info.get('game_id') or ''), 'slot': int(info.get('slot') or 0)}, HOST_ASK_S)[1]
    except OSError:
        return False
    finally:
        sock.close()
    if not isinstance(answer, dict) or answer.get('ok') or answer.get('over'):
        return False
    new = nat.normalize_code(str(answer.get('code') or ''))
    if not new or new == nat.normalize_code(str(info.get('code') or '')):
        return False
    try:
        found = master.code(new)
    except errors:
        return False
    return (isinstance(found, dict) and str(found.get('game_id') or '') not in ('', str(info.get('game_id') or ''))
            and netplay.clean_name(str(found.get('name') or '')) == str(info.get('game_name') or ''))


def rejoin_watch(flow, start, relay, run_dir, log, info):
    """The session's restart after a desync (rejoin.Watch): this PC hosts (its slot is the host's) or joins. The host
    tells its own relay through the control file (direct, LAN), the master's relay through the master (info's tell, when
    that master can); None without the job's info (a drop-in join, a test's session)."""
    if not isinstance(info, dict):
        return None
    role = 'host' if start.slot == (getattr(start, 'host_slot', 1) or 1) else 'join'
    tell = info.get('tell')
    if role == 'host' and relay is not None and not info.get('off'):
        tell = control_teller(run_dir / session.RELAY_CONTROL, log)
        if callable(info.get('master_tell')):   # a master game in direct mode: the master keeps the game's code too
            tell = also_tell(tell, info['master_tell'], log)
    def show(value):
        flow.state.stick(resync=value)
        progress.rejoin(role, value, info)   # the progress window: the restart's steps on this PC
    def share(state):   # the newest save a /restart would take, and a restart under way: the page and the chat read it
        flow.state.stick(restart=state)
    # the save this game was continued from: a /restart takes it while the run has no save of its own
    origin = rejoin.origin_entry(getattr(start, 'snapshot', None), log) if role == 'host' else None
    # Hot-join resync (rejoin.JOIN_SWITCH / HOTJOIN_RESYNC_ENV): any non-host rejoin/open slot on this PC's relay
    # OR on the master's relay (via info['tell_slot']) can be dropped alone and hot-joined back in place!
    join_slots, tell_slot = (), None
    if role == 'host' and not info.get('off') and info.get('join_ok', True) is not False:
        host_slot = getattr(start, 'host_slot', 1) or 1
        rejoin_set = set(recipe_rejoin(getattr(start, 'overlay', None))) if getattr(start, 'overlay', None) else set()
        open_set = {int(k) for k in (getattr(start, 'open_slots', ()) or info.get('open') or ()) if str(k).isdigit()}
        join_slots = tuple(sorted(k for k in (rejoin_set | open_set) if k != host_slot))
        if join_slots and not joinchoice.quick_resync(info):   # (no place of such a game should be open: nethost.in_this_way)
            log(f'rejoin: place(s) {", ".join(map(str, join_slots))} could be joined while the game runs: not used, a Resync is everybody\'s')
            join_slots = ()
        if join_slots:
            if relay is not None:
                tell_slot = control_slot_teller(run_dir / session.RELAY_CONTROL, log)
            elif callable(info.get('tell_slot')):
                tell_slot = info['tell_slot']
    return rejoin.Watch(role, run_dir, start.arm_at, log, tell=tell, where=info.get('where'),
                        census_stride=session.overlay_census_stride(getattr(start, 'overlay', None), getattr(start, 'clients', 2)),
                        show=show, own_relay=relay is not None, off=info.get('off'), share=share, origin=origin,
                        echo=role == 'host' and bool(info.get('echo')),
                        # (a hosted continue's folder does not tell a restart's from a saved game's: the job does)
                        origin_walk=role == 'host' and (bool(info.get('again')) or rejoin.by_restart(getattr(start, 'snapshot', None))),
                        on_saved=getattr(getattr(flow, 'backend', None), 'prepare_ahead', None) if role == 'host' else None,
                        join_slots=join_slots, tell_slot=tell_slot, player_names=info.get('names'),
                        away=info.get('away') or (), look=continued_look(flow, info) if role == 'join' else None,
                        by_itself=rejoin.by_itself_on())


class InPlaceJoin:
    """session.join_running's view of this lane's X4 (late_join): it plays a drop-in slot without a restart."""

    def __init__(self, lobby_game, flow):
        self.game = lobby_game
        self.flow = flow
        lobby_game.split_sides = sides_line(flow)   # for take_join's config
        self.view = lobby_game.view
        self.profile_id = lobby_game.profile_id
        self.proc = lobby_game.proc
        self.lane = lobby_game.lane
        # a kept X4 (hand_over): its log holds the last session's rows, its end for the resync too; the join's monitor
        # reads from here on (J5 14 Dec: it took the old 'session ended (resync)' row for the drop-in's end at once)
        self.log_from = log_size(lobby_game.log_path) if getattr(lobby_game, 'again', False) else None

    def take(self, overlay, slot, port, token, clients, relay_host, seed, window=None, adaptive=False, snapshot=None):
        return self.game.take_join(overlay, slot, port, token, clients, relay_host, seed, window=window,
                                   adaptive=adaptive, snapshot=snapshot)

    def started(self):   # the page runs the session's config and files (the probe waits in the start menu)
        self.flow.session_running(run_dir=None, tick=lambda: 0)


def others_running(lobby_game):
    """Another X4 on this PC than this lane's (another player's second window)."""
    own = lobby_game.proc.pid if lobby_game.proc is not None else None
    return any(pid != own for pid, _client in session.other_clients())


def late_join(o, flow, lobby_game, start, log):
    """A drop-in slot: hotjoin.hot_join plays it in the running game, with the overlay this PC built from the host's
    recipe. The join files come from the relay's file service (the master's relay keeps them for the joiner); X4 starts
    early, while the session saves. This lane's X4, when it runs with a session of the release (the page in the
    multiplayer profile), plays the slot itself, no restart (InPlaceJoin, session.join_running); else it closes and the
    hot join starts its own X4 (view hj<slot>) in this lane's profile: the player's window, size and settings."""
    from . import hotjoin, joinfiles
    if getattr(lobby_game, 'again', False) and lobby_game.open() and not again_join_on():
        # a kept X4 (hand_over): no drop-in join in it unless AGAIN_JOIN_SWITCH=1 (the join resync's player, sync-4)
        log('lobby: the drop-in join is not played by the X4 kept from the last round: it closes and starts again')
        lobby_game.hold()
    again = bool(getattr(lobby_game, 'again', False))
    running = InPlaceJoin(lobby_game, flow) if lobby_game.open() else None
    if running is None:
        lobby_game.hold()
    elif again:
        # a kept X4 (X4MP_INPLACE_JOIN): its next gate DLL copy, as a continued round's (J3 13 Dec: the drop-in ran in
        # the last session's copy, whose steps were issued: the probe's 'join pctl refused'); armed now, the join's
        # load comes with its save
        lobby_game.join_again = True
        lobby_game.inplace_left = inplace_prepare(lobby_game, SimpleNamespace(arm_at=int(time.time())), True, log)
    log(f'lobby: player {start.slot} of {start.clients} joins the running game at the relay {start.relay_host}:{start.port}')
    # The host's Resync ends the game for this player as for any other, and the host waits for them in the continued one
    # (25 Dec: without this they stood on the ended page). `over`: a game that ends while X4 still loads it is known
    # from the server at once, not from X4 minutes later.
    info = flow.session_info.get('rejoin')
    watch = rejoin_watch(flow, start, None, lobby_game.run_dir, log, info)
    if watch is not None:
        watch.gone, watch.late = getattr(start, 'over', None), True
        flow.session_info['rejoin_watch'] = watch

    def options(in_place):
        same_pc = others_running(lobby_game) if in_place else session.x4_running()   # another player's X4 on this PC
        files_port = int(getattr(start, 'files_port', 0) or 0)   # a host's own relay: its join files from its lobby port
        return hotjoin.HotJoinOptions(relay=f'{start.relay_host}:{start.port}', token=start.token, slot=start.slot,
                                      start=getattr(start, 'join_start', '') or None,
                                      fresh=bool(getattr(start, 'join_fresh', False)), over=getattr(start, 'over', None),
                                      adaptive=bool(getattr(start, 'adaptive', False)), window=start.window,
                                      files=f'{start.relay_host}:{files_port}' if files_port else None,
                                      overlay=Path(start.overlay).resolve(), offer_wait=LATE_OFFER_WAIT_S, width=o.width,
                                      height=o.height, game=o.game, lanes=o.lanes, runs=o.runs,
                                      state=session.ROOT / '.local/x4ls-join' if same_pc else o.state,
                                      steam_fix=o.steam_fix, timeout=o.timeout, close_when_over=o.close_when_over,
                                      player_closes=getattr(o, 'player_closes', False),
                                      same_pc=same_pc, running=running if in_place else None,
                                      client_hook=both(flow.client_line, watch.client_line) if watch else flow.client_line,
                                      rejoin=watch, own_settings=lobby.own_settings(o),
                                      profile_id=lobby_game.profile_id,   # its settings' profile, not slot k's
                                      config_extra=inplace_lines(0) + sides_line(flow))   # the in-place switches, as the host's session
    try:
        if running is not None:
            try:
                result = hotjoin.hot_join(options(True), log)
            except session.NotInPlace as error:   # nothing was asked or changed: an X4 of the hot join's own
                log(f'lobby: the drop-in join is not played by this X4 ({error})')
                running = None
                lobby_game.hold()
        if running is None:
            flow.session_running(run_dir=None, tick=lambda: 0)
            result = hotjoin.hot_join(options(False), log)
    except (SystemExit, joinfiles.FetchError) as error:   # the join's own refusals carry the reason as text
        log(f'lobby: the drop-in join failed: {error}')
        # error: the progress window says why (progress.Feed.end); without it the window closed with X4, without a word
        result = {'outcome': 'failed', 'ended': f'the drop-in join failed: {error}', 'error': True}
        if watch is not None and callable(start.over) and start.over():
            # the host's Resync, before this PC had its files: the next round waits for the game they continue, as every
            # player's does (netjoin.look_up), and says so
            follow = {'rejoin': watch.result()}
            if rejoin.next_round(follow, info):
                log('lobby: the game ended while this PC was joining it: it waits for the one its host continues')
                result = {'outcome': 'failed', 'ended': result['ended'], **follow}
    if not isinstance(result, dict):
        result = {'outcome': 'failed', 'ended': str(result)}
    result.update(slot=start.slot, relay=f'{start.relay_host}:{start.port}', mode=start.mode, late=True)
    note_next_round(result, info)
    return result


def relay_tick(status_file):
    try:
        return int(json.loads(Path(status_file).read_text(encoding='utf-8')).get('tick') or 0)
    except (OSError, ValueError, TypeError):
        return 0


def finish(o, lobby_game, run_dir, state_file, result, log, keep=False):
    """X4 closed, its log kept, its view and staged save removed, the lane free again. keep: this X4 stays open for the
    next round (hand_over): its log copied so far, nothing closed or removed."""
    copy_log = o.server.parts.copy_log if getattr(o, 'server', None) else shutil.copy2
    if keep:
        try:
            out = run_dir / f'client{o.lane}'
            out.mkdir(parents=True, exist_ok=True)
            copy_log(lobby_game.log_path, out / 'engine-output.log')
        except OSError as error:
            log(f'lobby: the log was not copied: {error}')
        if o.steam_fix and (o.state / 'steam-fix.json').exists():
            steam.restore(o.state / 'steam-fix.json')   # as at every round's end: the next round fixes it again
        result.update(overlay=str(lobby_game.form.overlay if lobby_game.form else ''), run_dir=str(run_dir), inplace=True)
        perf_rollup = perflog.summarize_report(run_dir, Path(o.runs).parent)
        if perf_rollup:
            result['perf'] = perf_rollup
        (run_dir / 'summary.json').write_text(written(result), encoding='utf-8')
        why_kept = 'the Multiplayer page' if result.get('to_page') and not result.get('rejoin') else 'the continued game'
        log(f"{result['outcome']}: {run_dir} (X4 pid {lobby_game.proc.pid} stays open for {why_kept})")
        return
    with lobby_game.lock:
        lobby_game.busy = True
        if getattr(lobby_game, 'own_game', False):
            loadguard.let_save_finish(profile.profile_dir(lobby_game.profile_id) / 'save', log)
        if lobby_game.proc is not None and lobby_game.proc.poll() is None:
            session.kill(lobby_game.proc.pid)
        time.sleep(2)
        progress.event('x4_closed')
        try:
            profile.collect(lobby_game.profile_id, lobby_game.log_name, run_dir / f'client{o.lane}', copy_log=copy_log)
            profile.unstage(lobby_game.profile_id)
        except (SystemExit, OSError) as error:
            log(f'lobby: the profile was not collected: {error}')
        if lobby_game.view.exists():
            gone = fardrive.gone(lobby_game.view)   # an external drive pulled out while X4 ran: the player hears it
            if gone:
                log(f'lobby: {gone}')
                result.update(ended=gone, error=True)
            game.remove_view_unless_held(lobby_game.view, log)
        from . import hotjoin   # a drop-in game's join saves (about 200 MB each) are the master's now
        try:
            hotjoin.remove_join_files({o.lane: profile.profile_dir(lobby_game.profile_id) / 'save'})
        except (SystemExit, OSError):
            pass
    state_file.unlink(missing_ok=True)
    if o.steam_fix and (o.state / 'steam-fix.json').exists():
        steam.restore(o.state / 'steam-fix.json')
    result.update(overlay=str(lobby_game.form.overlay if lobby_game.form else ''), run_dir=str(run_dir))
    perf_rollup = perflog.summarize_report(run_dir, Path(o.runs).parent)
    if perf_rollup:
        result['perf'] = perf_rollup
    (run_dir / 'summary.json').write_text(written(result), encoding='utf-8')
    log(f"{result['outcome']}: {run_dir}")
