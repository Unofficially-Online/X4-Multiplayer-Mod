"""The first game prepared in the background (docs/NETPLAY.md "Sessions made on the host's PC", 0.24); since 18 Dec
again, for the game this PC hosted last (prepare_on, note_hosted, target; host-fast).

A release ships no ready-made host sessions. The host's PC makes the session of a game when it is first hosted
(netkit.make_session, about 2 minutes, with the progress on the page) and keeps it, so the same game again needs no
wait. Up to 0.26.5 the helper also made the most common session (2 players, Discover, one shared company) beforehand:
a second X4 in the background 45 seconds after every helper start (after an install, an update, a Windows logon).
Since 9 Dec nothing is prepared ahead of need: the helper builds no Preparer (steamplay.NetHelper prepare=False), and
a save or session is made only when a player presses the button that needs it (Host, Continue, a join).

What stays: before_host and stop (a preparation that an older helper of this kit may still run is waited for or
stopped, so two captures never run at once), the busy marks the launchers write, page_view (shows such a preparation),
tidy (the cheap part of the helper's start: sessions an upgrade set aside are put back) and the Preparer itself (the
live check tools/dev/netplay_live_check.py drives it on purpose; nothing else starts it).

The Preparer, when something starts it, runs only when
- this kit keeps no such session yet, and its earlier tries with this gate DLL did not fail FAILURES_MAX times (a failed
  or stopped try waits RETRY_S, STOPPED_RETRY_S);
- the helper has run DELAY_S;
- nobody hosts, joins or plays: the helper's own page is idle and no launcher of this kit marked itself busy (busy
  marks: mark_busy, written by x4ls lobby's pump on each phase change), and no capture runs;
- an X4 the player started from Steam (their own profile) is open only on its Multiplayer page;
- this PC has FREE_GIB of memory free (a second X4 beside the page).

The capture runs as netkit.make_session(background=True); its state is the file prepare.json in the kit's
.local/netplay (read_state). Nothing is ever made in the player's own profile."""
import json
import os
from pathlib import Path
import threading
import time

from . import lobby, netkit

PLAYERS = 2
MODE = netkit.HOST_SESSION_MODE
START = netkit.HOST_SESSION_START
FREE_GIB = 8                 # memory free before the background capture starts (a capture X4 beside an X4 at its page)
DELAY_S = 45                 # after the helper's start
STEP_S = 5                   # how often the helper asks whether to start
RETRY_S = 15 * 60            # after a failed try
STOPPED_RETRY_S = 60         # after a try stopped for a game (it starts again once nobody plays)
FAILURES_MAX = 2             # tries that failed with one gate DLL; then only a Host makes it
STALE_S = 90                 # a 'running' state its preparer has not written for this long is gone (its helper ended)
HEARTBEAT_S = 10
BUSY_STALE_S = 600           # a busy mark not written again for this long is gone (its launcher refreshes it each minute)
BUSY_REFRESH_S = 60
STOP_WAIT_S = 45
PAGE_SEEN_S = 15             # a Steam-started X4 counts as on its Multiplayer page when the helper heard it this lately
ANNOUNCE_S = 10              # the pages say that a second X4 starts this long before it does (state 'running', stage 'announced')
READY_SHOW_S = 10 * 60       # 'The game is ready' stays on the pages this long after the preparation ended
# What the pages say while it runs (page_view), and after it ended well (READY_LINES).
TEXT = netkit.second_x4_text('your first game')
LINES = (TEXT, netkit.SECOND_X4_KEEP_PLAYING)
READY_LINES = (f'{netkit.GAME_READY_TEXT} Hosting 2 players with one shared company starts at once.',)
# A small window of Windows' own says it while no X4 page is open (steamplay.NetHelper.prepare_notice).
NOTICE_TEXT = (f'{TEXT}\n\n{netkit.SECOND_X4_KEEP_PLAYING} Its window stays behind the others and never takes the focus.'
               '\n\nThis message closes by itself when the game is ready.')
WAIT_TEXT = 'Your first game is being prepared in the background: hosting goes on as soon as it is ready.'
# The phases of a page that is not hosting, joining or playing (netplay.State.phase); any other phase is busy.
IDLE_PHASES = frozenset(('idle', 'browsing', 'error', 'starting', 'nohelper'))
# The phases of a game that starts or runs: a preparation running then stops (a game must not run beside a capture).
GAME_PHASES = frozenset(('loading', 'session', 'hosting', 'joined', 'waiting', 'choosing', 'restart'))


