"""Players' logs to the host (docs/NETPLAY.md "Players' logs on the host's PC"): when something goes wrong in a game,
and at each game's end, every player's launcher sends its record of it to the host's launcher, which keeps everyone's
side of one event in one folder of its game folder:

    <the host's game folder>/reports/<time>-<kind>[-step<T>|-player<K>]/slot<K>-<name>.zip

What a record is: the same zip a problem report to the developers holds (report.collect_desync at a desync: the census
records around the step and the X4 log's rows around it; report.collect at a stop, a crash, a failed start and the
game's end), made on the player's PC and scrubbed there (report.Scrubber: the Windows user name, the PC's name, public
addresses, Steam ids, e-mail addresses, tokens and the chat are taken out before anything leaves the PC). The game-end
record also holds the X4 log's gate rows (status, desync, stop, timing rows), xz-compressed. Never a save.

How it travels (direct and LAN games): the host's TCP lobby (the same port as the relay, netlan.GameHost), which every player
of such a game reached already. One upload per connection:
  player -> host  {"hostreport": {v, game, slot, round, kind, tick, name, size, sha256, nonce, mac}}\\n
  host -> player  {"ok": true} | {"ok": false, "why": ..., "code": ...}
  player -> host  the zip's bytes
  host -> player  {"ok": true, "stored": "<event>/<file>"} | {"ok": false, ...}
mac: HMAC-SHA256 of the other fields (sorted JSON) keyed with the session's relay token, which every player of the
game holds and which never crosses this link. The host names the folder and the file itself (nothing the sender says
becomes a path), takes only a whole zip with plain member names, at most UPLOAD_MAX bytes, at most PLAYER_MAX bytes of
one player in one game. After the game the host's lobby stays open for these uploads only (Inbox.linger) for LINGER_S
or until the host's next game opens its lobby. A game on the master's relay: the host's PC is not reachable from
outside (records go only to a host on the same LAN; the master stores none for the host yet).

Default on; the player's switch "Send problem data to the host" (report-settings.json 'host') turns it off. A record
is sent in the background at a low rate, never while a game loads; the game-end record only once the player's game is
over."""
from dataclasses import dataclass, field
import hashlib
import hmac
import json
import os
from pathlib import Path
import re
import secrets
import socket
import threading
import time
import zipfile

MIB = 1 << 20
PROTOCOL = 1
KINDS = ('desync', 'stop', 'crash', 'error', 'end')
PROBLEM_KINDS = ('desync', 'stop', 'crash', 'error')
UPLOAD_MAX = 64 * MIB            # one record (a game-end record: the report zip, at most 20 MB, and the X4 log's rows)
PLAYER_MAX = 256 * MIB           # one player's records of one game
MEMBERS_MAX = 4000               # files in one record's zip
UNPACKED_MAX = 2048 * MIB        # their size unpacked together (a zip bomb is refused)
GAMES_KEPT = 8                   # the inbox knows this many games (their tokens) at once
LINGER_S = 3600                  # after the game the host's lobby takes records this long
LINGER_STOP_WAIT_S = 2.0         # stop_linger waits this long for the lingering lobby's thread (it polls every 0.2 s)
# This process's state across lobby rounds (netlobby.run_once makes a new Flow and Inbox each round): the Inboxes with a
# lingering lobby (stop_lingers), and the joiners that knocked at an ended lobby (Inbox.knock; nethost.start_after_due)
PROCESS_LOCK = threading.Lock()
LINGERING = set()
KNOCKS = {}
NONCES_MAX = 4096
HELLO_TIMEOUT_S = 20
BODY_TIMEOUT_S = 60              # no byte for this long: the upload is given up
RATE_PROBLEM = 128 * 1024        # bytes a second: a problem record while the game runs
RATE_END = 512 * 1024            # ... a game-end record (the game is over)
CHUNK = 32 * 1024
CONNECT_TIMEOUT_S = 4
RETRY_S = (30, 60, 120, 300, 600)  # waits after a failed send (the last one repeats)
KEEP_S = 24 * 3600               # a record the host never took is dropped after this long
ROWS_MAX = 16 * MIB              # the X4 log's gate rows in a game-end record (xz), at most
# the host will never take it: dropped ('mac' is not final: the host's launcher may not know the game again yet)
FINAL_CODES = ('kind', 'size', 'zip', 'full', 'request')
HOST_LINE = ("When something goes wrong, and at each game's end, your game's logs for that moment go to this game's "
             "host (names and paths are taken out; never a save). Switch: Send problem data to the host.")
