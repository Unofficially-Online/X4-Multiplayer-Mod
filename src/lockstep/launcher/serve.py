"""x4ls serve: a server every player joins from X4's main menu (no host among the players, no invite code).

    python3 tools/x4ls.py serve --overlay DIR --server-file server.json [--bind 0.0.0.0]

Runs on a PC or server the players reach (Linux or Windows; it needs Python and this checkout, no X4). It holds the
kit's play overlay and server.json (tools/make_playtest_kit.py --server ADDRESS writes both into the kit):

- It listens for the players' launchers on TCP port + 1 (x4ls lobby --server-file, the page's Join). A launcher
  proves the kit's key by answering a nonce and names its kit; another build is refused with the reason.
- When as many players are there as the overlay has slots, the server picks the load second, starts the relay
  (tools/dev/native_gate_relay.py on UDP port, for those players' addresses only, with a token made from the key and a
  fresh salt) and tells every launcher. From here on it is the relay of x4ls play: every slot is a remote one.
- While the game runs, a joiner is told so. When the relay ends (the session's last tick, nobody left, or no step for
  --idle-end seconds), the server takes players for the next game.

Each game's files are in --runs/<time>-serve/: relay.log, native-barrier.json (the report), desync-status.json, and
players/<time>-playerK-<address>.zip, the run folder every launcher sends when its game is over (summary.json,
errors.log, the game's log; no saves). Logs of a launcher that never got into a game are in --runs/uploads/.
The players' launchers have no relay of their own, so the desync count of a game is here."""
import json
import re
import secrets
import subprocess
import threading
import time
from dataclasses import dataclass
from pathlib import Path

from . import lobby, priority, session


@dataclass
class ServeOptions:
    overlay: Path
    server_file: Path
    bind: str = '0.0.0.0'      # the address the lobby and the relay listen on
    load_wait: int = 45        # seconds from the last player's arrival to the common load
    stall_drop: float = 15
    idle_end: int = 420        # a game whose relay releases no step for this long is over (the load takes 2 to 3 minutes)
    idle_left: int = 60        # ... once it has stepped: every player has left (a join's pause may take up to 240 s)
    idle_alive: int = 240      # ... once it has stepped, while a player's launcher says its X4 lives: every PC is in one long step
    keep_joins: bool = False   # keep each game's join files in its folder (they are deleted when the game is over)
    # A join's pause for everyone must stay under the time a client waits for the relay (the gate stops with "relay
    # timeout" after that; vps4, 11 Nov: a pause of 127 s against a wait of 120 s ended player 1's session as the joiner
    # arrived). So the joiner catches up longer while the others play, and a join whose pause would still be too long
    # fails instead. 0: 25 s less than the wait this checkout gives its clients (session.client_tail), at most 170.
    join_max_pause: int = 0
    join_catchup: int = 120
    runs: Path = session.ROOT / '.local/runs'
    games: int = 0             # test: end after this many games (0: serve until stopped)


def idle_seconds(status_file, seen, now):
    """Seconds since the relay's step last moved; `seen` is [step, time of its change]."""
    try:
        step = json.loads(Path(status_file).read_text(encoding='utf-8')).get('tick')
    except (OSError, ValueError):
        step = None
    if step != seen[0]:
        seen[:] = step, now
    return now - seen[1]


