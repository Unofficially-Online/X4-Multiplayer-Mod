"""The master's relay pool: tools/dev/native_gate_relay.py for each relay-mode game (docs/NETPLAY.md, "Starting a game").

The relay is the one x4ls serve runs, started the same way (session.relay_command, the drop-in arguments, the join file
service on the relay's port number over TCP) and ended the same way (the relay exits, no step for --idle-end/--idle-left
seconds, or the session's last tick). What differs is where its settings come from: serve reads them from the kit's
play overlay (session.play_settings reads the overlay's config.lua.append with the session defaults applied), and the
master has no overlay, only the host's uploaded play-recipe.json. session.relay_command itself needs no overlay once it
is given the tick rate, the lookahead and the tick count, so recipe_settings computes those three from the recipe as
data: the pilot window's end (the recipe's `window`), the host's --set lines for native_gate_tick_hz and
native_gate_lookahead, and otherwise the defaults table (tools/dev/native_gate_defaults.lua), each checked against the
relay's ranges. Nothing of the recipe is executed or passed through as an argument.

Who may send: --allow-from the players' public IPs as the master saw them, and --allow-file for a player admitted later
(a late joiner, or a player whose address changed). The relay's own folder (relay.log, the report, the status file,
the join files) lives in the game's data folder and goes with the game."""
from dataclasses import dataclass
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
import threading
import time

from ..launcher import hotjoin, serve, session

RECIPE_KIND = 'x4ls-play-recipe'     # tools/build_play_overlay.py RECIPE_KIND, RECIPE_VERSION
RECIPE_VERSION = 1
JOURNAL_MB = 128                     # a relay's input journal here: at most this many MB (it goes with its game)
TICK_MAX = 8388607                   # the pilot window bound (players/input/pilot_inputs.h PILOT_TICK_MAX)
TICK_RATES = tuple(range(20, 121))   # the relay's --tick-hz choices: any whole rate 20..120 (core/tick.h)
LOOKAHEAD_MAX = 8                    # the relay's --lookahead bound
SETS_MAX = 1024
SET_TEXT_MAX = 512
# Settings a master relay cannot serve: wire crypto needs a key file and peer links an extension; the relay command has
# neither, so the clients and the relay would disagree. The adaptive window (protocol 5, relay --adaptive) it runs when
# the host asks for it (create_game adaptive: true, a release of 1 Dec or later) for a game without drop-in slots, and
# says so in the start (relay.adaptive), which is what the players' configs follow (netplay.start_adaptive).
UNSERVED = ('native_gate_wire_crypto', 'native_gate_peer_window')
DROP_IN_DEFAULT_RTT_MS = 150         # a drop-in game's window when nobody measured the site (session.window_for_rtt)
DONE_GRACE_S = 10                    # after the session's last tick the clients get their last permits, then the relay ends
RELAY_TERM_S = 30                    # SIGTERM to the end of the relay's full report (a 2-hour game: ~260 MB of JSON), then kill
FALLBACK_DEFAULTS = {'native_gate_tick_hz': 30, 'native_gate_lookahead': 1}


class RecipeError(ValueError):
    pass


class RelayError(RuntimeError):
    pass


@dataclass
class RelaySettings:
    players: int
    open_slots: tuple
    ticks: int          # the relay's --ticks: the pilot window's end + session.PLAY_TAIL_TICKS, as x4ls play and serve
    tick_hz: int
    lookahead: int
    adaptive: bool = False   # relay --adaptive (session.adaptive_relay_args); the start says so
    tick_dynamic: str = ''   # relay --tick-dynamic MIN:MAX (native_gate_tick_dynamic; '': a fixed rate)
    measured: bool = False   # a drop-in game whose host asked: the server sets lookahead from the pings (start.lookahead)
    host_slot: int = 1       # relay --host-slot: a continued game hosted by its player K (hostslot, 7 Dec)
    stand_in: tuple = ()     # relay --stand-in: a continued game's saved players nobody joined, parked from tick 0
    p2p: bool = False        # relay --adaptive-p2p: an adaptive game whose recipe sets native_gate_p2p=true (the host's switch)
    rejoin_slots: tuple = () # relay --rejoin: active slots 2..N that may drop/resync and hot-join back in place

    @property
    def present(self):
        """The slots of the common load (every slot that is not open)."""
        return [slot for slot in range(1, self.players + 1) if slot not in self.open_slots]