NAME_KEEP = re.compile(r'[^A-Za-z0-9_-]+')
EVENT_DIR = re.compile(r'\d{8}-\d{6}-(desync|stop|crash|error|end)(?:-step(\d+)|-player(\d+))?(?:-\d+)?')


class Refused(Exception):
    def __init__(self, code, why):
        super().__init__(why)
        self.code, self.why = code, why


def name_key(name, slot):
    """A file name's part for a player: its chat name's letters and digits, else 'player<K>'."""
    key = NAME_KEEP.sub('-', str(name or '')).strip('-')[:24]
    return key or f'player{int(slot)}'


def mac(token, fields):
    text = json.dumps({key: value for key, value in fields.items() if key != 'mac'}, sort_keys=True,
                      separators=(',', ':'))
    return hmac.new(str(token).encode('ascii', 'replace'), text.encode('utf-8'), hashlib.sha256).hexdigest()


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, 'rb') as source:
        for block in iter(lambda: source.read(MIB), b''):
            digest.update(block)
    return digest.hexdigest()


def event_name(kind, tick=None, slot=None, when=None):
    """The folder of an event: '<time>-desync-step16200', '<time>-stop-step900' / '<time>-stop-player2', '<time>-end'."""
    stamp = time.strftime('%Y%m%d-%H%M%S', time.localtime(when or time.time()))
    if isinstance(tick, int) and kind != 'end':
        return f'{stamp}-{kind}-step{tick}'
    if kind in ('stop', 'crash', 'error') and isinstance(slot, int):
        return f'{stamp}-{kind}-player{slot}'
    return f'{stamp}-{kind}'


def check_zip(path):
    """A record the host keeps: a whole zip, plain relative member names, not too many, not too large unpacked."""
    try:
        with zipfile.ZipFile(path) as archive:
            infos = archive.infolist()
            if len(infos) > MEMBERS_MAX:
                raise Refused('zip', 'too many files in the zip')
            total = 0
            for info in infos:
                name = info.filename
                parts = name.replace('\\', '/').split('/')
                if (not name or name.startswith(('/', '\\')) or ':' in name or '..' in parts
                        or any(ord(char) < 32 for char in name)):
                    raise Refused('zip', 'a file name in the zip is not a plain relative name')
                total += info.file_size
                if total > UNPACKED_MAX:
                    raise Refused('zip', 'the zip unpacks to too much')
            bad = archive.testzip()
            if bad is not None:
                raise Refused('zip', 'a file in the zip is damaged')
    except (zipfile.BadZipFile, OSError, ValueError, NotImplementedError, EOFError):
        raise Refused('zip', 'not a zip') from None


# ---- the host's side ----
@dataclass
class Game:
    """One game (one round) the inbox takes records of: its relay token and load second, where they go."""
    token: str
    arm_at: int
    game_id: str
    run_dir: object = None             # a Path, or a callable giving the host's game folder (None while not known)
    fallback: Path | None = None       # where records go while the game folder is not known
    names: dict = field(default_factory=dict)   # slot -> chat name (the host's lobby rows)
    used: dict = field(default_factory=dict)    # slot -> bytes stored
    events: dict = field(default_factory=dict)  # (kind, tick or player) -> folder name
    added: float = 0.0

    def folder(self):
        run = self.run_dir() if callable(self.run_dir) else self.run_dir
        if run:
            return Path(run) / 'reports'
        return Path(self.fallback)


