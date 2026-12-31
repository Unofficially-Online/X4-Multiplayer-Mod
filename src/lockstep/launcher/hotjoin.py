"""Hot join for people: a player joins a running x4ls play session (reports/LOCKSTEP-HOTJOIN-20261101.txt, the J1/W1 tests'
flow without the test harness).

Host, x4ls play --open K (an overlay built with tools/build_play_overlay.py --open K): slot K starts absent; the relay runs
--join --absent K --join-savers <the host's own present slots>, and a join file service (joinfiles.py) listens on the relay's
port number over TCP. HostJoins reads the relay's log: on a join's SAVED notice it finds the saver's j<T>.x4join and
j<T>.xml.gz in that client's profile (save/mpjoin), checks the package against the hash the saver announced and the save
against the hash the package names, and offers both.

Joiner, x4ls join --relay HOST:PORT --token T --slot K --overlay <a copy of the host's overlay> (no --arm-at): NGJOIN to the
relay (resent as a poll) until the state is saved, then both files from the host's file service, verified; the joiner's
overlay is the host's recipe (play-recipe.json) rebuilt with the join save and the package (build_play_overlay.py
--join-package, checked as native_gate_join_overlays.py checks a joiner's), and X4 starts on this PC with the join save as
its snapshot: it loads at once (no arm time), the relay replays the session's rows from T to it and hands slot K over at H.

Early start (the default for a session with a session.json and one candidate slot; HotJoinOptions.early): the joiner's X4
starts BEFORE the session is asked to save. Its overlay is built from the recipe with stand-ins (build_play_overlay.py
--join-early), X4 boots to its start menu (about 30 s) and the probe waits there (JOIN_EARLY_WAIT); only then the relay
is asked, so the session plays on while X4 boots and the joiner's gap behind the session (what it has to replay, or what
everyone waits for at the handover) is the download and the load alone (fjm1, 23 Nov: 1,568 ticks, 55 s after the
save, against 2,304 and 81 s in the old order). ask_first asks as X4 starts instead: the joiner is in about 10 s
sooner, but its boot then overlaps the save and the fetch only partly, so the gap and everyone's handover stop are a
few seconds longer (fje5: 1,722 ticks, 60 s). A wait in the start menu is harmless: the joins that parted in these tests
did so by their join tick T in any order (fjx3/fjx5: the same ShipMedium at T=6147 with and without a menu wait or a
worker build; reports/LOCKSTEP-FAST-JOIN-20261123.txt), and fjm1 waited 24 s and stayed equal. The files are checked against the overlay as
--join-package checks them (check_joiner), the save goes into the profile's snapshot slot, the package to the extension's
native folder, and the ready file (native/join-ready.lua) names both SHA-256 for the probe (EarlyJoin).
"""
from dataclasses import dataclass
import contextlib
import io
import json
import os
from pathlib import Path
import re
import secrets
import socket
import subprocess
import sys
import threading
import time

_ORIG_SUBPROCESS_RUN = subprocess.run

from . import game, hostswitches, joinfiles, perflog, profile

ROOT = Path(__file__).resolve().parents[3]
DEV = ROOT / 'tools/dev'
SAVED = re.compile(r'NATIVE_GATE JOIN slot=(\d+) saved slot=(\d+) tick=(\d+) bytes=(\d+) package=([0-9a-f]{64}) '
                   r'portable=([0-9a-f]{32})')
JOIN_NOTICE = re.compile(r'NATIVE_GATE JOIN slot=\d+ ')
# The relay's choice among the savers (native_gate_join.JoinCoordinator.saver_record): the package the joiner is told of in
# NGJOINSTATE. Every present slot saves at T and each writes a SAVED row of its own package (the bytes differ by saver: the
# packages agree in their client-independent content only), so a SAVED row is not the join's package; this row is.
READY_ROW = re.compile(r'NATIVE_GATE JOIN slot=(\d+) ready saver=(\d+) package=([0-9a-f]{64})')
STATES = ('requested', 'queued', 'saved', 'catching_up', 'handover', 'joined', 'failed')


class ReadyJoins:
    """Follows the relay's join rows and names a join once the relay chose its package: line() returns (slot, saver, tick,
    package sha) at the 'ready' row, else None. The tick comes from that saver's SAVED row of the same package (it always
    comes first: the relay writes the ready row right after the last SAVED one it waited for).

    v0.26.5 (10 Dec, live, the master's relay with two present players): the master took every SAVED row as the join's
    package and kept the last one, the slower saver's (slot 2's); the host's upload of slot 1's package was refused
    (bad_sha256), slot 2's launcher was asked instead and its package served, and the joiner, told slot 1's package by the
    relay, refused it (FetchError). The relay's file savers all save; only its ready row names the joiner's package."""
    def __init__(self):
        self.saved = {}   # (slot, saver) -> (tick, package sha) of the latest SAVED row

    def line(self, line):
        saved = SAVED.match(line)
        if saved:
            self.saved[(int(saved.group(1)), int(saved.group(2)))] = (int(saved.group(3)), saved.group(5))
            return None
        ready = READY_ROW.match(line)
        if not ready:
            return None
        slot, saver, sha = int(ready.group(1)), int(ready.group(2)), ready.group(3)
        tick, saved_sha = self.saved.get((slot, saver), (None, None))
        if saved_sha != sha:
            return None   # no SAVED row of this package (a relay log read from its middle): nothing to ask for
        return slot, saver, tick, sha


def cancel(host, port, token, slot, nonce, sock=None, copies=3):
    """Tell the relay this joiner gave up on its join (NGJOINCANCEL; the files could not be fetched or were refused, the
    overlay could not be built): the relay fails the join at once (joiner_lost:cancelled) and its ABORT, which every
    session client applies at the same tick, ends the join's holds there (the ID recycling rounds: lockstep_runtime_ids.h
    rrc_join_close; the traffic quiet window). Without it the relay waits its joiner timeout (900 s) for a first report,
    and the rounds stay held until then or RRC_JOIN_HOLD steps after T (live 10 Dec: from step 7151 to 25,151). UDP, a
    few copies; a relay that does not know the message ignores it. Never raises."""
    join = join_tools()
    own = sock is None
    try:
        sock = sock or socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        for _ in range(copies):
            sock.sendto(join.message('NGJOINCANCEL', token, slot, nonce), (host, port))
    except OSError:
        pass
    finally:
        if own and sock is not None:
            sock.close()