def players_alive(status_file):
    """Whether a launcher says that its X4 lives (the relay's status 'alive'; an older relay writes none). A read that
    fails says nothing: on Windows one fails now and then beside the relay's write, and it must not end a living game (a
    file that is gone for good has no step either: idle_seconds then counts to idle_end)."""
    try:
        status = json.loads(Path(status_file).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return True
    return isinstance(status, dict) and bool(status.get('alive'))


def idle_limit(o, step, joins, alive=False):
    """How long a game may go without a step before it counts as over. Before its first step it is loading; after it,
    a game without steps has lost its players, unless a joiner is being brought in (the relay pauses everyone for that)
    or X4s live (alive): the relay drops nobody while every PC is in the same long step. Measured 24 Dec: 60.3 and
    65.5 s at step 34 of a busy save after a resync, and the lobby had ended the game at 60 s."""
    if not step or step <= 0:
        return o.idle_end
    if alive:
        return max(o.idle_left, o.idle_alive)
    joining = joins and any(state in ('requested', 'queued', 'saved', 'catching_up', 'handover') for state in joins.taken.values())
    return max(o.idle_left, 240) if joining else o.idle_left


def join_pause_limit(given=0):
    """The relay's --join-max-pause: `given`, or what the clients' wait for the relay allows."""
    if given:
        return given
    wait = re.search(r'native_gate_arm_timeout_ms = (\d+)', session.client_tail(0))
    return max(30, min(170, (int(wait.group(1)) if wait else 120000) // 1000 - 25))


def session_done(status_file):
    """True once the relay has released the session's last step. The relay goes on serving after that and does not
    end by itself (x4ls play ends it when its clients stopped), so the server ends the game on this."""
    try:
        return bool(json.loads(Path(status_file).read_text(encoding='utf-8')).get('done'))
    except (OSError, ValueError):
        return False


class RelayLog:
    """The relay's lines as it writes them: its log file, read on from where the last read ended."""
    def __init__(self, path):
        self.path, self.offset, self.tail = Path(path), 0, ''

    def lines(self):
        try:
            with self.path.open('r', encoding='utf-8', errors='replace') as f:
                f.seek(self.offset)
                data = f.read()
                self.offset = f.tell()
        except OSError:
            return []
        *rows, self.tail = (self.tail + data).split('\n')
        return rows


JOIN_ROW = re.compile(r'NATIVE_GATE JOIN slot=(\d+) (\w+)')
TAKEN = ('requested', 'queued', 'saved', 'catching_up', 'handover', 'joined')


FILES_QUIET_S = 180   # nothing of a join's files came for so long: they never will (a saver looks 90 s for its X4's, then packs them)


class DropIn:
    """One drop-in game's joins on the server: who may send to the relay, which open slots are taken, and the join files
    (a saver's launcher hands them over, joinfiles.FileService serves them to the joiner on the relay's port, TCP)."""
    def __init__(self, admissions, run_dir, token, bind, port, open_slots, addresses, log):
        from . import joinfiles
        self.admissions, self.run_dir, self.log = admissions, Path(run_dir), log
        self.allow_file, self.allowed = self.run_dir / 'allow.txt', {'127.0.0.1', *addresses}
        self.allow_file.write_text('', encoding='utf-8')
        (self.run_dir / 'join').mkdir(exist_ok=True)   # there from a start that broke off (master/relays.py)
        self.taken, self.asked, self.lock = {}, {}, threading.Lock()   # slot -> state; tick -> (slot, saver, package sha)
        self.waits = {}   # tick -> since when its files are waited for (give_up)
        self.relay_log = RelayLog(self.run_dir / 'relay.log')
        from .hotjoin import ReadyJoins
        self.ready = ReadyJoins()   # the relay's ready row names the joiner's package (not every saver's SAVED row)
        if self.admissions is not None:
            self.service = joinfiles.FileService(token, bind, port, slots=open_slots, listen=False)
            self.service.allow = self.allowed   # a live set: a late joiner's address is added when the server admits it
            self.admissions.join_files = self.service
        else:
            self.service = joinfiles.FileService(token, bind, port, slots=open_slots)
            self.service.allow = self.allowed
            self.service.start()

    def admit(self, address):
        """A late joiner may send to the relay and fetch the join files."""
        with self.lock:
            if address not in self.allowed:
                self.allowed.add(address)
                with self.allow_file.open('a', encoding='ascii') as f:
                    f.write(address + '\n')

    def poll(self):
        """Follow the relay: a ready join's files are asked from the saver the relay chose (hotjoin.ReadyJoins)."""
        for line in self.relay_log.lines():
            row = JOIN_ROW.match(line)
            if not row:
                continue
            slot, state = int(row.group(1)), row.group(2)
            if state in TAKEN:
                self.taken[slot] = state
            elif state == 'failed':
                self.taken.pop(slot, None)
            self.log(f'serve: relay: {line.strip()[:200]}')
            chosen = self.ready.line(line)
            if chosen:
                _slot, saver, tick, sha = chosen
                self.asked[tick] = (slot, saver, sha)
                player = self.admissions.players.get(saver)
                if not player:
                    self.log(f'serve: join slot {slot}: saver {saver} has no launcher connected; its files cannot be fetched')
                    self.tell(tick, 'saver_gone')
                    continue
                try:
                    lobby.send(player[0].sock, {'send_join': {'tick': tick, 'slot': slot}})
                except OSError as error:
                    self.log(f'serve: join slot {slot}: saver {saver} could not be asked ({error})')
                    self.tell(tick, 'saver_gone')
        self.give_up()

    def tell(self, tick, why):
        """The files of the join saved at `tick` will not come: its joiner hears why instead of waiting 13 minutes for them."""
        with self.lock:
            slot = self.asked.pop(tick, (0,))[0]
        self.service.refuse_join(tick, why)
        self.log(f'join slot {slot}: the files of j{tick} do not come, the joiner is told ({why})')

    def give_up(self):
        """The saver left, its X4 wrote no files or the server has no room for them: joins whose files are waited for while
        nothing comes (an upload grows in the join folder) end after FILES_QUIET_S; their ticks."""
        now = time.time()
        with self.lock:
            self.waits = {tick: self.waits.get(tick, now) for tick in self.asked}
            late = [tick for tick, since in self.waits.items() if now - since > FILES_QUIET_S]
        if not late:
            return []
        for path in (self.run_dir / 'join').iterdir():
            try:
                if now - path.stat().st_mtime <= FILES_QUIET_S:
                    return []
            except OSError:   # gone meanwhile
                pass
        for tick in late:
            self.tell(tick, 'no_files')
        return late

    def stored(self, path):
        """A join file arrived (an upload thread): once a tick's package and save are both here, verify and serve them.
        True when they were refused: nobody asks for them again."""
        from . import hotjoin, joinfiles
        tick = int(re.match(r'j(\d+)', path.name).group(1))
        package, save = path.with_name(f'j{tick}.x4join'), path.with_name(f'j{tick}.xml.gz')
        with self.lock:
            if tick not in self.asked or not (package.is_file() and save.is_file()):
                return
            slot, saver, sha = self.asked.pop(tick)
        join = hotjoin.join_tools()
        try:
            loaded = join.read_package(package.read_bytes())
            if loaded['sha'] != sha:
                raise ValueError(f'the package is {loaded["sha"][:16]}.., the relay announced {sha[:16]}..')
            self.service.offer(package.name, package, sha)
            size, _ = self.service.offer(save.name, save, loaded['header']['save_sha'])
            self.log(f'serve: join slot {slot}: serving j{tick} from saver {saver} ({(package.stat().st_size + size) >> 20} MB)')
        except Exception as error:   # noqa: BLE001 - whatever is wrong with them, the joiner waits for them and is told
            self.service.refuse_join(tick, joinfiles.refusal_word(error))
            self.log(f'serve: join slot {slot}: the saver\'s files are not served, the joiner is told ({error})'
                     + (f': {error.detail}' if getattr(error, 'detail', '') else ''))
            return True

    def close(self, keep=False):
        """The game is over: stop serving, and drop the join files (about 200 MB per join) unless they are to be kept."""
        if getattr(self.admissions, 'join_files', None) is self.service:
            self.admissions.join_files = None
        self.service.close()
        if not keep:
            for path in (self.run_dir / 'join').glob('j*.*'):
                path.unlink(missing_ok=True)


def run(o: ServeOptions, log=print):
    recipe = json.loads((Path(o.overlay) / 'play-recipe.json').read_text(encoding='utf-8'))
    clients = int(recipe['players'])
    open_slots = sorted(int(k) for k in recipe.get('open') or [])
    present = [k for k in range(1, clients + 1) if k not in open_slots]   # the slots of the common load
    _, port, key = lobby.read_server_file(o.server_file)
    lookahead, tick_hz, last = session.play_settings(o.overlay, clients)
    if not last or not lookahead:
        raise SystemExit('the overlay has no pilot window or no lookahead: build it with tools/build_play_overlay.py')
    kit = lobby.kit_id(o.overlay, recipe.get('snapshot_sha'))
    admissions = lobby.Host(o.bind, port, None, clients, kit, log, key=key)
    starts = []
    if open_slots:   # a drop-in game: the common load takes the slots that are not open, the others are joined while it runs
        from . import hotjoin
        admissions.slots = present
        starts = hotjoin.open_starts(recipe)
    log(f'serve: kit {kit[:12]}, {clients} players' + (f' ({len(present)} to start, open slots {open_slots})' if open_slots else '')
        + f', lobby on TCP {o.bind}:{port}, relay on UDP {o.bind}:{port}')
    played, games = 0, {}   # games: a game's id (the salt of its token) -> its folder
    live = {'salt': None, 'joins': None}
    host_sector = (recipe.get('session') or {}).get('player_sector')

    def status():
        """What a launcher's page shows before anyone clicks: is a game running, who is there, which starts are free."""
        joins = live['joins']
        taken = dict(joins.taken) if joins else {}
        tick = 0
        if joins:
            try:
                tick = int(json.loads((joins.run_dir / 'desync-status.json').read_text(encoding='utf-8')).get('tick') or 0)
            except (OSError, ValueError, TypeError):
                pass
        return {'running': live['salt'] is not None, 'clients': clients, 'here': len(admissions.players) + len(taken), 'tick': tick,
                'drop_in': bool(open_slots), 'joinable': bool(joins and admissions.players),   # the savers' launchers are connected
                'base': (recipe.get('session') or {}).get('base_start') or '',
                'starts': [{'slot': k, 'start': name, 'sector': sector or '', 'taken': k in taken,
                            'near': not own or not host_sector or sector == host_sector}   # a far start: another sector than the host's
                           for k, name, sector, own in starts]}

    def running(address):
        live['joins'].admit(address)
        return {'salt': live['salt'], 'port': port, 'starts': status()['starts']}

    admissions.status = status
    admissions.upload_dir = lambda game: (games[game] / 'players') if game in games else o.runs / 'uploads'
    try:
        while not o.games or played < o.games:
            while not admissions.poll():
                time.sleep(0.2)
            arm_at, salt = int(time.time()) + o.load_wait, secrets.token_hex(16)
            addresses = admissions.start(arm_at, salt, drop_in=bool(open_slots))
            run_dir = o.runs / time.strftime('%Y%m%d-%H%M%S-serve')
            run_dir.mkdir(parents=True)
            games[salt] = run_dir
            token = lobby.session_token(key, salt)
            play = session.Options(clients=clients, overlay=o.overlay, snapshot=Path('snapshot'),   # a snapshot session
                                   ticks=last + session.PLAY_TAIL_TICKS, tick_hz=tick_hz, lookahead=lookahead, play=True,
                                   stall_drop_ms=1000 * o.stall_drop, port=port,
                                   remote_slots=tuple(range(1, clients + 1)), bind=o.bind, allow_from=addresses,
                                   adaptive=session.adaptive_window(o.overlay, open_slots),
                                   # a test rig on one PC only (X4LS_NET_DELAY_MS set): a server takes no default delay
                                   net_delay_ms=session.explicit_net_delay_ms(),
                                   host_left_s=session.HOST_LEFT_S)   # the game ends with its host (0.26.3)
            command = session.relay_command(play, port, token, run_dir)
            joins = None
            if open_slots:
                joins = DropIn(admissions, run_dir, token, o.bind, port, open_slots, addresses, log)
                command += ['--allow-file', str(joins.allow_file),
                            *hotjoin.relay_join_args(open_slots, present, given=('--join-max-pause', '--join-catchup-limit'), observe=True),
                            '--join-max-pause', str(join_pause_limit(o.join_max_pause)), '--join-catchup-limit', str(o.join_catchup)]
            with (run_dir / 'relay.log').open('w', encoding='utf-8') as relay_log:
                priority.raise_own(log=log)   # priority.py: ahead of other programs on this PC
                relay = subprocess.Popen(command, cwd=session.ROOT, stdout=relay_log, stderr=subprocess.STDOUT,
                                         creationflags=priority.relay_flags())
                log(f'serve: game {played + 1}: players from {", ".join(addresses)}, loads at {arm_at}, relay pid {relay.pid}, {run_dir}')
                time.sleep(0.5)   # the start lines leave before the sockets close
                if joins:   # the players' launchers stay connected: they hand the join files over
                    live.update(salt=salt, joins=joins)
                    admissions.join_dir = lambda game: (run_dir / 'join') if game == salt else None
                    admissions.join_done, admissions.running = joins.stored, running
                else:
                    admissions.release()
                    admissions.busy = 'a game is running on the server; join again when it is over'
                seen, ended = [None, time.time()], 'the relay ended'
                try:
                    while relay.poll() is None:
                        admissions.poll()   # joiners are told that a game is running, or admitted to it
                        if joins:
                            joins.poll()
                        time.sleep(0.5 if not joins else 0.2)
                        status_now = run_dir / 'desync-status.json'
                        idle = idle_seconds(status_now, seen, time.time())
                        limit = idle_limit(o, seen[0], joins, players_alive(status_now))
                        if idle > limit:
                            ended = f'no step for {limit} s'
                            break
                        if session_done(run_dir / 'desync-status.json'):
                            ended = 'the session is over'
                            for _ in range(20):   # the launchers close their games and send their logs to this game's folder
                                admissions.poll()
                                time.sleep(0.5)
                            break
                finally:
                    if relay.poll() is None:
                        relay.kill()
                        relay.wait(10)
                    if joins:
                        joins.close(keep=o.keep_joins)
            live.update(salt=None, joins=None)
            admissions.busy = admissions.running = admissions.join_dir = admissions.join_done = None
            admissions.release()
            played += 1
            if relay.returncode and ended == 'the relay ended':   # it stopped by itself and not at the session's end: say why
                tail = (run_dir / 'relay.log').read_text(encoding='utf-8', errors='replace').strip().splitlines()[-3:]
                ended = f'the relay ended with code {relay.returncode}: ' + ' | '.join(tail)
            status_file = {}
            try:
                status_file = json.loads((run_dir / 'desync-status.json').read_text(encoding='utf-8'))
            except (OSError, ValueError):
                pass
            log(f'serve: game {played} over ({ended}): step {status_file.get("tick")}, desync {status_file.get("desync")}, '
                f'mismatches {status_file.get("mismatches")}')
    finally:
        admissions.close()
    return played