class Inbox:
    """The host's records of its games (every player's, its own too). local: the launcher's .local folder (records of
    a game whose folder is not known yet go under local/reports/from-players/). on_arrival(row): a record was stored."""

    def __init__(self, local, log=print, on_arrival=None, clock=time.time):
        self.local = Path(local) if local is not None else None
        self.log = log
        self.on_arrival = on_arrival
        self.clock = clock
        self.lock = threading.Lock()
        self.games = []
        self.nonces = set()
        self.arrived = []
        self.lingering = None
        self.linger_stop = threading.Event()
        self.knocks = KNOCKS   # this process's, not this Inbox's: each lobby round has its own Flow and Inbox
        self.load()

    # a joiner of the round after a restart at the ended game's lobby (netlan.GameHost.knocked): on its way back
    def knock(self, key, now=None):
        with PROCESS_LOCK:
            self.knocks[str(key)] = time.monotonic() if now is None else now

    def knocked(self, keys, within, now=None):
        """The name keys of `keys` whose joiner knocked in the last `within` seconds (at any lobby of this process)."""
        now = time.monotonic() if now is None else now
        with PROCESS_LOCK:
            return {key for key in keys if key in self.knocks and now - self.knocks[key] <= within}

    # the games this PC hosted lately, kept on disk: a launcher started again (X4 restarted) still takes their records
    def registry(self):
        return self.local / 'reports' / 'host-games.json' if self.local is not None else None

    def load(self):
        path = self.registry()
        try:
            rows = json.loads(path.read_text(encoding='utf-8')) if path is not None else []
        except (OSError, ValueError):
            rows = []
        for row in rows if isinstance(rows, list) else ():
            try:
                if self.clock() - float(row['added']) > KEEP_S:
                    continue
                game = Game(token=str(row['token']), arm_at=int(row['arm_at']), game_id=str(row.get('game_id') or ''),
                            run_dir=Path(row['run_dir']) if row.get('run_dir') else None,
                            fallback=Path(row['fallback']), added=float(row['added']),
                            used={int(k): int(v) for k, v in (row.get('used') or {}).items()})
                game.events = {tuple(json.loads(key)): name for key, name in (row.get('events') or {}).items()}
            except (KeyError, TypeError, ValueError):
                continue
            self.games.append(game)
        self.games = self.games[-GAMES_KEPT:]

    def save(self):
        """(Under the lock.)"""
        path = self.registry()
        if path is None:
            return
        rows = []
        for game in self.games:
            run = game.run_dir() if callable(game.run_dir) else game.run_dir
            rows.append({'token': game.token, 'arm_at': game.arm_at, 'game_id': game.game_id,
                         'run_dir': str(run) if run else None, 'fallback': str(game.fallback), 'added': game.added,
                         'used': {str(k): v for k, v in game.used.items()},
                         'events': {json.dumps(list(key)): name for key, name in game.events.items()}})
        try:
            path.parent.mkdir(parents=True, exist_ok=True)
            write_json(path, rows)
        except OSError as error:
            self.log(f'host reports: {path.name} not written: {error}')

    def add_game(self, token, arm_at, game_id='', run_dir=None, names=None):
        """A game this PC hosts: its records are taken from now on (the newest GAMES_KEPT games)."""
        fallback = (self.local or Path('.')) / 'reports' / 'from-players' / f'{game_id or "lan"}-{int(arm_at or 0)}'
        game = Game(token=str(token or ''), arm_at=int(arm_at or 0), game_id=str(game_id or ''), run_dir=run_dir,
                    fallback=fallback, names=dict(names or {}), added=self.clock())
        with self.lock:
            self.games = [old for old in self.games if (old.token, old.arm_at) != (game.token, game.arm_at)]
            self.games.append(game)
            self.games = self.games[-GAMES_KEPT:]
            self.save()
        return game

    def set_run_dir(self, game, run_dir):
        """The host's game folder of `game`, known for good (its records go there from now on)."""
        with self.lock:
            game.run_dir = Path(run_dir)
            self.save()

    def find(self, hello):
        """The game whose token signs this hello (the round its load second names first, else the newest)."""
        with self.lock:
            games = list(self.games)
        signed = [game for game in games if game.token and hmac.compare_digest(str(hello.get('mac') or ''),
                                                                               mac(game.token, hello))]
        if not signed:
            return None
        same = [game for game in signed if game.arm_at == hello.get('round')]
        return (same or signed)[-1]

    def check(self, hello):
        """The game an upload's hello names, or Refused."""
        if not isinstance(hello, dict) or hello.get('v') != PROTOCOL:
            raise Refused('request', 'not a record upload of this release')
        game = self.find(hello)
        if game is None:
            raise Refused('mac', 'not a player of a game this PC hosts')
        slot, size, kind, tick = hello.get('slot'), hello.get('size'), hello.get('kind'), hello.get('tick')
        if type(slot) is not int or not 1 <= slot <= 64:
            raise Refused('request', 'not a slot')
        if kind not in KINDS:
            raise Refused('kind', 'not a kind of record')
        if tick is not None and (type(tick) is not int or tick < 0):
            raise Refused('request', 'not a step')
        if type(size) is not int or not 0 < size <= UPLOAD_MAX:
            raise Refused('size', f'a record may have at most {UPLOAD_MAX >> 20} MB')
        if not re.fullmatch(r'[0-9a-f]{64}', str(hello.get('sha256') or '')):
            raise Refused('request', 'no SHA-256')
        nonce = str(hello.get('nonce') or '')
        if not re.fullmatch(r'[0-9a-f]{16,64}', nonce):
            raise Refused('request', 'no nonce')
        with self.lock:
            if game.used.get(slot, 0) + size > PLAYER_MAX:
                raise Refused('full', f'this player sent {PLAYER_MAX >> 20} MB for this game already')
            if nonce in self.nonces:
                raise Refused('request', 'this upload was made already')
            if len(self.nonces) >= NONCES_MAX:
                self.nonces.clear()
            self.nonces.add(nonce)
        return game

    def receive(self, sock, hello, ip='', first=b''):
        """One upload on `sock` (its hello read already; `first`: bytes read past it): checked, received, stored or
        refused. Closes the socket. Returns the stored path or None."""
        part = None
        try:
            sock.settimeout(BODY_TIMEOUT_S)
            try:
                game = self.check(hello)
            except Refused as refused:
                send(sock, {'ok': False, 'code': refused.code, 'why': refused.why})
                self.log(f'host reports: refused {ip or "a player"}: {refused.why}')
                return None
            send(sock, {'ok': True})
            size = hello['size']
            staging = game.folder() / '.incoming'
            staging.mkdir(parents=True, exist_ok=True)
            part = staging / f'{secrets.token_hex(8)}.part'
            digest, got = hashlib.sha256(), 0
            with part.open('wb') as out:
                data = first[:size]
                while True:
                    if data:
                        out.write(data)
                        digest.update(data)
                        got += len(data)
                    if got >= size:
                        break
                    data = sock.recv(min(CHUNK * 2, size - got))
                    if not data:
                        raise OSError(f'the connection closed after {got} of {size} bytes')
            if digest.hexdigest() != hello['sha256']:
                raise Refused('request', 'the bytes are not the ones announced')
            check_zip(part)
            path = self.store(game, part, hello)
            part = None
            send(sock, {'ok': True, 'stored': f'{path.parent.name}/{path.name}'})
            return path
        except Refused as refused:
            self.log(f'host reports: a record from {ip or "a player"} refused: {refused.why}')
            try:
                send(sock, {'ok': False, 'code': refused.code, 'why': refused.why})
            except OSError:
                pass
            return None
        except OSError as error:
            self.log(f'host reports: a record from {ip or "a player"} not received: {error}')
            return None
        finally:
            if part is not None:
                part.unlink(missing_ok=True)
            try:
                sock.close()
            except OSError:
                pass

    def event_folder(self, game, kind, tick, slot):
        """(Under the lock.) The folder of this event in the game: the one an earlier record of it made, else a new one.
        A desync is one event for every player (its step); a stop, a crash or a failed start is its player's own (its
        step when known); the game's end is one event."""
        key = (kind, None if kind == 'end' else tick, None if kind in ('desync', 'end') else slot)
        if key not in game.events:
            base = game.folder()
            name = event_name(kind, tick, slot, self.clock())
            number = 1
            while (base / name).exists():
                number += 1
                name = f'{event_name(kind, tick, slot, self.clock())}-{number}'
            game.events[key] = name
        return game.folder() / game.events[key]

    def store(self, game, source, hello):
        """The record `source` (a checked zip) moved into its event's folder as slot<K>-<name>.zip; the page hears of
        it."""
        slot, kind, tick = hello['slot'], hello['kind'], hello.get('tick')
        name = name_key(hello.get('name') or game.names.get(slot), slot)
        size = Path(source).stat().st_size
        with self.lock:
            folder = self.event_folder(game, kind, tick, slot)
            folder.mkdir(parents=True, exist_ok=True)
            target = folder / f'slot{slot}-{name}.zip'
            number = 1
            while target.exists():
                number += 1
                target = folder / f'slot{slot}-{name}-{number}.zip'
            os.replace(source, target)
            game.used[slot] = game.used.get(slot, 0) + size
            row = {'slot': slot, 'name': str(hello.get('name') or game.names.get(slot) or '')[:40], 'kind': kind,
                   'tick': tick, 'bytes': size, 'event': folder.name, 'path': str(target), 'game': game.game_id,
                   'at': self.clock()}
            self.arrived.append(row)
            self.arrived = self.arrived[-200:]
            self.save()
        self.log(f'host reports: {kind} record of player {slot} stored: {folder.name}/{target.name} '
                 f'({size / MIB:.1f} MB)')
        if self.on_arrival is not None:
            try:
                self.on_arrival(row)
            except Exception as error:   # noqa: BLE001 - the page's line, never the record
                self.log(f'host reports: the page did not hear of it: {error}')
        return target

    def store_own(self, game, path, slot, kind, tick=None, name=''):
        """This PC's own record (the host plays too), moved into the same folder as the others'."""
        size = Path(path).stat().st_size
        with self.lock:
            if game.used.get(int(slot), 0) + size > PLAYER_MAX:
                self.log(f'host reports: own {kind} record left out ({PLAYER_MAX >> 20} MB of this game kept already)')
                Path(path).unlink(missing_ok=True)
                return None
        return self.store(game, path, {'slot': int(slot), 'kind': kind, 'tick': tick, 'name': name})

    def game_of(self, token, arm_at):
        with self.lock:
            for game in reversed(self.games):
                if game.token == token and (game.arm_at == arm_at or not arm_at):
                    return game
        return None

    def records(self, game_id='', since=0.0):
        """What arrived (rows) for a game (every game: ''), oldest first."""
        with self.lock:
            return [dict(row) for row in self.arrived if (not game_id or row['game'] == game_id) and row['at'] >= since]

    # after the game: the host's lobby keeps taking records
    def linger(self, lobby_host, seconds=LINGER_S):
        """The game is over: `lobby_host` (netlan.GameHost) takes record uploads only, for `seconds` or until
        stop_linger (the host's next lobby needs its port)."""
        self.stop_linger()
        lobby_host.reports_only = True
        lobby_host.release_players()
        stop = threading.Event()

        def run():
            deadline = time.monotonic() + seconds
            try:
                while not stop.is_set() and time.monotonic() < deadline:
                    try:
                        lobby_host.poll()
                    except Exception as error:   # noqa: BLE001 - the lobby closes; records then wait on the players' PCs
                        self.log(f'host reports: the lobby stopped taking records: {error}')
                        break
                    stop.wait(0.2)
            finally:
                lobby_host.close()
                with self.lock:
                    if self.lingering is lobby_host:
                        self.lingering = None
                with PROCESS_LOCK:
                    LINGERING.discard(self)
        thread = threading.Thread(target=run, name='host-reports-linger', daemon=True)
        with self.lock:
            self.lingering, self.linger_stop, self.linger_thread = lobby_host, stop, thread
        with PROCESS_LOCK:
            LINGERING.add(self)
        thread.start()

    def stop_linger(self):
        """The lingering lobby closed, its port free once this returns (its thread stopped first: no poll after it)."""
        with self.lock:
            lobby_host, stop, thread = self.lingering, self.linger_stop, getattr(self, 'linger_thread', None)
            self.lingering = None
        stop.set()
        if thread is not None and thread is not threading.current_thread():
            thread.join(LINGER_STOP_WAIT_S)
        if lobby_host is not None:
            lobby_host.close()
        with PROCESS_LOCK:
            LINGERING.discard(self)