def give_up(host, port, token, slot, state, state_file, log=print):
    """A joiner that cannot go on after the relay saved its join: cancel() it at the relay and mark its state.json so
    that the next try asks for a new join instead of resuming this failed one (previous_nonce)."""
    cancel(host, port, token, slot, state['nonce'])
    log(f"join: the join of nonce {state['nonce']} is cancelled at the relay (it ends the join's holds in the session)")
    try:
        Path(state_file).write_text(json.dumps({**state, 'cancelled': True}, indent=1) + '\n', encoding='utf-8')
    except OSError:
        pass


def recipe_tools():
    sys.path.insert(0, str(ROOT / 'tools'))
    import build_play_overlay
    return build_play_overlay


def join_tools():
    sys.path.insert(0, str(DEV))
    import native_gate_join
    return native_gate_join


# A people session's joiner is seldom faster than the session (on one PC it shares the CPU; hj2 trailed by its load time to
# the end): the relay hands over soon (20 s instead of 300 s of catch-up) and may pause everyone up to 180 s (instead of 60)
# while the joiner closes the gap, rather than refusing the join (pause_too_long). A host's own --join-* arguments win.
JOIN_TIMING = (('--join-catchup-limit', '20'), ('--join-max-pause', '180'))


LOAD_DROP_MS = 240000   # a rejoin slot whose X4 never reaches tick 0 (as native_gate_adaptive.LOAD_DROP_S)


def join_early_stop(environ=None):
    """The early stop of a play session's join (relay_join_args): on unless X4LS_JOIN_EARLY_STOP is 0 / off / false."""
    value = (os.environ if environ is None else environ).get('X4LS_JOIN_EARLY_STOP', '').strip().lower()
    return value not in ('0', 'off', 'false', 'no')


def relay_join_args(open_slots, savers, given=(), observe=False, rejoin=(), gone=()):
    """The relay arguments of a session with hot-joinable slots. observe (x4ls play: the session's desyncs are logged, not
    fatal): a joiner whose digest differs during its catch-up is handed over all the same, the mismatches counted and logged
    (relay --join-observe; hj8..hj13, 8-9 Nov: the joiner equal for 1 to 9 ticks, then one step apart). rejoin (a slot is a
    slot, hotjoin-1): slots played from the start that are dropped when gone and joined again; gone: the ones nobody
    plays at the start (dropped from tick 0); a rejoin slot that never loads is dropped after LOAD_DROP_MS.
    The early stop (rejoin-6, 14 Dec; X4LS_JOIN_EARLY_STOP, default on): a play session no longer adds --join-observe on
    its own. A join whose catch-up was already apart from T+1 ran for thousands of steps to a hand-over that was lost
    from the start, and the split showed only after it; now the relay ends that join at the joiner's first differing
    report, every client shows one notice (the host's Resync brings the player in), and the session plays on.
    X4LS_JOIN_EARLY_STOP=0 restores the counted catch-up; a rig asks for --join-observe itself (given)."""
    args = ['--join', '--absent', ','.join(map(str, open_slots)), '--join-savers', ','.join(map(str, savers))]
    if rejoin:
        args += ['--rejoin', ','.join(map(str, rejoin)), '--load-drop-ms', str(LOAD_DROP_MS)]
        if gone:
            args += ['--gone-at-start', ','.join(map(str, gone))]
    for key, value in JOIN_TIMING:
        if key not in given:
            args += [key, value]
    if observe and not join_early_stop() and '--join-observe' not in given:
        args.append('--join-observe')
    return args


class HostJoins:
    """The host's side: offer each join's files once the relay announced them (see the module text)."""
    def __init__(self, service, save_dirs, log=print, wait_s=60):
        self.service, self.save_dirs, self.log, self.wait_s = service, dict(save_dirs), log, wait_s
        self.offered, self.failed, self.threads = {}, {}, []
        self.ready = ReadyJoins()
        self._req_at = {}   # slot -> monotonic timestamp of requested/queued

    def line(self, line):
        if not JOIN_NOTICE.match(line):
            return
        self.log(f'relay: {line}')
        m_req = re.match(r'NATIVE_GATE JOIN slot=(\d+) (requested|queued)\b', line)
        if m_req:
            self._req_at.setdefault(int(m_req.group(1)), time.monotonic())
        m_saved = SAVED.match(line)
        if m_saved:
            slot_s, bytes_s = int(m_saved.group(1)), int(m_saved.group(4))
            req_t0 = self._req_at.pop(slot_s, None)
            save_ms = (time.monotonic() - req_t0) * 1000.0 if req_t0 is not None else 0.0
            perflog.record('save', 'hotjoin_save', save_ms, bytes=bytes_s, slot=slot_s)
        chosen = self.ready.line(line)   # the relay's ready row: every saver's SAVED row is not the joiner's package
        if not chosen:
            return
        slot, saver, tick, package_sha = chosen
        thread = threading.Thread(target=self.offer, args=(slot, saver, tick, package_sha), daemon=True)
        self.threads.append(thread)
        thread.start()

    def offer(self, slot, saver, tick, package_sha):
        folder = self.save_dirs.get(saver)
        key = (slot, tick, saver)
        if folder is None:
            self.failed[key] = 'saver_not_local'
            self.service.refuse_join(tick, 'saver_not_local')
            self.log(f'join slot {slot}: saver {saver} does not play on this PC; its files cannot be served from here')
            return
        package, save = Path(folder) / 'mpjoin' / f'j{tick}.x4join', Path(folder) / 'mpjoin' / f'j{tick}.xml.gz'
        wait_t0 = time.monotonic()
        deadline = wait_t0 + self.wait_s
        while not (package.is_file() and save.is_file()) and time.monotonic() < deadline:
            time.sleep(0.5)
        perflog.record('hotjoin', 'hotjoin_saver_wait', (time.monotonic() - wait_t0) * 1000.0,
                       slot=slot, ok=bool(package.is_file() and save.is_file()))
        join = join_tools()
        try:
            loaded = join.read_package(package.read_bytes())
            if loaded['sha'] != package_sha:
                raise ValueError(f'the package is {loaded["sha"][:16]}.., the saver announced {package_sha[:16]}..')
            # The compressed package first (joinfiles.py: a joiner that sees it takes it; one that sees the raw package
            # alone takes that), then the raw one and the save.
            started = time.monotonic()
            try:
                raw_bytes = package.stat().st_size
                packed = joinfiles.gzip_file(package, package.with_name(package.name + '.gz'))
                gz_bytes = packed.stat().st_size
                self.service.offer(packed.name, packed)
                perflog.record('hotjoin', 'hotjoin_compress', (time.monotonic() - started) * 1000.0,
                               raw_bytes=raw_bytes, gz_bytes=gz_bytes, slot=slot)
                self.log(f'join slot {slot}: package packed to {gz_bytes >> 20} MB in {time.monotonic() - started:.1f} s')
            except OSError as error:
                self.log(f'join slot {slot}: the package is served unpacked ({error})')
            self.service.offer(package.name, package, package_sha)
            size, _ = self.service.offer(save.name, save, loaded['header']['save_sha'])
        except Exception as error:   # noqa: BLE001 - whatever is wrong with them, the joiner waits for them and is told
            self.failed[key] = str(error)
            self.service.refuse_join(tick, joinfiles.refusal_word(error))
            self.log(f'join slot {slot}: the saver\'s files are not served, the joiner is told ({error})'
                     + (f': {error.detail}' if getattr(error, 'detail', '') else ''))
            return
        self.offered[key] = (package, save)
        self.log(f'join slot {slot}: serving j{tick} from saver {saver} ({(package.stat().st_size + size) >> 20} MB) '
                 f'on TCP port {self.service.port}')