DEFAULTS_CACHE = {}


def default_value(key):
    """The session default of `key` from tools/dev/native_gate_defaults.lua (the one source of truth), as an int."""
    if not DEFAULTS_CACHE:
        try:
            sys.path.insert(0, str(session.ROOT / 'tools/dev'))
            import native_gate_defaults
            for entry_key, value, _needs, _why in native_gate_defaults.load()['on']:
                if entry_key in FALLBACK_DEFAULTS and value.strip().isdigit():
                    DEFAULTS_CACHE[entry_key] = int(value.strip())
        except (OSError, ValueError, ImportError):
            pass
        for fallback_key, fallback in FALLBACK_DEFAULTS.items():
            DEFAULTS_CACHE.setdefault(fallback_key, fallback)
    return DEFAULTS_CACHE[key]


def set_value(sets, key):
    """The value text of the last --set line for `key` ('native_gate_KEY=VALUE'), unquoted, or None."""
    found = None
    for item in sets:
        name, equals, value = item.replace(' ', '').partition('=')
        if equals and name == key:
            found = value.strip('\'"')
    return found


def int_setting(sets, key, allowed):
    text = set_value(sets, key)
    if text is None:
        return default_value(key)
    if not text.isdigit() or int(text) not in allowed:
        raise RecipeError(f'{key}={text} is not one the relay serves')
    return int(text)


def tick_dynamic_setting(sets, tick_hz, mixed):
    """The relay's --tick-dynamic: the recipe's native_gate_tick_dynamic, else the session default; none in a mixed
    Windows/Linux game (the Linux gate keeps one rate). RecipeError for a range the relay does not serve."""
    if mixed:
        return ''
    text = set_value(sets, 'native_gate_tick_dynamic')
    tools = session.tick_rate_tools()
    if text is None:
        try:
            import native_gate_defaults
            text = next((value for key, value, _needs, _why in native_gate_defaults.load()['on'] if key == 'native_gate_tick_dynamic'), '')
        except (OSError, ValueError, ImportError):
            return ''
    try:
        return tools.session_range(text, tick_hz)
    except ValueError:
        raise RecipeError(f'native_gate_tick_dynamic={text} is not a range the relay serves') from None