def stop_lingers():
    """Every lingering lobby of this process closed (nethost.open_lobby: the next lobby takes the port). Each lobby round
    (netlobby.run_once) has its own Flow and Inbox, so the round after a restart cannot reach the round before's Inbox:
    resync-1, 11 Dec, live-27 L3b1: round 2 stopped only its own (none), the ended lobby kept listening beside the new
    one on the same port (SO_REUSEADDR on Windows lets both bind) and took every joiner's connection: 'the game is over'
    for good, the host started alone."""
    with PROCESS_LOCK:
        inboxes = list(LINGERING)
    for inbox in inboxes:
        inbox.stop_linger()
    return len(inboxes)


def send(sock, message):
    sock.sendall(json.dumps(message).encode() + b'\n')


def read_answer(sock, timeout):
    """One JSON line from the host, or None."""
    sock.settimeout(timeout)
    data = b''
    while not data.endswith(b'\n'):
        try:
            chunk = sock.recv(1)
        except socket.timeout:
            return None
        if not chunk or len(data) > 65536:
            return None
        data += chunk
    try:
        answer = json.loads(data)
    except ValueError:
        return None
    return answer if isinstance(answer, dict) else None


# ---- the player's side ----
@dataclass
class Target:
    """Where this PC's records of a game go: the host's lobby addresses ([(ip, tcp port)]) and what signs an upload;
    local: the Inbox of this PC when it hosts the game itself (no network then)."""
    addresses: tuple
    token: str
    arm_at: int
    game_id: str
    slot: int
    name: str = ''
    local: object = None

    def as_json(self):
        return {'addresses': [list(item) for item in self.addresses], 'token': self.token, 'arm_at': self.arm_at,
                'game_id': self.game_id, 'slot': self.slot, 'name': self.name}

    @classmethod
    def from_json(cls, data):
        return cls(addresses=tuple((str(ip), int(port)) for ip, port in data.get('addresses') or ()),
                   token=str(data.get('token') or ''), arm_at=int(data.get('arm_at') or 0),
                   game_id=str(data.get('game_id') or ''), slot=int(data.get('slot') or 0),
                   name=str(data.get('name') or ''))