def remove_join_files(save_dirs):
    """The join saves and packages a session left in its clients' disposable profiles (hundreds of MB each)."""
    for folder in save_dirs.values():
        join_folder = Path(folder) / 'mpjoin'
        if game.is_link_or_reparse(join_folder):   # never delete through a link into another folder
            continue
        for path in join_folder.glob('j*.*'):
            if joinfiles.NAME.fullmatch(path.name) and not game.is_link_or_reparse(path):
                path.unlink(missing_ok=True)


# ---- the joiner ----
def joinable_slots(recipe):
    """The slots of a play overlay a player may join while the session runs: its open (drop-in) slots and its rejoin slots
    (a join game: a slot is a slot; the relay hands a rejoin slot out only when nobody plays it), sorted."""
    return sorted({*(recipe.get('open') or ()), *(recipe.get('rejoin') or ())})


def open_starts(recipe):
    """The open slots of a play overlay and the start each one plays: [(slot, gamestart, sector or None, own)], in slot
    order. A session made by x4ls new-session names a start per slot (--start K=GAMESTART: that start's hull at its place,
    its kit); a slot without one, and every slot of an overlay without a session, starts with the session itself (own False)."""
    session = recipe.get('session') or {}
    slots = session.get('slots') or {}
    rows = []
    for k in joinable_slots(recipe):
        own = slots.get(str(k))
        rows.append((k, own['gamestart'], own.get('sector'), True) if own else
                    (k, session.get('base_start') or 'the session start', session.get('player_sector'), False))
    return rows


def starts_text(recipe):
    """What x4ls join --starts prints."""
    rows = open_starts(recipe)
    if not rows:
        return 'this overlay has no open slots (tools/build_play_overlay.py --open, x4ls new-session --open)'
    return '\n'.join(f"slot {k}: {start}" + (f' in {sector}' if sector else '') + ('' if own else ' (with the host)')
                     for k, start, sector, own in rows)


def slots_for_start(recipe, start):
    """The open slots that play `start` (x4ls join --start), in slot order; SystemExit naming the choices when none does."""
    rows = open_starts(recipe)
    found = [k for k, name, _, _ in rows if name == start]
    if not found:
        raise SystemExit(f'no open slot of this session plays {start}; its open slots:\n{starts_text(recipe)}')
    return found


@dataclass
class HotJoinOptions:
    """x4ls join without --arm-at: join slot `slot` of a running session (x4ls play --open) at `relay`."""
    relay: str          # HOST:PORT of the session's relay; its join file service listens on the same port number (TCP)
    token: str
    slot: int | None    # None: the first free open slot that plays `start`
    overlay: Path       # a copy of the host's play overlay (its play-recipe.json and gate DLL)
    wait: int = 600     # seconds for the session to save the join (it saves at its next join tick)
    nonce: str | None = None   # resume a join asked for before (default: the last one of this slot and relay, if recorded)
    start: str | None = None   # x4ls join --start: the gamestart the joiner chose (slot None: found by it)
    offer_wait: int | None = None   # seconds to wait for the join files to be offered (default joinfiles.OFFER_WAIT_S;
                                    # a server gets them from the saver's PC first: x4ls join --server-file)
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
    player_closes: bool = False   # with close_when_over: an ended session's X4 closes by its player's choice (JoinOptions)
    same_pc: bool = False  # test: the host runs on this PC too (session.JoinOptions.same_pc)
    display: int | None = None   # the joiner's window: as session.JoinOptions
    own_settings: object = None  # the joiner's X4 takes the player's own settings (session.JoinOptions.own_settings)
    profile_id: int | None = None   # the joiner's launcher profile (session.JoinOptions.profile_id; None: slot's)
    config_extra: str = ''       # more lines of the joiner's config (a lobby game's in-place switches: session.JoinOptions)
    focus: bool = True
    never_focus: bool = False
    tile_skip: int = 0
    early: bool = True     # start X4 before the save when the recipe allows it (see the module text); False: the old order
    menu_wait: int = 300   # an early joiner: seconds for its X4 to reach the start menu
    ask_first: bool = False   # an early joiner asks for the save as X4 starts (the joiner is in sooner, the others wait a
                              # few seconds longer at the handover); default: once X4 waits in its start menu
    fetch_delay: float = 0.0  # DIAGNOSTIC: seconds added after the download (a slow link: the early joiner's restart)
    window: int | None = None  # the game's measured fixed window (its host's join line, the master's start); None: the overlay's
    adaptive: bool = False    # protocol 5 adaptive window (session.adaptive_tail); auto-adopted from session record when True
    running: object = None    # an X4 that already runs plays the slot (session.join_running; netlobby.InPlaceJoin): an
                              # early join only, and session.NotInPlace before anything changed when it cannot take it
    client_hook: object = None   # every line of the joiner's X4 log (session.Options.client_hook: the desync report)
    rejoin: object = None        # the round after the host's Resync (session.Options.rejoin)
    files: str | None = None     # HOST:PORT of the join file service when it is not at the relay's port number (a LAN or
                                 # direct game's own relay: the host's TCP lobby, 11 Dec); None: the relay's HOST:PORT
    fresh: bool = False          # rejoiner opted to start fresh / pick a new start (Step 5)
    over: object = None          # says whether the game has ended at the master server (request); None: nobody knows