def recipe_settings(data, players_max, open_slots, adaptive=False):
    """The relay settings of an uploaded play-recipe.json (bytes), for a game registered with `players_max` slots and
    `open_slots`; adaptive: the host asked for the adaptive window. RecipeError says why a recipe cannot run on the
    master's relay."""
    try:
        recipe = json.loads(data.decode('utf-8'))
    except (UnicodeDecodeError, ValueError, RecursionError):
        raise RecipeError('play-recipe.json is not JSON') from None
    if not isinstance(recipe, dict) or recipe.get('kind') != RECIPE_KIND or recipe.get('version') != RECIPE_VERSION:
        raise RecipeError('play-recipe.json is not a play recipe of this version')
    players = recipe.get('players')
    if type(players) is not int or players != players_max:
        raise RecipeError(f'the recipe is for {players!r} players, the game has {players_max} slots')
    opened = recipe.get('open', [])
    if not isinstance(opened, list) or not all(type(slot) is int for slot in opened):
        raise RecipeError('the recipe\'s open slots are not slot numbers')
    if sorted(set(opened)) != sorted(open_slots):
        raise RecipeError('the recipe\'s open slots are not the game\'s')
    rejoined = recipe.get('rejoin', [])
    if not isinstance(rejoined, list) or not all(type(slot) is int for slot in rejoined):
        raise RecipeError('the recipe\'s rejoin slots are not slot numbers')
    rejoined = sorted(set(rejoined))
    if rejoined and (min(rejoined) < 2 or max(rejoined) > players or set(rejoined) & set(opened)):
        raise RecipeError('the recipe\'s rejoin slots are out of range or overlap open slots')
    window = recipe.get('window')
    if not isinstance(window, list) or len(window) != 2 or not all(type(tick) is int for tick in window):
        raise RecipeError('the recipe has no pilot window')
    if not 0 <= window[0] < window[1] <= TICK_MAX:
        raise RecipeError('the recipe\'s pilot window is out of range')
    sets = recipe.get('set', [])
    if not isinstance(sets, list) or len(sets) > SETS_MAX:
        raise RecipeError('the recipe\'s settings are not a list')
    if not all(isinstance(item, str) and len(item) <= SET_TEXT_MAX for item in sets):
        raise RecipeError('the recipe\'s settings are not text lines')
    for key in UNSERVED:
        if set_value(sets, key) not in (None, 'false', 'nil'):
            raise RecipeError(f'{key} needs a relay option the master does not run')
    tick_hz = int_setting(sets, 'native_gate_tick_hz', TICK_RATES)
    tick_dynamic = tick_dynamic_setting(sets, tick_hz, bool(recipe.get('mixed_platform')))
    # Hot-joinable games now support protocol 5 adaptive window + dynamic tick-rate via X4MJ SEC_ADAPT.
    # Only mixed Windows/Linux games (no protocol 5 in the Linux gate) or recipes that explicitly pin a fixed
    # lookahead stay on fixed protocol 4.
    recipe_window = set_value(sets, 'native_gate_lookahead')
    fixed_only = bool(recipe.get('mixed_platform'))
    if recipe_window == 'adaptive' and fixed_only:
        raise RecipeError('an adaptive window needs a game on one platform')
    if recipe_window == 'adaptive' or (adaptive and recipe_window is None and not fixed_only):
        return RelaySettings(players=players, open_slots=tuple(sorted(set(opened))),
                             ticks=window[1] + session.PLAY_TAIL_TICKS, tick_hz=tick_hz,
                             lookahead=session.adaptive_kmax(tick_dynamic=tick_dynamic), adaptive=True, tick_dynamic=tick_dynamic,
                             p2p=set_value(sets, 'native_gate_p2p') == 'true', rejoin_slots=tuple(rejoined))
    lookahead = int_setting(sets, 'native_gate_lookahead', range(1, LOOKAHEAD_MAX + 1))
    return RelaySettings(players=players, open_slots=tuple(sorted(set(opened))),
                         ticks=window[1] + session.PLAY_TAIL_TICKS, tick_hz=tick_hz, lookahead=lookahead, tick_dynamic=tick_dynamic,
                         measured=bool(adaptive and opened and recipe_window is None and not recipe.get('mixed_platform')),
                         rejoin_slots=tuple(rejoined))


def lane_bytes():
    """Whether the relays started here take a record of the bulk lane as bytes (native_gate_bulk_lane.py, NGBLRW). The
    health answer and each game's start say so: only then does a game over this server share its sectors out between the PCs
    (the launcher's netplay.sectors_as_the_relay_can)."""
    return session.bulk_lane_switch(os.environ)


def sector_bytes():
    """Whether the relays started here carry what the PCs of a game that shares its sectors out tell each other (the bulk
    lane's records as bytes). The health answer and each game's start say so, whatever lane_bytes says: that older word also
    opens the fast way into a running game, in every launcher from 0.29.3 on."""
    return session.bulk_lane_switch(os.environ)