def hello_for(target, kind, tick, size, sha):
    fields = {'v': PROTOCOL, 'game': target.game_id, 'slot': target.slot, 'round': target.arm_at, 'kind': kind,
              'tick': tick if isinstance(tick, int) else None, 'name': target.name[:40], 'size': size, 'sha256': sha,
              'nonce': secrets.token_hex(16)}
    fields['mac'] = mac(target.token, fields)
    return fields


def upload(target, path, kind, tick=None, rate=RATE_PROBLEM, may_go=lambda: True, connect=socket.create_connection,
           log=print):
    """One record to the host: the first of its addresses that answers. Returns the name the host stored it under.
    Raises Refused (the host will not take it; code) or OSError (not reached now: try again later)."""
    path = Path(path)
    size, sha = path.stat().st_size, sha256_file(path)
    hello = hello_for(target, kind, tick, size, sha)
    tried = []
    for address in target.addresses:
        try:
            sock = connect(tuple(address), timeout=CONNECT_TIMEOUT_S)
        except OSError as error:
            tried.append(f'{address[0]}:{address[1]}: {error}')
            continue
        with sock:
            sock.settimeout(HELLO_TIMEOUT_S)
            send(sock, {'hostreport': hello})
            answer = read_answer(sock, HELLO_TIMEOUT_S)
            if answer is None:
                raise OSError('the host did not answer')
            if not answer.get('ok'):
                raise Refused(str(answer.get('code') or 'request'), str(answer.get('why') or 'refused'))
            began, sent = time.monotonic(), 0
            with path.open('rb') as source:
                for block in iter(lambda: source.read(CHUNK), b''):
                    if not may_go():
                        raise OSError('paused (a game loads)')
                    sock.sendall(block)
                    sent += len(block)
                    ahead = sent / rate - (time.monotonic() - began) if rate else 0
                    if ahead > 0:
                        time.sleep(ahead)
            answer = read_answer(sock, BODY_TIMEOUT_S)
            if answer is None:
                raise OSError('the host did not confirm the record')
            if not answer.get('ok'):
                raise Refused(str(answer.get('code') or 'request'), str(answer.get('why') or 'refused'))
            return str(answer.get('stored') or '')
    raise OSError('the host was not reached: ' + '; '.join(tried[:4]))