def files_address(o, host, port):
    """(host, port) of the join file service: o.files when given (a dotted IPv4 HOST:PORT), else the relay's."""
    from . import session
    if not o.files:
        return host, port
    fhost, _, fport = str(o.files).rpartition(':')
    if not session.IPV4.fullmatch(fhost) or not fport.isdigit() or not 0 < int(fport) < 65536:
        raise SystemExit('the join files\' address must be HOST:PORT with a dotted IPv4 host')
    return fhost, int(fport)


RELAY_QUIET_S = 10   # no answer of the relay for so long: is the game still there? (request, `over`)
BUSY_AGAIN_S = 2     # the relay takes no join now ('busy': another player joins, or the game has not begun): asked again so soon


def request(host, port, token, slot, wait_s=600, log=print, sock=None, interval=1.0, nonce=None, start=None, fresh=False,
            over=None):
    """NGJOIN until the relay answers saved (or failed): the state's fields as a dict. Raises SystemExit. nonce: resume the
    join this PC asked for earlier (the relay keeps one join per slot and answers another nonce busy); one that is over
    there (it failed, or its player was in and is out again) is not resumed: a new join is asked for, with a new save.
    'busy' (it takes no join now) is asked again with the same nonce: two asks may be on the way, and a join begun for one
    this PC no longer names would hold the relay for its joiner timeout. wait_s begins anew once it is free. Left without
    a saved join: the relay is told (cancel), which ends a queued one there.
    start / fresh: optional per-joiner gamestart pick and start-fresh flag (Step 5). over: says whether the game has ended at
    the master server; asked while the relay is silent, whose silence alone may be a bad line."""
    join = join_tools()
    if start and not re.fullmatch(r'[a-z0-9_]{1,64}', str(start)):
        raise SystemExit(f'--start: invalid gamestart id {start!r}')
    resumed, nonce = bool(nonce), nonce or secrets.token_hex(8)
    own = sock is None
    sock = sock or socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sock.settimeout(interval)
    seen, quiet, req_t0 = None, False, time.monotonic()
    deadline, heard = req_t0 + wait_s, req_t0
    msg_args = [slot, nonce]
    if start or fresh:
        msg_args += [str(start) if start else '-', '1' if fresh else '0']
    try:
        while time.monotonic() < deadline:
            if over is not None and time.monotonic() - heard > RELAY_QUIET_S and over():
                # 25 Dec: 'Join' into a game that was just ending waited here for ten minutes, and said nothing
                raise SystemExit('the game ended while this PC was joining it')
            if not quiet and seen is None and time.monotonic() - heard > RELAY_QUIET_S:   # a newer relay is silent where it said 'busy'
                quiet = True
                log(f'join: no word of the relay for {RELAY_QUIET_S} s (another player joins, the game has not begun, or it does not '
                    'hear this PC): asked again')
            sock.sendto(join.message('NGJOIN', token, *msg_args), (host, port))
            try:
                data, _ = sock.recvfrom(2048)
            except socket.timeout:
                continue
            except ConnectionResetError:   # Windows says at once that nobody listens there: not asked without a pause
                time.sleep(interval)
                continue
            ping = data.split(b'|')
            if ping[:4] == [b'NGPING', b'5', token.encode('ascii'), str(slot).encode()] and len(ping) == 5 and ping[4].isdigit():
                # the relay does not know the address this PC's packets come from: it asks whether this PC is there (relay Strangers)
                sock.sendto(b'|'.join([b'NGPONG', *ping[1:], b'0']), (host, port))
                continue
            f = join.parse(data, token, 'NGJOINSTATE', 8)
            if not f or f[0] != str(slot) or f[1] != nonce:
                continue
            heard = time.monotonic()
            state = {'slot': slot, 'nonce': nonce, 'state': f[2], 'tick': int(f[3]) if f[3].isdigit() else 0,
                     'saver': int(f[4]) if f[4].isdigit() else 0, 'bytes': int(f[5]) if f[5].isdigit() else 0,
                     'package_sha': f[6], 'detail': f[7]}
            if state['state'] == 'failed' and state['detail'] == 'busy':
                # 27 Dec, a game begun again after a crash: this PC was back before the host's X4 had loaded, and the join
                # was given up for good. Two players who come at once: the same for the second.
                if seen != 'busy':
                    log('join: the relay takes no join now (another player joins, or the game has not begun): asked again')
                seen = 'busy'
                time.sleep(min(BUSY_AGAIN_S, interval * BUSY_AGAIN_S))
                continue
            if quiet or seen == 'busy':   # free again: the whole wait for this join
                quiet, deadline = False, time.monotonic() + wait_s
            if resumed and state['state'] in ('failed', 'joined'):
                # 24 Dec: 'Join' once more after a late join that parted at its first step got that join's old refusal, for
                # 15 minutes (previous_nonce); after one that had worked it waited for 'saved' until wait_s was over
                log(f"join: that join is over ({state['state']} {state['detail']}): asking for a new one")
                resumed, nonce, seen = False, secrets.token_hex(8), None
                msg_args[1] = nonce
                continue
            if state['state'] != seen:
                seen = state['state']
                log(f"join: {seen}" + (f" (save tick {state['tick']})" if state['tick'] else '') +
                    (f" {state['detail']}" if state['detail'] not in ('-', '') else ''))
            if state['state'] == 'failed':
                perflog.record('hotjoin', 'hotjoin_request', (time.monotonic() - req_t0) * 1000.0,
                               slot=slot, ok=False)
                raise SystemExit(f"the relay refused the join: {state['detail']}")
            if state['state'] == 'saved':
                if not joinfiles.HEX64.fullmatch(state['package_sha']) or state['tick'] <= 0:
                    raise SystemExit(f'the relay announced no usable package: {state}')
                perflog.record('hotjoin', 'hotjoin_request', (time.monotonic() - req_t0) * 1000.0,
                               slot=slot, ok=True)
                return state
            if state['state'] not in STATES:
                raise SystemExit(f"unknown join state {state['state']!r}")
        raise SystemExit(f'no saved join after {wait_s} s (state {seen or "none: is the relay reachable, the token right?"})')
    except BaseException:
        if heard != req_t0 and seen != 'failed':   # nobody answered, or refused: nothing of this PC runs there
            cancel(host, port, token, slot, nonce, sock)
        raise
    finally:
        if own:
            sock.close()