def relay_command(settings, port, token, run_dir, bind, addresses, allow_file, stall_drop_s=session.PLAY_STALL_DROP_S,
                  join_catchup=120):
    """The relay's command line: session.relay_command as serve calls it (every slot a remote one, play mode, a stall
    drop), then --allow-file, and for open slots serve's drop-in arguments."""
    play = session.Options(clients=settings.players, overlay=Path('play-recipe.json'), snapshot=Path('snapshot'),
                           ticks=settings.ticks, tick_hz=settings.tick_hz, lookahead=settings.lookahead, play=True,
                           adaptive=settings.adaptive, tick_dynamic=settings.tick_dynamic,
                           stall_drop_ms=1000 * stall_drop_s, port=port,
                           remote_slots=tuple(range(1, settings.players + 1)), bind=bind, allow_from=tuple(addresses),
                           net_delay_ms=session.explicit_net_delay_ms(),   # a test of a master on one PC (as x4ls serve)
                           host_left_s=session.HOST_LEFT_S,   # the game ends with its host, after the others saved it (0.26.3)
                           control_file=Path(run_dir) / CONTROL_FILE,   # the host's kick (api_kick)
                           host_slot=getattr(settings, 'host_slot', 1), stand_in=tuple(getattr(settings, 'stand_in', ())))
    command = session.relay_command(play, port, token, Path(run_dir))
    command += ['--allow-file', str(allow_file), '--journal-mb', str(JOURNAL_MB)]
    if getattr(settings, 'p2p', False) and settings.adaptive and '--adaptive-forward' in command and '--adaptive-p2p' not in command:
        command.append('--adaptive-p2p')   # the players' direct connections: the relay names the peers (no recipe folder here)
    rejoin_slots = tuple(getattr(settings, 'rejoin_slots', ()) or ())
    if settings.open_slots or rejoin_slots:
        given = ('--join-max-pause', '--join-catchup-limit')
        command += hotjoin.relay_join_args(list(settings.open_slots), settings.present, given=given, observe=True,
                                           rejoin=list(rejoin_slots))
        command += ['--join-max-pause', str(serve.join_pause_limit(0)), '--join-catchup-limit', str(join_catchup)]
    return command


CONTROL_FILE = 'control.txt'   # relay --control-file in the game's relay folder: the host's kick and resync (api_kick, api_resync)


def kick(relay, slot):
    """The host removed slot `slot`: one line for the relay (it drops the slot at once and tells its client)."""
    try:
        with (Path(relay.run_dir) / CONTROL_FILE).open('a', encoding='ascii') as f:
            f.write(f'kick {int(slot)}\n')
    except OSError:
        pass


def resync(relay, info):
    """The host asks for a restart after a desync: one line 'resync <info>' for the relay (games.RESYNC_INFO)."""
    try:
        with (Path(relay.run_dir) / CONTROL_FILE).open('a', encoding='ascii') as f:
            f.write(f'resync {info}\n')
    except OSError:
        pass


def resync_slot(relay, slot, info):
    """The host asks for a single-player hot-join resync: one line 'resync-slot K <info>' for the relay."""
    try:
        with (Path(relay.run_dir) / CONTROL_FILE).open('a', encoding='ascii') as f:
            f.write(f'resync-slot {int(slot)} {info}\n')
    except OSError:
        pass


def serves_after_host(status_file):
    """The relay's status says the host left and the others are saving (relay --end-with-host, docs/NETPLAY.md "When the
    host leaves"): its game's end (the host's delete, its heartbeat gone) waits for it before the relay stops."""
    try:
        status = json.loads(Path(status_file).read_text())
    except (OSError, ValueError):
        return False
    return isinstance(status, dict) and bool(status.get('host_left')) and not status.get('failure') and not status.get('done')


DROP_ROW = re.compile(r'NATIVE_GATE DROP slot=(\d+) tick=(\d+)')