class Outbox:
    """This PC's records waiting for the host: <local>/reports/to-host/<time>-<kind>-<n>.zip and its .json (the
    target, the event, the tries). send_due() sends what is due (the sender thread of netplay.Flow)."""

    def __init__(self, local, log=print, clock=time.time):
        self.folder = Path(local) / 'reports' / 'to-host'
        self.log = log
        self.clock = clock
        self.lock = threading.Lock()

    def add(self, target, zip_path, kind, tick=None, problem=True):
        """A record made (zip_path, moved into the outbox): queued for the host. Returns its path in the outbox."""
        from . import report
        self.folder.mkdir(parents=True, exist_ok=True)
        stamp = time.strftime('%Y%m%d-%H%M%S')
        path = self.folder / f'{stamp}-{kind}-{os.getpid()}-{secrets.token_hex(3)}.zip'
        os.replace(zip_path, path)
        entry = {'clean': report.CLEAN, 'target': target.as_json(), 'kind': kind, 'tick': tick if isinstance(tick, int) else None,
                 'problem': bool(problem), 'made': self.clock(), 'tries': 0, 'next_at': 0}
        write_json(path.with_suffix('.json'), entry)
        self.log(f'host reports: {kind} record queued for the host ({path.stat().st_size / MIB:.1f} MB)')
        return path

    def entries(self):
        from . import report
        out = []
        try:
            paths = sorted(self.folder.glob('*.zip'))
        except OSError:
            return out
        for path in paths:
            try:
                entry = json.loads(path.with_suffix('.json').read_text(encoding='utf-8'))
            except (OSError, ValueError):
                entry = None
            if isinstance(entry, dict) and not report.is_clean(entry):   # packed by an older launcher, which took less out
                drop(path)
                continue
            out.append((path, entry if isinstance(entry, dict) else None))
        return out

    def send_due(self, may_send=lambda problem: True, upload=upload, now=None):
        """Every record that is due: problem records first (they may go while a game runs, may_send(True)), game-end
        records once may_send(False) says so. Returns [(path name, stored name)]."""
        if not self.lock.acquire(blocking=False):
            return []
        sent = []
        try:
            now = now or self.clock()
            listed = self.entries()
            listed.sort(key=lambda item: (not (item[1] or {}).get('problem'), item[0].name))
            for path, entry in listed:
                if entry is None:
                    if now - path.stat().st_mtime > 120:
                        drop(path)
                    continue
                if now - float(entry.get('made') or 0) > KEEP_S:
                    self.log(f'host reports: {path.name} dropped (the host did not take it in a day)')
                    drop(path)
                    continue
                problem = bool(entry.get('problem'))
                if now < float(entry.get('next_at') or 0) or not may_send(problem):
                    continue
                target = Target.from_json(entry.get('target') or {})
                try:
                    stored = upload(target, path, entry['kind'], entry.get('tick'),
                                    rate=RATE_PROBLEM if problem else RATE_END, may_go=lambda: may_send(problem),
                                    log=self.log)
                except Refused as refused:
                    if refused.code in FINAL_CODES:
                        self.log(f'host reports: the host refused {path.name}: {refused.why}: dropped')
                        drop(path)
                        continue
                    self.retry(path, entry, refused.why, now)
                    continue
                except OSError as error:
                    self.retry(path, entry, str(error), now)
                    continue
                self.log(f'host reports: {entry["kind"]} record sent to the host ({stored})')
                drop(path)
                sent.append((path.name, stored))
        finally:
            self.lock.release()
        return sent

    def retry(self, path, entry, why, now):
        tries = int(entry.get('tries') or 0) + 1
        entry.update(tries=tries, next_at=now + RETRY_S[min(tries, len(RETRY_S)) - 1], why=str(why)[:160])
        write_json(path.with_suffix('.json'), entry)
        if tries in (1, 5) or tries % 20 == 0:
            self.log(f'host reports: {path.name} not sent ({str(why)[:120]}); tried {tries} time(s), again later')