def previous_nonce(runs, slot, relay, max_age_s=900):
    """The nonce of this PC's last join of slot at relay (its state.json), if it is younger than the relay's joiner timeout."""
    for path in sorted(Path(runs).glob(f'*-hotjoin{slot}/join/state.json'), reverse=True):
        try:
            data = json.loads(path.read_text(encoding='utf-8'))
        except (OSError, ValueError):
            continue
        if data.get('cancelled'):   # give_up: the relay failed that join; ask for a new one
            return None
        if data.get('relay') == relay and time.time() - path.stat().st_mtime < max_age_s and re.fullmatch(r'[0-9a-f]{16}', str(data.get('nonce'))):
            return data['nonce']
        return None
    return None


def fetch_files(host, port, token, slot, state, folder, log=print, offer_wait_s=None):
    """The join package and save of a saved join into folder, verified: (save, package, the package's save SHA-256)."""
    join = join_tools()
    tick, folder = state['tick'], Path(folder)
    shown = {}

    def progress(name, got, size):
        step = got * 10 // max(size, 1)
        if shown.get(name) != step:
            shown[name] = step
            log(f'download {name}: {got >> 20} of {size >> 20} MB')
    package = folder / f'j{tick}.x4join'
    more = {'offer_wait_s': offer_wait_s} if offer_wait_s else {}
    started = time.monotonic()
    how = joinfiles.fetch_package(host, port, token, slot, package.name, package, state['package_sha'], progress=progress, **more)
    log(f'download {package.name}: {"compressed copy" if how == "gz" else "raw"}, {time.monotonic() - started:.1f} s')
    try:
        loaded = join.read_package(package.read_bytes())
    except join.JoinError as error:
        raise SystemExit(f'the join package does not verify: {error}') from None
    if loaded['sha'] != state['package_sha'] or loaded['sections']['gate']['tick'] != tick:
        raise SystemExit('the join package is not the one the relay announced')
    save = folder / f'j{tick}.xml.gz'
    joinfiles.fetch(host, port, token, slot, save.name, save, expect_sha=loaded['header']['save_sha'], progress=progress, **more)
    total_bytes = (package.stat().st_size if package.is_file() else 0) + (save.stat().st_size if save.is_file() else 0)
    perflog.record('hotjoin', 'hotjoin_download', (time.monotonic() - started) * 1000.0,
                   bytes=total_bytes, compressed=(how == 'gz'), slot=slot)
    return save, package, loaded


def build_joiner_overlay(host_overlay, save, package, package_sha, out, log=print):
    """The joiner's overlay: the host overlay's recipe with the join save and package (build_play_overlay.py); package None:
    an early joiner's overlay (save is a stand-in file, see EarlyJoin)."""
    tools = recipe_tools()
    recipe = tools.read_recipe(host_overlay)
    if recipe is None or not joinable_slots(recipe):
        raise SystemExit(f'{host_overlay}: not a hot-joinable play overlay (build it with tools/build_play_overlay.py --open K '
                         'or --rejoin K)')
    host_overlay = Path(host_overlay).resolve()   # build_play_overlay.py runs from the checkout: a relative --overlay is the caller's
    save, out = Path(save).resolve(), Path(out).resolve()
    package = Path(package).resolve() if package is not None else None
    dll = Path(host_overlay) / 'native/x4lan_gate_64.dll'
    if tools.sha256(dll) != recipe['gate_dll_sha']:
        raise SystemExit(f'{dll}: not the gate the overlay was built with')
    session = None
    if recipe.get('session'):
        session = Path(out).parent / 'session.json'   # the session's per-player starts, as the host built them
        session.write_text(json.dumps(recipe['session'], indent=1, sort_keys=True) + '\n', encoding='utf-8')
    overlay_args = tools.joiner_command(recipe, save, dll, out, package, package_sha, session)
    log(f'joiner overlay: {out}')
    with perflog.span('join', 'overlay_prepare', early=(package is None)):
        if subprocess.run is _ORIG_SUBPROCESS_RUN:
            buf_out, buf_err = io.StringIO(), io.StringIO()
            code = 0
            old_cwd = os.getcwd()
            try:
                os.chdir(ROOT)
                with contextlib.redirect_stdout(buf_out), contextlib.redirect_stderr(buf_err):
                    rc = tools.main(overlay_args)
                    code = int(rc) if isinstance(rc, int) else 0
            except SystemExit as exc:
                if exc.code is None:
                    code = 0
                elif isinstance(exc.code, int):
                    code = exc.code
                else:
                    buf_err.write(str(exc.code) + '\n')
                    code = 1
            finally:
                os.chdir(old_cwd)
            stdout_text, stderr_text = buf_out.getvalue(), buf_err.getvalue()
        else:
            cmd = [sys.executable, str(ROOT / 'tools/build_play_overlay.py'), *overlay_args]
            result = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding='utf-8', errors='replace')
            code, stdout_text, stderr_text = result.returncode, result.stdout, result.stderr
    if code:
        sys.stdout.write(stdout_text[-3000:])
        sys.stderr.write(stderr_text[-3000:])
        raise SystemExit(f'the joiner overlay was refused ({code})')
    line = next((l for l in stdout_text.splitlines() if l.startswith('joiner: ')), '')
    if line:
        log(line)
    return Path(out), recipe