class MasterDropIn(serve.DropIn):
    """serve.DropIn without a lobby connection: the allow list, the open slots the relay reports taken, and the join
    files (verified, then served by joinfiles.FileService on the relay's port). Where serve asks the saver's launcher
    over its TCP connection, the master lists the join in the saver's lobby answers (send_join) and the saver uploads
    the two files over HTTP."""
    def __init__(self, run_dir, token, bind, port, open_slots, addresses, log):
        super().__init__(None, run_dir, token, bind, port, open_slots, addresses, log)
        self.poll_lock = threading.Lock()   # the sweep and a player's leave both read the relay's rows (one reader)
        self.dropped_slots = set()          # slots dropped by the relay (NATIVE_GATE DROP): drained by Master.sync_relay_drops
        self.given_up = []                  # ticks whose files do not come: what came of them is dropped by Master.sweep

    def poll(self):
        """Follow the relay's join and drop rows; True when a saver has a join to send or a slot was vacated."""
        with self.poll_lock:
            return self._poll()

    def _poll(self):
        asked = False
        for line in self.relay_log.lines():
            dropped = DROP_ROW.match(line)
            if dropped:
                slot = int(dropped.group(1))
                with self.lock:
                    self.taken.pop(slot, None)
                    self.dropped_slots.add(slot)
                self.log(f'relay: {line.strip()[:200]}')
                asked = True
                continue
            row = serve.JOIN_ROW.match(line)
            if not row:
                continue
            slot = int(row.group(1))
            state = row.group(2)
            with self.lock:
                if state in serve.TAKEN:
                    self.taken[slot] = state
                elif state == 'failed':
                    self.taken.pop(slot, None)
            self.log(f'relay: {line.strip()[:200]}')
            # The relay's ready row, not every saver's SAVED row: each present slot saves at T and writes its own package
            # (hotjoin.ReadyJoins; v0.26.5: the last SAVED row, the slower saver's, was taken, and the joiner refused it).
            chosen = self.ready.line(line)
            if chosen:
                _slot, saver, tick, package_sha = chosen
                with self.lock:
                    self.asked[tick] = (slot, saver, package_sha)
                asked = True
        late = self.give_up()
        with self.lock:
            self.given_up += late
        return asked or bool(late)

    def take_given_up(self):
        with self.lock:
            out, self.given_up = self.given_up, []
            return out

    def take_drops(self):
        """Drain slots the relay reported dropped (NATIVE_GATE DROP), sorted."""
        with self.lock:
            out = sorted(self.dropped_slots)
            self.dropped_slots.clear()
            return out

    def offer_packed(self, path):
        """A compressed package the master checked (server.unpack_join): offered before the raw one, so that a joiner
        takes it (joinfiles.fetch_package)."""
        size, _ = self.service.offer(path.name, path)
        self.log(f'relay: join {path.name}: offered compressed ({size >> 20} MB)')

    def join_state(self, slot):
        """The relay's last join row for `slot` ('queued', ..., 'joined'), or None (none, or its join failed)."""
        with self.lock:
            return self.taken.get(slot)

    def played(self, slot):
        """Whether the relay has taken `slot` for a join (requested and on); a slot it never took, or whose join failed,
        may be joined again."""
        with self.lock:
            return slot in self.taken

    def pending(self):
        """The joins whose files the master still waits for: {tick: (slot, saver, package sha)}."""
        with self.lock:
            return dict(self.asked)


def port_free(bind, port):
    """Whether `port` can be bound on `bind` for UDP (the relay) and TCP (its join files) both."""
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as udp:
            udp.bind((bind, port))
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as tcp:
            tcp.bind((bind, port))
        return True
    except OSError:
        return False


class RelayPool:
    """The ports of --relay-ports and how many relays run (MasterLimits.relays_max)."""
    def __init__(self, first, last, bind, relays_max):
        self.ports = range(first, last + 1)
        self.bind = bind
        self.relays_max = relays_max
        self.taken = set()
        self.lock = threading.Lock()

    def take(self):
        """A free port, or None when the pool is full."""
        with self.lock:
            if len(self.taken) >= self.relays_max:
                return None
            for port in self.ports:
                if port not in self.taken and port_free(self.bind, port):
                    self.taken.add(port)
                    return port
        return None

    def give_back(self, port):
        with self.lock:
            self.taken.discard(port)

    def running(self):
        with self.lock:
            return len(self.taken)