def write_json(path, data):
    part = Path(path).with_name(Path(path).name + '.part')
    part.write_text(json.dumps(data, indent=1) + '\n', encoding='utf-8')
    os.replace(part, path)


def drop(path):
    for gone in (Path(path), Path(path).with_suffix('.json')):
        try:
            gone.unlink()
        except OSError:
            pass


# ---- what a record holds beyond a report's zip ----
def add_log_rows(zip_path, logs, scrubber, cap=ROWS_MAX, log=print):
    """The game-end record's X4 log extract: each log's gate rows (report.gate_row: status, desync, stop, timing rows),
    scrubbed and xz-compressed, appended to the zip as <name>.rows.xz (when even those pass `cap`: the status rows)."""
    from . import report
    with zipfile.ZipFile(zip_path, 'a', zipfile.ZIP_STORED) as archive:
        for name, path, start in logs:
            out = Path(zip_path).with_name(f'{Path(zip_path).stem}-{secrets.token_hex(3)}.rows.xz')
            try:
                end = Path(path).stat().st_size
                _full, rows = report._pack(Path(path), None, out, scrubber, start, end, cap, report.LOG_BLOCK,
                                           report.LOG_PAUSE_S)
                mode = 'rows'
                if rows.pop('cut'):
                    _full, rows = report._pack(Path(path), None, out, scrubber, start, end, cap, report.LOG_BLOCK,
                                               report.LOG_PAUSE_S, keep=report.status_row)
                    mode = 'status-cut' if rows.pop('cut') else 'status'
                arcname = name[:-len('.log')] + '.rows.log.xz' if name.endswith('.log') else name + '.rows.xz'
                archive.write(out, arcname)
                log(f'host reports: {name}: {rows["lines"]} gate rows ({mode}), {rows["bytes"] / MIB:.1f} MB')
            except OSError as error:
                log(f'host reports: the rows of {name} were not taken: {error}')
            finally:
                out.unlink(missing_ok=True)