EARLY_STANDIN = b'x4ls early hot joiner: the join save is staged once X4 waits in its start menu\n'
READY = 'join-ready.lua'   # build_native_gate_overlay.py JOIN_READY
EARLY_WAIT = b'JOIN_EARLY_WAIT'


IDLE_PRIORITY, NORMAL_PRIORITY = 0x40, 0x20   # Windows priority classes


def set_priority(pid, priority):
    """An X4 waiting in its start menu draws the menu as fast as it can: on a PC that also runs the saver it took CPU from
    the save, which every client waits for (fje1, 23 Nov: 10.1 s). Windows only; False when it could not be set."""
    if sys.platform != 'win32':
        return False
    import ctypes
    kernel = ctypes.windll.kernel32
    handle = kernel.OpenProcess(0x0200, False, int(pid))   # PROCESS_SET_INFORMATION
    if not handle:
        return False
    try:
        return bool(kernel.SetPriorityClass(handle, priority))
    finally:
        kernel.CloseHandle(handle)


class EarlyJoin:
    """session.JoinOptions.early: once the joiner's X4 runs, wait for its probe in the start menu, then ask the relay for the
    join, fetch and check the files and stage them for the waiting probe. Raises SystemExit (session.join ends X4).
    log_name: the X4's log (x4ls-c<slot>.log; an X4 that ran before, netlobby's: x4ls-c<lane>.log)."""
    def __init__(self, o, slot, recipe, overlay, folder, log_name=None, log=print):
        self.o, self.slot, self.recipe, self.overlay, self.folder = o, slot, recipe, Path(overlay), Path(folder)
        self.log_name = log_name or f'x4ls-c{slot}.log'
        self.times = {}
        self.map_snapshot = None
        self.staged = None   # (native folder, save SHA, package SHA) once the files are there
        self.log = log

    def wait_menu(self, profile_id, proc):
        path = profile.profile_dir(profile_id) / self.log_name
        start, offset, tail = time.monotonic(), 0, b''
        while time.monotonic() - start < self.o.menu_wait:
            if proc.poll() is not None:
                raise SystemExit(f'X4 exited ({proc.returncode}) before it reached its start menu')
            try:
                with open(path, 'rb') as f:
                    f.seek(offset)
                    data = f.read()
            except FileNotFoundError:
                data = b''
            if data:
                offset += len(data)
                window = tail + data
                if EARLY_WAIT in window:
                    return time.monotonic() - start
                if b'native_gate_probe.lua' in window and b'NATIVE_GATE ERROR' in window:
                    raise SystemExit('the probe refused the early joiner overlay (see the client log)')
                tail = window[-64:]
            time.sleep(0.25)
        raise SystemExit(f'X4 did not reach its start menu within {self.o.menu_wait} s')

    def stage(self, view, profile_id, save, package, save_sha, package_sha):
        """The save into the profile's snapshot slot, the package where the overlay names it, then the ready file (each file
        complete before its name appears: the probe polls for the ready file every frame)."""
        import shutil
        profile.stage(profile_id, save, game=view)
        native = Path(view) / 'extensions' / 'x4_lan_lab' / 'native'
        part = native / 'join.x4join.part'
        shutil.copyfile(package, part)
        part.replace(native / 'join.x4join')
        self.write_ready(native, save_sha, package_sha)
        self.staged = native, save_sha, package_sha
        self.map_snapshot = save

    @staticmethod
    def write_ready(native, save_sha, package_sha, used=False):
        ready = native / (READY + '.part')
        ready.write_text(f"return {{save = '{save_sha}', package = '{package_sha}'{', used = true' if used else ''}}}\n", encoding='utf-8')
        ready.replace(native / READY)

    def forget(self, view):
        """Before X4 gets this join's config: the ready file of an earlier join of the same X4 goes. The probe would find it
        at once and load that join's save with this session's token."""
        try:
            (Path(view) / 'extensions' / 'x4_lan_lab' / 'native' / READY).unlink(missing_ok=True)
        except OSError as error:
            raise SystemExit(f"the last join's ready file could not be removed: {error}") from None

    def played(self, first=None):
        """The line hook of this X4's log (session.JoinOptions.client_hook; `first` hears every line too). Once the joined
        game plays (its first step row after the save's second pass) the ready file says it is used. X4 back in its start
        menu by its own exit has the left game's interface: it took the file for a new join and loaded that game again. The
        loaded game's own interface still needs the file, at every reload."""
        from . import loadview
        seen = []

        def hook(client, line):
            if first is not None:
                first(client, line)
            if len(seen) == 2 or self.staged is None:
                return
            if not seen:
                if loadview.LOAD_SECOND.search(line):
                    seen.append('loaded')
                return
            found = loadview.GATE_TICK.search(line) if 'tick=' in line else None
            if found and int(found.group(1)) >= 1:
                seen.append('plays')
                try:
                    self.write_ready(*self.staged, used=True)
                except OSError as error:
                    self.log(f'join: the ready file is not marked as used: {error}')
        return hook

    def __call__(self, view, profile_id, proc, log):
        o, slot = self.o, self.slot
        host, _, port = o.relay.rpartition(':')
        port = int(port)
        t0 = time.monotonic()
        watch = {}
        if o.ask_first:
            menu, idle = 0.0, False
            def watch_menu():   # when X4 reaches its start menu while the session saves and the files come (for the times)
                try:
                    self.wait_menu(profile_id, proc)
                    watch['at'] = time.monotonic()
                except SystemExit as error:
                    watch['error'] = str(error)
            threading.Thread(target=watch_menu, daemon=True).start()
            log('join: asking the session to save while X4 starts')
        else:
            menu = self.wait_menu(profile_id, proc)
            idle = set_priority(proc.pid, IDLE_PRIORITY)   # back to normal before the load (below)
            log(f'join: X4 waits in its start menu ({menu:.0f} s); asking the session to save')
        nonce = o.nonce or previous_nonce(o.runs, slot, o.relay)
        if nonce:
            log(f'join: resuming the join of nonce {nonce}')
        t1 = time.monotonic()
        req_kw = {'nonce': nonce, 'over': o.over}
        if o.start or o.fresh:
            req_kw.update(start=o.start, fresh=o.fresh)
        state = request(host, port, o.token, slot, o.wait, log, **req_kw)
        state['relay'] = o.relay
        state_file = self.folder / 'join/state.json'
        state_file.write_text(json.dumps(state, indent=1) + '\n', encoding='utf-8')
        t2 = time.monotonic()
        try:
            save, package, loaded = fetch_files(*files_address(o, host, port), o.token, slot, state, self.folder / 'join',
                                                log, o.offer_wait)
            if o.fetch_delay:
                log(f'join: DIAGNOSTIC fetch delay {o.fetch_delay:.0f} s')
                time.sleep(o.fetch_delay)
            t3 = time.monotonic()
            recipe_tools().check_joiner(self.overlay, package, state['package_sha'], save, self.recipe['players'],
                                        self.recipe['join_mode'])
            if idle:
                set_priority(proc.pid, NORMAL_PRIORITY)
            dwell = time.monotonic() - watch['at'] if 'at' in watch else 0.0
            if 'error' in watch:
                raise SystemExit(watch['error'])
            self.stage(view, profile_id, save, package, loaded['header']['save_sha'], state['package_sha'])
        except BaseException:   # the files, their check or the staging failed: X4 never loads this join
            give_up(host, port, o.token, slot, state, state_file, log)
            raise
        t4 = time.monotonic()
        self.times = {'menu_s': round(menu, 1), 'save_s': round(t2 - t1, 1), 'fetch_s': round(t3 - t2, 1),
                      'stage_s': round(t4 - t3, 1), 'before_load_s': round(t4 - t0, 1), 'menu_wait_s': round(dwell, 1),
                      'menu_at_s': round(watch['at'] - t0, 1) if 'at' in watch else None}
        log(f"join: T={state['tick']} saver={state['saver']} save {save.stat().st_size >> 20} MB, package "
            f"{package.stat().st_size >> 20} MB, verified and staged; X4 loads now "
            f"(asked {t2 - t1:.0f} s, fetched {t3 - t2:.0f} s, checked and staged {t4 - t3:.0f} s)")
        (self.folder / 'join/early.json').write_text(json.dumps(self.times, indent=1) + '\n', encoding='utf-8')