PREPARE_ENV = 'X4MP_HOST_PREPARE_LAST'
LAST_HOSTED = 'last-hosted.json'   # in the kit's sessions/: the game this PC hosted last (note_hosted)


def prepare_on(environ=None):
    """True (the default; X4MP_HOST_PREPARE_LAST=0 turns it off, as 9 Dec..18 Dec): the helper prepares the game this
    PC hosted last (else the default game) while nobody hosts, joins or plays, when it is not kept yet: after an update
    (another gate DLL, another key) the first Host of the same game then needs no capture (host-fast, 18 Dec)."""
    return (os.environ if environ is None else environ).get(PREPARE_ENV, '1').strip() != '0'


def note_hosted(kit, players, mode, start, opened=(), story=None):
    """The game a Host of this PC took (kept or made): the preparer's target. A galaxy start with the other players'
    start (netkit.players_start_of: an environment of the launcher, not the helper's) is not noted."""
    if netkit.players_start_of(start or ''):
        return
    try:
        Path(kit.sessions).mkdir(parents=True, exist_ok=True)
        Path(kit.sessions, LAST_HOSTED).write_text(json.dumps({
            'players': int(players), 'mode': mode or MODE, 'start': start or START,
            'open': sorted(int(k) for k in (opened or ())), 'story': None if story is None else bool(story)}),
            encoding='utf-8')
    except Exception:   # noqa: BLE001 - only the preparer's target: a Host never fails for it
        pass


def target(kit):
    """(players, mode, start, open slots, story) of the game to prepare: the last hosted one (note_hosted), else the
    default game (2 players, Discover, one shared company)."""
    try:
        data = json.loads(Path(kit.sessions, LAST_HOSTED).read_text(encoding='utf-8'))
        players, mode, start = int(data['players']), str(data['mode']), str(data['start'])
        opened = tuple(int(k) for k in data.get('open') or ())
        story = data.get('story')
        if players >= 2 and mode and start:
            return players, mode, start, opened, None if story is None else bool(story)
    except Exception:   # noqa: BLE001 - none noted yet, or unreadable: the default game
        pass
    return PLAYERS, MODE, START, (), False


def key(kit):
    players, mode, start, opened, _ = target(kit)
    return netkit.host_session_key(kit, players, mode, start, opened)


def folder(kit):
    return kit.local / 'netplay'


def state_path(kit):
    return folder(kit) / 'prepare.json'


def stop_path(kit):
    return folder(kit) / 'prepare.stop'


def busy_folder(kit):
    return folder(kit) / 'busy'


def read_json(path, tries=25):
    """The JSON object in path, {} when there is none. Windows refuses a read for a moment while another process or
    thread replaces the file (write_atomic): such a read is tried again, so that a running preparation never reads as
    ended."""
    for attempt in range(tries):
        try:
            data = json.loads(path.read_text(encoding='utf-8'))
        except FileNotFoundError:
            return {}
        except (OSError, ValueError):
            if attempt + 1 == tries:
                return {}
            time.sleep(0.02)
            continue
        return data if isinstance(data, dict) else {}
    return {}


def read_state(kit):
    return read_json(state_path(kit))