class RelayGame:
    """One relay-mode game's relay: its process, its folder, who may send to it, and (open slots) its join files."""
    def __init__(self, settings, port, token, run_dir, bind, addresses, log, limits):
        self.settings = settings
        self.port = port
        self.token = token
        self.run_dir = Path(run_dir)
        self.bind = bind
        self.log = log
        self.limits = limits
        self.allowed = set(addresses)
        self.allow_file = self.run_dir / 'allow.txt'
        self.status_file = self.run_dir / 'desync-status.json'
        self.process = None
        self.output = None
        self.dropin = None
        self.seen = [None, time.time()]   # serve.idle_seconds: the relay's step and when it last changed
        self.done_at = None
        self.lock = threading.Lock()

    def start(self):
        """Start the relay and wait until it listens; RelayError when it does not. Whatever breaks off, nothing is left
        running or listening, and the game may start again in the same folder."""
        self.run_dir.mkdir(parents=True, exist_ok=True)
        try:
            joinable = sorted({*self.settings.open_slots, *self.settings.rejoin_slots})
            if joinable:
                self.dropin = MasterDropIn(self.run_dir, self.token, self.bind, self.port, joinable,
                                           sorted(self.allowed), self.log)
            else:
                self.allow_file.write_text('', encoding='ascii')
            command = relay_command(self.settings, self.port, self.token, self.run_dir, self.bind, sorted(self.allowed),
                                    self.allow_file)
            self.output = (self.run_dir / 'relay.log').open('w', encoding='utf-8')
            self.process = subprocess.Popen(command, cwd=session.ROOT, stdout=self.output, stderr=subprocess.STDOUT,
                                            stdin=subprocess.DEVNULL)
            self.wait_ready()
        except BaseException:
            self.stop()
            raise
        return self

    def wait_ready(self):
        deadline = time.monotonic() + self.limits.relay_ready_s
        log_path = self.run_dir / 'relay.log'
        while time.monotonic() < deadline:
            text = log_path.read_text(encoding='utf-8', errors='replace')
            if 'NATIVE_GATE RELAY READY' in text:
                return
            if self.process.poll() is not None:
                tail = ' | '.join(text.strip().splitlines()[-2:])[:300]
                raise RelayError(f'the relay ended with code {self.process.returncode}: {tail}')
            time.sleep(0.05)
        raise RelayError('the relay did not start listening')

    def admit(self, address):
        """A player's address may send to the relay (the relay reads --allow-file again when it changes)."""
        with self.lock:
            if address in self.allowed:
                return False
            self.allowed.add(address)
            if self.dropin:
                self.dropin.admit(address)
            else:
                with self.allow_file.open('a', encoding='ascii') as allow:
                    allow.write(address + '\n')
        return True

    def poll(self):
        """Follow the relay's join rows (drop-in games); True when the saver's lobby answers change."""
        return bool(self.dropin and self.dropin.poll())

    def over(self, now):
        """Why the game is over, or None while it runs: serve's three ends."""
        if self.process.poll() is not None:
            return f'the relay ended with code {self.process.returncode}'
        idle = serve.idle_seconds(self.status_file, self.seen, now)
        limit = serve.idle_limit(self.limits, self.seen[0], self.dropin, serve.players_alive(self.status_file))
        if idle > limit:
            return f'no step for {limit} s'
        if serve.session_done(self.status_file):
            if self.done_at is None:
                self.done_at = now
            elif now - self.done_at > DONE_GRACE_S:
                return 'the session is over'
        return None

    def step(self):
        try:
            return json.loads(self.status_file.read_text()).get('tick')
        except (OSError, ValueError, AttributeError):
            return None

    def stop(self):
        """End the relay and its join file service; the join files are deleted (the folder goes with the game)."""
        if self.process and self.process.poll() is None:
            # SIGTERM first: the relay then writes its full report (the checkpoints of a journaled game are light,
            # native_gate_relay.py REPORT_LIGHT_S), which keep_relay keeps as the game's G- folder.
            self.process.terminate()
            try:
                self.process.wait(RELAY_TERM_S)
            except subprocess.TimeoutExpired:
                self.process.kill()
                try:
                    self.process.wait(10)
                except subprocess.TimeoutExpired:
                    pass
        if self.output:
            self.output.close()
            self.output = None
        if self.dropin:
            self.dropin.close(keep=False)
            self.dropin = None