def early_join(o, slot, recipe, log=print):
    """hot_join's early start (the module text): the stand-in overlay, then session.join with EarlyJoin."""
    from . import session
    folder = o.runs / (time.strftime('%Y%m%d-%H%M%S') + f'-hotjoin{slot}')
    number = 1
    while folder.exists():   # a second try in the same second (an X4 that could not take the join in place)
        number += 1
        folder = o.runs / (time.strftime('%Y%m%d-%H%M%S') + f'-hotjoin{slot}-{number}')
    (folder / 'join').mkdir(parents=True)
    standin = folder / 'join/early-standin.bin'
    standin.write_bytes(EARLY_STANDIN)
    overlay, recipe = build_joiner_overlay(o.overlay, standin, None, None, folder / 'overlay', log)
    o.slot = slot
    running = o.running
    log_name = f'x4ls-c{running.lane}.log' if running is not None else None
    early = EarlyJoin(o, slot, recipe, overlay, folder, log_name, log)
    if running is not None:   # an X4 that joined before
        early.forget(running.view)
    return session.join(session.JoinOptions(relay=o.relay, token=o.token, slot=slot, clients=recipe['players'], arm_at=None,
                                            overlay=overlay, snapshot=None, seed=int(recipe['session']['seed']),
                                            early=early, running=running,
                                            width=o.width, height=o.height,
                                            game=o.game, lanes=o.lanes, runs=o.runs, state=o.state, startup=o.startup,
                                            steam_fix=o.steam_fix, timeout=o.timeout, close_when_over=o.close_when_over,
                                            player_closes=o.player_closes, tick_hz=None, run_dir=folder, same_pc=o.same_pc, display=o.display, focus=o.focus,
                                            never_focus=o.never_focus, tile_skip=o.tile_skip, adaptive=o.adaptive, window=o.window,
                                            client_hook=early.played(o.client_hook), rejoin=o.rejoin,
                                            own_settings=o.own_settings, profile_id=o.profile_id,
                                            config_extra=o.config_extra), log)


def session_window(host, port, token, slot, window, runs, log=print, adaptive=False):
    """The window this joiner runs: the host's measured one from its session record (joinfiles.SESSION_NAME) when
    --window is not given; a different --window is refused here, before X4 starts (the admission would refuse it as
    session_shape after the load: friendsaves, 5 Dec 2026). A host without the record (an older launcher): window as given."""
    import tempfile
    from . import joinfiles
    Path(runs).mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=runs) as folder:
        record = joinfiles.fetch_session(host, port, token, slot, folder)
    if record and record.get('adaptive') and window is None:
        log('join: the host runs protocol 5 adaptive window (its session record): this joiner takes it')
        return None
    host_window = record.get('window') if record else None
    if host_window is None or type(host_window) is not int:
        return window
    if window is None:
        log(f'join: the host runs a measured window of {host_window} (its session record): this joiner takes it')
        return host_window
    if window != host_window:
        raise SystemExit(f"--window {window} is not the host's window {host_window}: leave --window out (the joiner takes the "
                         "host's) or give the one the host's join line prints")
    return window


def session_adaptive(host, port, token, slot, runs):
    """True when the host's session record advertises protocol 5 adaptive window."""
    import tempfile
    from . import joinfiles
    Path(runs).mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=runs) as folder:
        record = joinfiles.fetch_session(host, port, token, slot, folder)
    return bool(record and record.get('adaptive'))