def write_json(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    lobby.write_atomic(path, json.dumps(data, indent=1, sort_keys=True) + '\n')


def running(state, now=None, alive=None):
    """True while a preparation runs: its state says so, its process lives and it wrote the state lately."""
    if not isinstance(state, dict) or state.get('state') != 'running':
        return False
    pid = state.get('pid')
    if not isinstance(pid, int) or not (alive or launcher_alive(state))(pid):
        return False
    try:
        updated = float(state.get('updated') or 0)
    except (TypeError, ValueError):
        return False
    return (time.time() if now is None else now) - updated < STALE_S


def page_view(kit, state=None, now=None):
    """(lines, progress) for an idle page: LINES and the preparation's progress while it runs; READY_LINES for
    READY_SHOW_S after it ended well; else ((), None)."""
    state = read_state(kit) if state is None else state
    if not running(state):
        if isinstance(state, dict) and state.get('state') == 'done':
            try:
                ended = float(state.get('updated') or 0)
            except (TypeError, ValueError):
                ended = 0.0
            if (time.time() if now is None else now) - ended < READY_SHOW_S:
                return READY_LINES, {'what': 'prepare', 'done': 1.0, 'ready': True}
        return (), None
    try:
        done = round(max(0.0, min(1.0, float(state.get('done') or 0))), 3)
    except (TypeError, ValueError):
        done = 0.0
    return LINES, {'what': 'prepare', 'done': done}


def launcher_alive(data):
    """pid -> True when the launcher a state or busy mark names still runs: that very process (the 'stamp' it wrote:
    creation time and image), not a pid Windows gave to another program since (12 Dec); an older file: a Python."""
    return lambda pid: lobby.same_process(pid, data.get('stamp'), ('python',))


# ---- the busy marks of the launchers of this kit ----
def mark_busy(kit, phase, pid=None):
    """This process's page is in phase: a busy one is marked (busy/<pid>.json), an idle one takes its mark away."""
    path = busy_folder(kit) / f'{pid or os.getpid()}.json'
    try:
        if phase in IDLE_PHASES:
            path.unlink(missing_ok=True)
        else:
            write_json(path, {'pid': pid or os.getpid(), 'phase': str(phase), 'updated': time.time(),
                              'stamp': lobby.process_stamp(pid or os.getpid())})
    except OSError:
        pass


def busy(kit, own=None, alive=None, now=None):
    """{pid: phase} of the other launchers of this kit that host, join or play now (their marks); the marks of ended
    processes and stale ones are taken away."""
    found = {}
    marks = busy_folder(kit)
    if not marks.is_dir():
        return found
    now = time.time() if now is None else now
    own = os.getpid() if own is None else own
    for path in sorted(marks.glob('*.json')):
        data = read_json(path)
        pid = data.get('pid')
        try:
            fresh = now - float(data.get('updated') or 0) < BUSY_STALE_S
        except (TypeError, ValueError):
            fresh = False
        if not isinstance(pid, int) or not fresh or not (alive or launcher_alive(data))(pid):
            try:
                path.unlink()
            except OSError:
                pass
            continue
        if pid != own:
            found[pid] = str(data.get('phase'))
    return found


class BusyMark:
    """A launcher's page phase, marked for the preparer (mark_busy): update(phase) every pump round writes on a change
    and refreshes a busy mark each BUSY_REFRESH_S; clear() at the launcher's end."""

    def __init__(self, kit, clock=time.time):
        self.kit = kit
        self.clock = clock
        self.phase = None
        self.at = 0.0

    def update(self, phase):
        now = self.clock()
        if phase in IDLE_PHASES and phase == self.phase:   # a mark before_host wrote meanwhile goes too
            path = busy_folder(self.kit) / f'{os.getpid()}.json'
            if path.is_file():
                mark_busy(self.kit, phase)
            return
        if phase == self.phase and now - self.at < BUSY_REFRESH_S:
            return
        self.phase, self.at = phase, now
        mark_busy(self.kit, phase)

    def clear(self):
        mark_busy(self.kit, 'idle')
        self.phase = 'idle'


def capture_recorded(kit):
    """A capture runs for this kit (its record: netkit.clean_capture). A record none of whose processes runs any more
    (its app or PC ended mid-capture) is cleaned here and does not count (session.clear_stale: 18 Dec, a record of 9 Dec
    held every background preparation and every Host back)."""
    state = kit.local / netkit.CAPTURE_STATE
    if not (state / 'session.json').is_file():
        return False
    try:
        netkit.session.clear_stale(state, log=lambda line: None)
    except SystemExit:
        return True
    except OSError:
        return True
    return False


# ---- what a Host and a join do while it runs ----
def released(kit):
    return kit is not None and getattr(kit, 'kind', None) == 'release'


def before_host(job, kit, players, mode, start, opened=(), sleep=time.sleep):
    """A Host job (nethost.HostJob, steamplay.HostHandOver) before it looks for a kept session: a background
    preparation of this very game is waited for (the page shows WAIT_TEXT and its progress; the job's Cancel leaves it
    running); one of another game is stopped (one capture at a time). Returns the preparation's end state, or None when
    none ran. The Host marks itself busy first and the preparer looks at the marks again after it wrote its state
    (Preparer.run): of a Host and a preparation that begin at once, one sees the other."""
    if not released(kit):
        return None
    mark_busy(kit, 'preparing')
    state = read_state(kit)
    if not running(state):
        return None
    if state.get('key') != netkit.host_session_key(kit, players, mode or MODE, start or START, opened):
        stop(kit, 'a game of another setup is hosted', log=job.flow.log, check=job.check, sleep=sleep)
        return 'stopped'
    job.step('waiting for the background preparation of this game')
    job.show('preparing', WAIT_TEXT, progress={'what': 'session', 'done': float(state.get('done') or 0)})
    while running(state):
        job.check()
        job.progress('session', float(state.get('done') or 0))
        sleep(0.5)
        state = read_state(kit)
    job.flow.log(f'netplay: HOST: the background preparation ended {state.get("state") or "without a word"}')
    return state.get('state')


def stop(kit, why, log=print, wait=STOP_WAIT_S, check=None, sleep=time.sleep, clock=time.time):
    """A running preparation is asked to stop (stop_path) and waited for (at most wait seconds; check: a job's own
    cancel). True when one ran."""
    if not released(kit) or not running(read_state(kit)):
        return False
    log(f'netplay: the background preparation is stopped: {why}')
    try:
        write_json(stop_path(kit), {'why': why, 'at': time.time()})
    except OSError as error:
        log(f'netplay: the stop could not be asked for: {error}')
        return True
    end = clock() + wait
    while running(read_state(kit)) and clock() < end:
        if check is not None:
            check()
        sleep(0.5)
    return True


# ---- the helper's preparer ----
class Preparer:
    """The helper's background preparation (see the module text). step() decides every STEP_S; the session is made in a
    thread of its own. make, fits: netkit.make_session and netkit.beside_fits (a test's stand-ins). blocked(): the
    helper's own reason not to start now (its page busy, a Steam-started X4 not on its page) or None. before(): the
    helper's step right before the capture (the Steam-started X4's instance mutex freed). interrupt(): a reason to stop
    a running preparation (a game started in the helper) or None."""

    def __init__(self, kit, log=print, make=None, fits=None, blocked=None, before=None, interrupt=None, clock=time.time,
                 started=None, alive=None, announce_s=ANNOUNCE_S, announce=None):
        self.kit = kit
        self.log = log
        self.make = make or netkit.make_session
        self.fits = fits or netkit.beside_fits
        self.blocked = blocked or (lambda: None)
        self.before = before or (lambda: None)
        self.interrupt = interrupt or (lambda: None)
        self.clock = clock
        self.started = clock() if started is None else started
        self.alive = alive
        self.announce_s = announce_s   # the pages say it this long before the second X4 starts
        self.announce = announce       # announce(True) before, announce(False) once it ended (the helper's notice)
        self.thread = None
        self.cancelled = threading.Event()
        self.lock = threading.Lock()
        self.state = {}
        self.said = ''   # the reason logged last (None: it started)
        self.gate = None

    def gate_part(self):
        if self.gate is None and self.kit.gate_dll is not None:
            self.gate = netkit.sha256_file(self.kit.gate_dll)[:8]
        return self.gate

    def busy_now(self):
        return busy(self.kit, alive=self.alive)

    def reason(self):
        """Why no preparation starts now (a short text for the log), or None."""
        kit = self.kit
        if kit.kind != 'release' or kit.gate_dll is None:
            return 'not a release kit with its gate DLL'
        if self.thread is not None and self.thread.is_alive():
            return 'it runs'
        try:
            players, mode, start, opened, story = target(kit)
            if netkit.cached_session(kit, players, mode, start, opened, story) is not None:
                return 'the session is kept already'
        except netkit.KitError as error:
            return f'the kept session cannot be read: {error}'
        state = read_state(kit)
        if running(state, alive=self.alive):
            return 'another process prepares it'
        now = self.clock()
        same_gate = state.get('gate') == self.gate_part()
        failures = int(state.get('failures') or 0) if same_gate else 0
        if failures >= FAILURES_MAX:
            return f'it failed {failures} times with this gate DLL (a Host makes the session)'
        try:
            since = now - float(state.get('updated') or 0)
        except (TypeError, ValueError):
            since = RETRY_S
        if same_gate and state.get('state') == 'failed' and since < RETRY_S:
            return 'it failed a moment ago'
        if same_gate and state.get('state') == 'stopped' and since < STOPPED_RETRY_S:
            return 'it was stopped a moment ago'
        if now - self.started < DELAY_S:
            return 'the helper has just started'
        why = self.blocked()
        if why:
            return why
        from . import rejoin
        if rejoin.resync_running():   # a capture X4 beside a resync's save, preparation and load: never (19 Dec)
            return 'a resync runs'
        others = self.busy_now()
        if others:
            return 'a game is hosted, joined or played (' + ', '.join(f'{pid}: {phase}' for pid, phase in sorted(others.items())) + ')'
        if capture_recorded(kit):
            return 'a session is being made'
        if not self.fits(FREE_GIB):
            return f'less than {FREE_GIB} GB of memory free'
        return None

    def step(self):
        """Start the preparation when nothing speaks against it; the reason not to is logged when it changes."""
        why = self.reason()
        if why != self.said:
            self.said = why
            self.log(f'netplay: background preparation of the first game: {why or "starts"}')
        if why is None:
            self.start()
        return why

    def start(self):
        previous = read_state(self.kit)
        failures = int(previous.get('failures') or 0) if previous.get('gate') == self.gate_part() else 0
        now = time.time()
        self.cancelled.clear()
        try:
            stop_path(self.kit).unlink(missing_ok=True)
        except OSError:
            pass
        self.state = {'state': 'running', 'pid': os.getpid(), 'stamp': lobby.process_stamp(os.getpid()),
                      'key': key(self.kit), 'gate': self.gate_part(), 'done': 0.0,
                      'started': now, 'updated': now, 'failures': failures, 'stage': 'announced'}
        self.write()
        self.thread = threading.Thread(target=self.run, name='netplay-prepare', daemon=True)
        self.thread.start()

    def write(self, **fields):
        with self.lock:
            self.state.update(fields, updated=time.time())
            try:
                write_json(state_path(self.kit), self.state)
            except OSError as error:
                self.log(f'netplay: the preparation state could not be written: {error}')

    def progress(self, done):
        done = round(max(0.0, min(1.0, float(done))), 3)
        if done != self.state.get('done'):
            self.write(done=done)

    def watch(self, ended):
        """While the capture runs: a stop asked for (stop_path), a game that starts (the busy marks of the others in a
        game phase, the helper's interrupt) end it; the state is written every HEARTBEAT_S."""
        beat = time.time()
        while not ended.wait(1.0):
            why = None
            if stop_path(self.kit).is_file():
                why = read_json(stop_path(self.kit)).get('why') or 'asked to stop'
            else:
                games = {pid: phase for pid, phase in self.busy_now().items() if phase in GAME_PHASES}
                why = self.interrupt() or (f'a game starts ({", ".join(sorted(set(games.values())))})' if games else None)
            if why:
                self.log(f'netplay: background preparation stops: {why}')
                self.stop_why = str(why)
                self.cancelled.set()
                return
            if time.time() - beat >= HEARTBEAT_S:
                beat = time.time()
                self.write()

    def run(self):
        ended = threading.Event()
        self.stop_why = None
        watcher = threading.Thread(target=self.watch, args=(ended,), name='netplay-prepare-watch', daemon=True)
        watcher.start()
        try:
            # what started meanwhile (a Host marks itself before it reads this state: one of the two sees the other)
            why = self.blocked() or (', '.join(sorted(set(self.busy_now().values()))) or None)
            if why:
                self.cancelled.set()
                self.stop_why = f'a game began at the same moment ({why})'
                raise netkit.KitError(self.stop_why)
            if self.announce is not None:
                self.announce(True)
            # said first (the pages read this state), then the second X4 starts: a stop meanwhile starts nothing
            if self.announce_s and self.cancelled.wait(self.announce_s):
                raise netkit.KitError('stopped before its X4 started')
            self.write(stage='capture')
            self.before()
            players, mode, start, opened, story = target(self.kit)
            files = self.make(self.kit, players, mode, start, self.progress, self.log, self.cancelled, beside=True,
                              background=True, story=story, open_slots=opened)
        except BaseException as error:   # noqa: BLE001 - the helper goes on; a Host makes the session then
            ended.set()
            if self.cancelled.is_set():
                self.write(state='stopped', why=self.stop_why or str(error))
            else:
                self.log(f'netplay: the background preparation failed: {type(error).__name__}: {error}')
                self.write(state='failed', error=str(error)[:400], failures=int(self.state.get('failures') or 0) + 1)
        else:
            ended.set()
            self.log(f'netplay: the first game is prepared ({files.overlay.parent.name}): hosting it needs no wait')
            self.write(state='done', done=1.0, failures=0)
        finally:
            ended.set()
            if self.announce is not None:
                try:
                    self.announce(False)
                except Exception as error:   # noqa: BLE001 - only a notice
                    self.log(f'netplay: the preparation notice: {error}')
            try:
                stop_path(self.kit).unlink(missing_ok=True)
            except OSError:
                pass

    def stop(self, why='the helper ends'):
        """The helper ends: a running preparation ends with it."""
        if self.thread is not None and self.thread.is_alive():
            self.stop_why = why
            self.cancelled.set()
            self.thread.join(30)


def tidy(kit, log=print):
    """At the helper's start: the sessions an upgrade set aside put back (netkit.restore_kept_sessions: a rename, no
    build). Nothing is made or built here: a kept session of an older release is built again with this release's code
    only when it is hosted (netkit.current_session in the Host). Errors are logged, never raised."""
    if kit.kind != 'release':
        return []
    try:
        return netkit.restore_kept_sessions(kit, log)
    except OSError as error:
        log(f'netplay: the set-aside sessions could not be restored: {error}')
        return []