def session_switches(host, port, token, slot, runs, log=print):
    """This PC takes the host's simulation switches from its session record, before its X4 starts (hostswitches.take)."""
    import tempfile
    from . import joinfiles
    Path(runs).mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=runs) as folder:
        record = joinfiles.fetch_session(host, port, token, slot, folder)
    hostswitches.take((record or {}).get('switches'), log)


def hot_join(o, log=print):
    """x4ls join without --arm-at: request slot o.slot of the session at o.relay, fetch and verify its join files, build the
    joiner's overlay and play the slot on this PC (session.join with the join save as the snapshot and no arm time)."""
    from . import session
    host, _, port = o.relay.rpartition(':')
    if not session.IPV4.fullmatch(host) or not port.isdigit() or not 0 < int(port) < 65536:
        raise SystemExit('--relay must be HOST:PORT with a dotted IPv4 host')
    if not re.fullmatch(r'[0-9a-f]{32}', o.token):
        raise SystemExit('--token must be the 32 hex digits the host printed')
    recipe = recipe_tools().read_recipe(o.overlay)
    if recipe is None:
        raise SystemExit(f'{o.overlay}: not a play overlay with a recipe (tools/build_play_overlay.py)')
    if o.start and not re.fullmatch(r'[a-z0-9_]{1,64}', str(o.start)):
        raise SystemExit(f'--start: invalid gamestart id {o.start!r}')
    preassigned_start = False
    if o.slot is None:   # --start: prefer slots pre-assigned to that start, else any joinable open/rejoin slot!
        try:
            candidates = slots_for_start(recipe, o.start)
            preassigned_start = True
        except SystemExit:
            candidates = joinable_slots(recipe)
            if not candidates:
                raise
    elif o.slot not in joinable_slots(recipe):
        raise SystemExit(f'{o.overlay}: slot {o.slot} is not a joinable slot of this overlay (build_play_overlay.py --open '
                         'or --rejoin)')
    else:
        candidates = [o.slot]
    session.clear_stale(o.state, log)   # an ended session's record goes; a running one refuses (STILL_RUNNING)
    if session.x4_running() and not o.same_pc and o.running is None:
        raise SystemExit('X4 is running; close it first')
    port = int(port)
    if not hostswitches.listed():   # a game of the lobby: its recipe had the host's list already (netjoin)
        session_switches(*files_address(o, host, port), o.token, candidates[0], o.runs, log)
    if not o.adaptive and o.window is None:
        if session_adaptive(*files_address(o, host, port), o.token, candidates[0], o.runs):
            o.adaptive = True
    if not o.adaptive:
        o.window = session_window(*files_address(o, host, port), o.token, candidates[0], o.window, o.runs, log)
    session_data = recipe.get('session') or {}
    if o.early and len(candidates) == 1 and str(session_data.get('seed', '')).isdigit():
        return early_join(o, candidates[0], recipe, log)
    state = None
    for index, slot in enumerate(candidates):
        nonce = o.nonce or previous_nonce(o.runs, slot, o.relay)
        if nonce:
            log(f'join: resuming the join of nonce {nonce}')
        try:
            req_kw = {'nonce': nonce, 'over': o.over}
            if (o.start and not preassigned_start) or o.fresh:
                req_kw.update(start=o.start, fresh=o.fresh)
            state = request(host, port, o.token, slot, o.wait, log, **req_kw)
        except SystemExit as error:   # a slot another player took: the next one with the same start
            if 'slot_not_absent' not in str(error) or index + 1 == len(candidates):
                raise SystemExit(f'{error}' + (f' (every open slot that plays {o.start} is taken)'
                                               if o.slot is None and 'slot_not_absent' in str(error) else '')) from None
            log(f'join: slot {slot} is taken; trying slot {candidates[index + 1]}')
            continue
        o.slot = slot
        break
    if o.start:
        log(f'join: slot {o.slot} plays {o.start}')
    folder = o.runs / (time.strftime('%Y%m%d-%H%M%S') + f'-hotjoin{o.slot}')
    (folder / 'join').mkdir(parents=True)
    state['relay'] = o.relay
    state_file = folder / 'join/state.json'
    state_file.write_text(json.dumps(state, indent=1) + '\n', encoding='utf-8')
    try:
        save, package, loaded = fetch_files(*files_address(o, host, port), o.token, o.slot, state, folder / 'join', log,
                                            o.offer_wait)
        log(f"join: T={state['tick']} saver={state['saver']} save {save.stat().st_size >> 20} MB, package "
            f"{package.stat().st_size >> 20} MB, verified")
        overlay, recipe = build_joiner_overlay(o.overlay, save, package, state['package_sha'], folder / 'overlay', log)
    except BaseException:   # X4 never loads this join: the relay hears it at once (give_up)
        give_up(host, port, o.token, o.slot, state, state_file, log)
        raise
    seed = None
    if o.running is not None:
        seed = int(session_data['seed']) if str(session_data.get('seed', '')).isdigit() else session.snapshot_seed(save)
    try:
        return session.join(session.JoinOptions(relay=o.relay, token=o.token, slot=o.slot, clients=recipe['players'],
                                                arm_at=None, overlay=overlay, snapshot=save, width=o.width, height=o.height,
                                                game=o.game, lanes=o.lanes, runs=o.runs, state=o.state, startup=o.startup,
                                                steam_fix=o.steam_fix, timeout=o.timeout, close_when_over=o.close_when_over,
                                                player_closes=o.player_closes, tick_hz=None, run_dir=folder, same_pc=o.same_pc, display=o.display, focus=o.focus,
                                                never_focus=o.never_focus, tile_skip=o.tile_skip, adaptive=o.adaptive, window=o.window,
                                                running=o.running, seed=seed,
                                                client_hook=o.client_hook, rejoin=o.rejoin, own_settings=o.own_settings, profile_id=o.profile_id,
                                                config_extra=o.config_extra), log)
    except session.NotInPlace:
        give_up(host, port, o.token, o.slot, state, state_file, log)
        raise
