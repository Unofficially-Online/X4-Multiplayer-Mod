"""x4ls master: the HTTP API v1, the game registry, the echo and the relay pool in one process (docs/NETPLAY.md).

    python3 tools/x4ls.py master --bind 0.0.0.0 --http-port 47100 --echo-port 47101 --relay-ports 47200-47263 --data DIR

A public internet service, so every request is treated as hostile until it proves otherwise:
- ThreadingHTTPServer with caps on open connections (all, and per IP), a socket timeout, JSON bodies of at most
  64 KiB and file uploads capped per name; a token bucket per IP and one for the whole server on every request, and
  stricter ones on new games, joins, code lookups and probes.
- A game's `secret` and a player's `ticket` are 32 hex digits from `secrets`, compared with hmac.compare_digest, sent
  in the JSON body or the X-X4MP-Auth header, and never logged. The join code is not logged either (it admits to a
  private game).
- Nothing uploaded is executed: the files are stored and hashed (files.py), the recipe is read as data
  (relays.recipe_settings), a join package is checked by its reader before it is served.
- The probe connects only to the request's own source IP; the echo answers only the source, never with more bytes than
  it got.

Behind a reverse proxy (nginx with HTTPS, --http-bind 127.0.0.1 --trust-proxy): the client's IP is the last address of
X-Forwarded-For, taken only from connections of the proxy itself (127.0.0.1 or ::1), and that IP is the one every
decision uses (rate limits, caps, the probe target, LAN candidates, the relay's allow list). The echo and the relays
are UDP and never pass the proxy, so their address is --public-host.

The registry is in memory. The games that go on without the server (keep.py) are written as it stops and read at the
start; the files of all others in the data folder's games/ are deleted then."""
from dataclasses import dataclass, field
import hmac
import http.server
import ipaddress
import json
import math
import os
from pathlib import Path
import re
import secrets
import shutil
import socket
import threading
import time
from urllib.parse import parse_qs, urlsplit

from . import codes, files, games, keep, page, relays, reports, sites, turn as turn_mod, udp
from .limits import MasterLimits, RateLimiter, per_minute
from ..launcher import session

API_VERSION = 1
AUTH_HEADER = 'X-X4MP-Auth'
SHA_HEADER = 'X-X4MP-Sha256'
LOG_TOKEN_HEADER = 'X-X4MP-Log-Token'
LIST_MAX = 100                    # public games in one answer
PREFIX = re.compile(r'(?:/[A-Za-z0-9._~-]+)*')
LOOPBACK_PEERS = ('127.0.0.1', '::1', '::ffff:127.0.0.1')
PROBE_TARGET_FIELDS = ('ip', 'host', 'address', 'target')
JOINING_IDLE_MIN_S = 15.0         # a joiner before its ready that beats faster is gone after 3 missed beats, not sooner
DRAIN_S = 2.0                     # a refused request body is read this long at most (a graceful close, not a reset)
COMMON_HEADERS = {'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff', 'Referrer-Policy': 'no-referrer'}
PAGE_HEADERS = {'Content-Security-Policy': "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; "
                                           "form-action 'none'; frame-ancestors 'none'",
                'X-Frame-Options': 'DENY'}
JOIN_FILE_STATES = ('lobby', 'started')


@dataclass
class MasterOptions:
    bind: str = '0.0.0.0'          # the UDP side: the echo and the relays (and the relays' join files, TCP)
    http_port: int = 47100
    echo_port: int = 47101
    relay_ports: tuple = (47200, 47263)
    data: Path = session.ROOT / '.local/master'
    limits: MasterLimits = field(default_factory=MasterLimits)
    http_bind: str = ''            # the HTTP API's address (default: bind); 127.0.0.1 behind a reverse proxy
    public_host: str = ''          # the relays' IPv4 address players send to (default: the address a request reached)
    public_prefix: str = ''        # the HTML view's link prefix behind a proxy ('/x4mp')
    trust_proxy: bool = False      # take the client IP from X-Forwarded-For of connections from 127.0.0.1/::1
    relay_releases: tuple = ()     # the releases the relay pool serves (empty: any release)
    relay_sites: tuple = ()        # ((region, IPv4), ...): where relays may run (sites.py); empty: this machine, 'local'
    client_ip: object = None       # test hook: handler -> the client's public IP
    # docs/NETPLAY.md "The connection path": a game the probe does not reach runs on its host's relay when every joiner
    # reached the host over a virtual LAN (on by default; --no-vlan-path: the server's relay as before 16 Dec)
    vlan_path: bool = True
    turn_env: Path | None = None   # optional path to Cloudflare TURN env file (CF_TURN_KEY_ID / CF_TURN_API_TOKEN)
    turn_broker: object = None     # test hook: custom TurnBroker instance


def pings_of(value):
    """A request's measured round trips to the relay sites (sites.parse_pings); 400 when they are not that."""
    try:
        return sites.parse_pings(value)
    except ValueError as error:
        raise ApiError(400, 'bad_request', str(error)) from None


def load_second(players, now, limits):
    """The common load's UTC second of a game started now. Every player's ready (the host's: its start) said its X4
    shows the Multiplayer page (page: true, a launcher since 9 Dec): page_lead_s ahead, a whole second (the start
    reaches every player through its long poll, a direct game's joiners check in at the host, each page reads its
    state: a few seconds). Else, a player of an older launcher among them (its X4 may still be starting its page):
    load_wait_s after the last ready player, at least start_wait_s after now, as before."""
    players = list(players)
    if players and all(player.ready and player.page for player in players):
        return int(math.ceil(now + limits.page_lead_s))
    last_ready = max((player.ready_at for player in players), default=now)
    return int(max(now + limits.start_wait_s, last_ready + limits.load_wait_s))


class ApiError(Exception):
    """An answer {"ok": false, "error": code, "why": text} with an HTTP status."""
    def __init__(self, status, code, why):
        super().__init__(why)
        self.status = status
        self.code = code
        self.why = why


def normal_ip(text):
    """An address as one spelling: IPv4-mapped IPv6 as IPv4, everything else as ipaddress prints it."""
    address = ipaddress.ip_address(text.strip())
    if isinstance(address, ipaddress.IPv6Address) and address.ipv4_mapped:
        return str(address.ipv4_mapped)
    return str(address)


def is_loopback(text):
    try:
        return ipaddress.ip_address(text).is_loopback
    except ValueError:
        return text == 'localhost'


def check_options(options):
    """SystemExit for options the master cannot run with (before anything binds)."""
    first, last = options.relay_ports
    if not 1024 <= first <= last <= 65535:
        raise SystemExit('--relay-ports must be FIRST-LAST within 1024..65535')
    if not PREFIX.fullmatch(options.public_prefix):
        raise SystemExit('--public-prefix must be a path like /x4mp (letters, digits, . _ ~ -)')
    if options.public_host and not udp.is_ipv4(options.public_host):
        raise SystemExit('--public-host must be a dotted IPv4 address (the clients send their UDP there)')
    http_bind = options.http_bind or options.bind
    behind = options.trust_proxy or (is_loopback(http_bind) and not is_loopback(options.bind))
    if behind and not options.public_host:
        raise SystemExit('the HTTP side is behind a proxy or on loopback: --public-host must name the address players '
                         'send UDP to (the echo and the relays)')


class Master:
    """The server's state and its API. start() reads the games of the last stop (keep.py), binds and starts the threads;
    close() writes the games that go on without the server, ends the others and stops."""
    def __init__(self, options, log=print):
        check_options(options)
        self.options = options
        self.limits = options.limits
        self.log = log
        self.lock = threading.RLock()
        self.games = {}            # game id -> games.Game (ended games stay limits.ended_keep_s)
        self.codes = {}            # display code -> game id, live games only
        self.reserved = {}         # display code -> game id: an ended game's code kept for its restart (restart_keep_s)
        self.probes = {}           # ip -> {(udp_port, tcp_port): (reached, monotonic time)}
        self.trash = []            # folders whose deletion failed (Windows: a download still has a file open)
        self.budget = files.DataBudget(self.limits.data_bytes_max)
        limits = self.limits
        self.requests = RateLimiter(limits.requests_per_s, limits.requests_burst, limits.global_requests_per_s,
                                    limits.global_requests_burst)
        self.creates = per_minute(limits.creates_per_minute)
        self.joins = per_minute(limits.joins_per_minute)
        self.lookups = per_minute(limits.codes_per_minute)
        self.probe_rates = per_minute(limits.probes_per_minute, global_count=limits.global_probes_per_minute)
        self.report_rates = RateLimiter(limits.reports_per_hour / 3600.0, limits.reports_burst,
                                        limits.global_reports_per_hour / 3600.0, max(limits.reports_burst,
                                                                                     limits.global_reports_per_hour / 10))
        self.log_rates = RateLimiter(limits.log_parts_per_hour / 3600.0, limits.log_parts_burst,
                                     limits.global_log_parts_per_hour / 3600.0,
                                     max(limits.log_parts_burst, limits.global_log_parts_per_hour / 10))
        self.save_rates = RateLimiter(limits.save_parts_per_hour / 3600.0, limits.save_parts_burst,
                                      limits.global_save_parts_per_hour / 3600.0,
                                      max(limits.save_parts_burst, limits.global_save_parts_per_hour / 10))
        self.kept = None           # whether the file of the live games holds any (keep.py); None: not known yet
        self.keeping = threading.Lock()   # one write of it at a time (the sweeps' and the stop's)
        self.kept_members = set()  # keep.members of the last write
        self.not_kept = set()      # the games it had to leave out
        self.reports = None        # reports.ReportStore, made at start (data/reports survives restarts)
        self.turn_broker = (options.turn_broker if options.turn_broker is not None
                            else turn_mod.TurnBroker(env_file=options.turn_env, log=self.log))
        first, last = options.relay_ports
        self.pool = relays.RelayPool(first, last, options.bind, limits.relays_max)
        self.started_at = time.monotonic()
        self.stopping = threading.Event()
        self.http = None
        self.echo = None
        self.threads = []

    # ---- life cycle ----
    @property
    def games_dir(self):
        return Path(self.options.data) / 'games'

    @property
    def http_port(self):
        return self.http.server_address[1]

    @property
    def echo_port(self):
        return self.echo.port

    def start(self):
        self.games_dir.mkdir(parents=True, exist_ok=True)
        self.take_back()
        for folder in self.games_dir.iterdir():   # the files of every game that is not back
            game = self.games.get(folder.name)
            if game is None or game.state == 'ended':
                self.trash.append(folder)
        self.empty_trash()
        self.reports = reports.ReportStore(Path(self.options.data) / 'reports', self.limits.reports_bytes_max,
                                           log=self.log)
        self.echo = udp.EchoServer(self.options.bind, self.options.echo_port, self.limits, self.log).start()
        http_bind = self.options.http_bind or self.options.bind
        try:
            self.http = MasterHTTPServer((http_bind, self.options.http_port), self)
        except OSError:
            self.echo.close()
            raise
        serving = threading.Thread(target=self.http.serve_forever, kwargs={'poll_interval': 0.2}, name='master-http',
                                   daemon=True)
        sweeping = threading.Thread(target=self.housekeeping, name='master-sweep', daemon=True)
        self.threads = [serving, sweeping]
        for thread in self.threads:
            thread.start()
        first, last = self.options.relay_ports
        self.log(f'master: HTTP on {http_bind}:{self.http_port}' + (' (behind a proxy)' if self.options.trust_proxy else '')
                 + f', echo on UDP {self.options.bind}:{self.echo_port}, relays on {self.options.bind}:{first}-{last}, '
                 f'data {self.options.data}')
        return self

    def close(self):
        self.stopping.set()
        with self.lock:
            ending = [game for game in self.games.values() if game.state != 'ended' and not keep.goes_on(game)]
            for game in ending:
                game.restarting = True   # its relay ends here and now: its code waits for its Resync
            for game in self.games.values():
                game.changed.notify_all()
        self.keep_games()   # first of all: whatever hangs below, these are written
        for game in ending:
            self.finish(game, 'the master stops')
        if self.http:
            self.http.shutdown()
            self.http.server_close()
        if self.echo:
            self.echo.close()
        for thread in self.threads:
            thread.join(5)
        self.empty_trash()
        kept = self.keep_games()   # again: the last requests are answered, the ended ones have their codes
        with self.lock:
            going_on = sum(1 for game in self.games.values() if keep.goes_on(game) and game.game_id not in self.not_kept)
        self.log('master: stopped' + (f'; {going_on} games go on and are kept for the next start' if going_on and kept else '')
                 + (f'; {going_on} games go on and COULD NOT BE KEPT' if going_on and not kept else '')
                 + (f'; {len(ending)} games ended with their relays here, their codes wait' if ending else ''))

    # ---- the games over a restart (keep.py) ----
    def keep_games(self):
        """The games that go on without the server into their file. False when it could not be written (it is logged once,
        the server goes on); it never raises. A game that cannot be written is left out and logged once."""
        with self.keeping:
            now = time.monotonic()
            rows = []
            left_out = set()
            with self.lock:
                self.kept_members = keep.members(self.games.values())
                for game in self.games.values():
                    if keep.written(game):
                        try:
                            rows.append(keep.record(game, now))
                        except Exception as error:   # noqa: BLE001 - one odd game never keeps the others out of the file
                            left_out.add(game.game_id)
                            if game.game_id not in self.not_kept:
                                self.log(f'master: game {game.game_id} cannot be written ({error.__class__.__name__}): a restart forgets it')
                self.not_kept = left_out
                probes = keep.probe_rows(self.probes, now) if rows else []
            if not rows and self.kept is False:
                return True
            try:
                keep.write(self.options.data, rows, time.time(), probes)
            except Exception as error:   # noqa: BLE001 - neither the sweeps nor the stop end with it
                if self.kept != 'failed':
                    self.log(f'master: the live games could not be written ({error.__class__.__name__}): a restart forgets them')
                self.kept = 'failed'
                return False
            self.kept = bool(rows)
            return True

    def take_back(self):
        """The games of the last stop, before the first request is answered. Nothing in here ends the server."""
        found = keep.read(self.options.data, time.time(), self.limits.keep_games_s)
        if found is None:
            return
        rows, probes, age = found
        now = time.monotonic()
        left_out = 0
        with self.lock:
            self.probes = keep.probes_back(probes, now, age)
            for row in rows:
                try:
                    game = keep.restore(row, now, lambda: threading.Condition(self.lock), self.games_dir)
                    if game.game_id in self.games or game.code in self.codes or game.code in self.reserved:
                        raise ValueError('twice')
                except Exception:   # noqa: BLE001 - a game that cannot be read is one game less, never no server
                    left_out += 1
                    continue
                self.games[game.game_id] = game
                (self.reserved if game.state == 'ended' else self.codes)[game.code] = game.game_id
                self.budget.reserve(game.bytes_stored)
            live = len(self.codes)
        if rows:
            self.log(f'master: {live} games go on from before the restart ({age:.0f} s ago)'
                     + (f', {len(self.reserved)} codes wait for their Resync' if self.reserved else '')
                     + (f', {left_out} could not be read back' if left_out else ''))

    # ---- who asks ----
    def client_ip(self, handler):
        """The public IP of a request: the TCP peer, or behind a trusted proxy the address it appended last."""
        if self.options.client_ip:
            return self.options.client_ip(handler)
        peer = normal_ip(handler.client_address[0])
        if not (self.options.trust_proxy and peer in LOOPBACK_PEERS):
            return peer
        forwarded = handler.headers.get('X-Forwarded-For')
        if not forwarded:
            return peer   # a local process, not the proxy
        try:
            return normal_ip(forwarded.split(',')[-1])
        except ValueError:
            raise ApiError(400, 'bad_proxy', 'the proxy sent no client address') from None

    def credentials(self, handler, body=None, query=None):
        """The secret or ticket a request carries (32 hex digits): the X-X4MP-Auth header, which every endpoint takes
        and which wins when it is there (the package 2 client sends only the header); else the body's or the query's."""
        header = handler.headers.get(AUTH_HEADER, '').strip()
        if games.SECRET.fullmatch(header):
            return [header]
        given = []
        if body:
            given += [body.get('secret'), body.get('ticket')]
        if query:
            given += query.get('ticket', [])[:1]
        return [value for value in given if isinstance(value, str) and games.SECRET.fullmatch(value)]

    @staticmethod
    def matches(given, expected):
        """Whether one of `given` is `expected`, in constant time per value (no early exit either)."""
        found = False
        for value in given:
            if hmac.compare_digest(value.encode('ascii'), expected.encode('ascii')):
                found = True
        return found

    def find_player(self, game, given):
        """The player whose ticket is given (the game's secret stands for the host), or None."""
        found = None
        for player in game.players.values():
            if self.matches(given, player.ticket):
                found = player
        if found is None and self.matches(given, game.secret):
            found = game.players.get(game.host_slot)
        return found

    def saw(self, game, player, ip):
        """An authenticated request of `player` from `ip`: the player and its game are alive (any such request counts
        as a heartbeat), and the game's relay may hear from that address."""
        now = time.monotonic()
        player.seen = now
        player.ip = ip
        game.heartbeat = now
        relay = game.relay
        if relay and udp.is_ipv4(ip) and relay.admit(ip):
            self.log(f'master: game {game.game_id}: {ip} may send to the relay (slot {player.slot})')

    def game_or_404(self, game_id, ended_too=False):
        game = self.games.get(game_id) if games.GAME_ID.fullmatch(game_id or '') else None
        if game is None or (game.state == 'ended' and not ended_too):
            raise ApiError(404, 'not_found', 'no such game (it may have ended)')
        return game

    # ---- the endpoints ----
    def api_health(self, handler, route, query):
        with self.lock:
            live = sum(1 for game in self.games.values() if game.state != 'ended')
        return {'version': API_VERSION, 'games': live, 'relays': self.pool.running(),
                'uptime_s': int(time.monotonic() - self.started_at), 'echo_port': self.echo_port,
                'file_caps': files.session_caps(), 'game_bytes_max': self.limits.game_bytes_max,
                'lobby_first': 1,
                **({'lane_bytes': 1} if relays.lane_bytes() else {}),
                **({'sector_bytes': 1} if relays.sector_bytes() else {}),
                **({'turn': True} if self.turn_broker.enabled else {}),
                'relay_sites': [{'region': region, 'host': host, 'echo_port': self.echo_port}
                                for region, host, _ in self.relay_sites()]}

    def relay_sites(self):
        """[(region, host, local)]: the --relay-site list (local: this machine's --public-host), else this machine
        alone ('local', its --public-host or '' = the address the API was reached at)."""
        if not self.options.relay_sites:
            return [('local', self.options.public_host, True)]
        return [(region, host, host == self.options.public_host) for region, host in self.options.relay_sites]

    def choose_site(self, game):
        """(region, host or None) of a relay-mode game: the site nearest to its slowest player (sites.choose), of the sites
        this machine serves; a better site elsewhere is only logged (relays run on this machine)."""
        listed = self.relay_sites()
        with self.lock:
            pings = [player.pings for player in game.players.values()]
        best = sites.choose([region for region, _, _ in listed], pings)
        here = [(region, host) for region, host, local in listed if local]
        if not here:
            return 'local', None
        mine = sites.choose([region for region, _ in here], pings) or here[0][0]
        if best is not None and best != mine:
            self.log(f'master: game {game.game_id}: the nearest relay site is {best}; relays run on this machine: {mine}')
        return mine, dict(here)[mine] or None

    def release_query(self, query):
        values = query.get('release')
        if not values:
            return None
        if not games.RELEASE.fullmatch(values[0]):
            raise ApiError(400, 'bad_request', 'release: the release string of release.json')
        return values[0]

    def public_games(self, release):
        now = time.time()
        with self.lock:
            listed = [game for game in self.games.values() if game.public and game.state != 'ended']
            listed.sort(key=lambda game: game.created, reverse=True)
            return [games.summary(game, release, now) for game in listed[:LIST_MAX]]

    def api_list_games(self, handler, route, query):
        return {'games': self.public_games(self.release_query(query))}

    def api_create(self, handler, route, query):
        ip = handler.ip
        if not self.creates.allow(ip):
            raise ApiError(429, 'rate_limited', 'too many new games from your address; wait a minute')
        body = handler.read_json()
        fields = self.parse(games.parse_new_game, body)
        continues = self.parse(lambda body: games.parse_continues(body.get('continues')), body)
        host_pings = pings_of(body.get('pings') if isinstance(body, dict) else None)
        now = time.monotonic()
        with self.lock:
            kept = self.continued_code(continues)
            live = [game for game in self.games.values() if game.state != 'ended']
            if len(live) >= self.limits.games_max:
                raise ApiError(503, 'server_full', 'the server holds as many games as it can; try again later')
            if sum(1 for game in live if game.host_ip == ip) >= self.limits.games_per_ip:
                raise ApiError(429, 'too_many_games', f'your address hosts {self.limits.games_per_ip} games already')
            game_id = secrets.token_hex(8)
            while game_id in self.games:
                game_id = secrets.token_hex(8)
            code = kept or codes.new_code(self.codes.keys() | self.reserved.keys())
            self.reserved.pop(code, None)
            game = games.Game(game_id=game_id, code=code, secret=secrets.token_hex(16), host_ip=ip, created=time.time(),
                              heartbeat=now, changed=threading.Condition(self.lock), **fields)
            host = games.Player(slot=game.host_slot, ticket=secrets.token_hex(16), host=True, ip=ip, joined=time.time(),
                                seen=now, pings=host_pings, name=games.clean_player_name(body.get('host_name')))
            game.players[game.host_slot] = host
            self.games[game_id] = game
            self.codes[code] = game_id
        self.log(f'master: game {game_id} created by {ip}: {"public" if game.public else "private"}, '
                 f'{game.players_max} slots' + (f' (open {",".join(map(str, game.open_slots))})' if game.open_slots else '')
                 + f', want {game.want}, release {game.release}' + (f', start {game.gamestart}' if game.gamestart else '')
                 + (f', hosted as slot {game.host_slot}' if game.host_slot != 1 else '')
                 + (f', continues game {continues[0]} ({"its code" if kept else "a new code"})' if continues else ''))
        # rejoin: this master takes continues and POST .../resync (0.26.3, the launcher's restart after a desync)
        # file_caps (11 Dec): the session files' caps, so the host's launcher can pack its save or name the exact limit
        return {'game_id': game_id, 'code': code, 'secret': game.secret, 'host_ticket': host.ticket, 'slot': game.host_slot,
                'host_slot': game.host_slot, 'rejoin': 1, 'rejoin_slots': 1, 'lobby_first': 1,
                **({'turn': True} if self.turn_broker.enabled else {}),
                **({'token_address': True} if os.environ.get('X4MP_ADMIT_BY_TOKEN', '').strip() != '0' else {}),   # relay Strangers
                'file_caps': files.session_caps(), 'game_bytes_max': self.limits.game_bytes_max}

    def continued_code(self, continues):
        """(Under the lock.) The code a restarted game keeps (docs/NETPLAY.md "Restart after a desync (master)"): the
        code of the game it continues, live or ended (while it is still kept), when the secret is that game's and no
        other live game holds the code; else None (a new code). A wrong secret is refused (403)."""
        if continues is None:
            return None
        game_id, secret = continues
        old = self.games.get(game_id)
        if old is None:
            return None
        if not self.matches([secret], old.secret):
            raise ApiError(403, 'forbidden', 'continues: a game is continued with its secret')
        holder = self.games.get(self.codes.get(old.code, ''))
        if holder is not None and holder is not old and holder.state != 'ended':
            return None
        if self.reserved.get(old.code, game_id) != game_id:
            return None   # kept for another game's restart
        return old.code

    def api_lookup(self, handler, route, query):
        ip = handler.ip
        if not self.lookups.allow(ip):
            raise ApiError(429, 'rate_limited', 'too many code lookups from your address; wait a minute')
        code = codes.normalize_code(route['code'])
        if code is None:
            raise ApiError(400, 'bad_code', 'a join code is 8 letters and digits, like K7QX-3FNA')
        release = self.release_query(query)
        with self.lock:
            game = self.games.get(self.codes.get(code, ''))
            if game is None or game.state == 'ended':
                raise ApiError(404, 'not_found', 'no game has this code (it may have ended)')
            answer = games.summary(game, release, time.time())
            answer['public'] = game.public
            host = game.players.get(game.host_slot)
            host_ip = host.ip if host else game.host_ip
            if game.lan and ip == host_ip:   # the same site: no LAN address leaves it
                answer['lan'] = dict(game.lan)
        return answer

    def api_join(self, handler, route, query):
        ip = handler.ip
        if not self.joins.allow(ip):
            raise ApiError(429, 'rate_limited', 'too many joins from your address; wait a minute')
        body = handler.read_json()
        release = body.get('release')
        if not isinstance(release, str) or not games.RELEASE.fullmatch(release):
            raise ApiError(400, 'bad_request', 'release: the release string of release.json')
        given_code = body.get('code')
        self.read_relay(route['game'])
        with self.lock:
            game = self.game_or_404(route['game'])
            if not game.public:
                typed = codes.normalize_code(given_code) if isinstance(given_code, str) else None
                if typed is None or not hmac.compare_digest(typed, game.code):
                    raise ApiError(403, 'forbidden', 'a private game is joined with its code')
            if release != game.release:
                raise ApiError(409, 'incompatible', f'the game runs release {game.release}, you have {release}')
            why = games.build_refusal(game, body.get('x4'))
            if why:
                raise ApiError(409, 'incompatible', why)
            name_key = body.get('name_key')
            name_key = name_key if isinstance(name_key, str) and games.SECRET.fullmatch(name_key) else None
            launcher = body.get('launcher')
            launcher = launcher if isinstance(launcher, str) and games.SECRET.fullmatch(launcher) else ''
            beat_s = body.get('beat_s')
            beat_s = float(beat_s) if type(beat_s) in (int, float) and 1 <= beat_s <= 60 else 0.0
            want = body.get('slot')   # a player coming back into its own slot of a running join game (sync-4)
            want = want if games.is_int(want) and 1 <= want <= game.players_max else None
            fresh = body.get('fresh') is True
            raw_start = body.get('start')
            start_pick = ''
            if raw_start is not None and raw_start != '':
                if not isinstance(raw_start, str) or not games.GAMESTART.fullmatch(raw_start):
                    raise ApiError(400, 'bad_start', 'start: invalid gamestart id')
                allowed = set(game.allowed_starts)
                if not allowed and isinstance(game.manifest, dict) and isinstance(game.manifest.get('starts'), list):
                    allowed = {str(s) for s in game.manifest['starts'] if isinstance(s, str)}
                if allowed and raw_start not in allowed and raw_start != game.gamestart:
                    raise ApiError(400, 'bad_start', f'start {raw_start!r} is not available in this game')
                start_pick = raw_start
            retaken = self.retake(game, launcher)
            if fresh and name_key:
                # Rejoiner chose 'Start Fresh': release their old vacated/unoccupied slot ownership so they do not
                # reclaim their old ship (or if they recycle a slot, it is marked fresh for clean starter spawn).
                for old_s, old_k in list(game.slot_keys.items()):
                    if old_k == name_key and old_s not in game.players and old_s != game.host_slot:
                        game.slot_keys.pop(old_s, None)
            slot = game.free_slot(name_key, want=want, fresh=fresh)
            if slot is None:
                if game.state == 'started' and not game.open_slots and not game.rejoin_slots and not game.vacated_slots:
                    raise ApiError(409, 'started', 'the game has started and takes no more players')
                raise ApiError(409, 'full', 'every slot of the game is taken')
            now = time.monotonic()
            was_vacated = slot in game.vacated_slots
            reclaimed = bool(name_key and game.slot_keys.get(slot) == name_key and not fresh)
            recycled = bool(was_vacated and not reclaimed)
            player = games.Player(slot=slot, ticket=secrets.token_hex(16), host=False, ip=ip, joined=time.time(), seen=now,
                                  name=games.clean_player_name(body.get('name')), launcher=launcher, beat_s=beat_s,
                                  start=start_pick, fresh=fresh)
            game.players[slot] = player
            game.gone_slots.discard(slot)   # a join game's slot taken again (rejoin_slots/vacated): played from now on
            game.vacated_slots.pop(slot, None)
            if name_key:
                game.slot_keys[slot] = name_key
            elif recycled:
                game.slot_keys.pop(slot, None)
            game.touch()
            self.saw(game, player, ip)
            listed = {name: {'size': stored.size, 'sha256': stored.sha256} for name, stored in game.files.items()}
            state = game.state
            vlan = dict(game.vlan) if game.vlan and self.options.vlan_path else None
            session_pending = bool(game.session_pending)
            manifest = dict(game.manifest) if isinstance(game.manifest, dict) else None
        matched = (' (reclaimed slot)' if reclaimed else ' (recycled vacated slot)' if recycled else '')
        if retaken is not None:
            self.log(f'master: game {game.game_id}: slot {retaken} retaken by its own launcher (its earlier join, which '
                     'never finished, is dropped)')
        self.log(f'master: game {game.game_id}: {ip} joined slot {slot}{matched} ({state})')
        answer = {'ticket': player.ticket, 'slot': slot, 'files': listed}
        if state == 'lobby':
            answer['session_pending'] = session_pending
            if manifest is not None:
                answer['manifest'] = manifest
        if state == 'started':   # the game runs: this player joins it while it runs (an older launcher reads its open slots)
            answer['late'] = True
            if recycled:
                answer['recycled'] = True
        if start_pick:
            answer['start'] = start_pick
        if fresh:
            answer['fresh'] = True
        if vlan:   # the host's virtual-LAN addresses, to a ticket holder only (docs/NETPLAY.md "The connection path")
            answer['vlan'] = vlan
        return answer

    def api_upload(self, handler, route, query):
        name = route['name']
        cap = files.cap_for(name)
        if cap is None:
            raise ApiError(400, 'bad_name', 'the master stores session.json, session-save.xml.gz, play-recipe.json and '
                                            'the join files j<T>.x4join, j<T>.x4join.gz, j<T>.xml.gz')
        length = handler.body_length(required=True)
        if length > cap:
            raise ApiError(413, 'too_large', f'{name} may have at most {cap >> 20} MiB')
        expect_sha = handler.headers.get(SHA_HEADER, '').strip().lower()
        if not files.SHA256.fullmatch(expect_sha):
            raise ApiError(400, 'bad_sha256', f'the header {SHA_HEADER} must carry the SHA-256 of the bytes')
        given = self.credentials(handler)
        with self.lock:
            game = self.game_or_404(route['game'])
            folder, final_name = self.upload_target(game, name, given, expect_sha, handler.ip)
            if name in game.uploading:
                raise ApiError(409, 'busy', f'{name} is being uploaded already')
            self.check_game_room(game, name, length)
            if not self.budget.reserve(length):
                raise ApiError(503, 'server_full', 'the server has no room for more files now')
            game.uploading.add(name)
            game.uploading_bytes[name] = length
        try:
            path = files.receive(handler.rfile, length, folder, expect_sha, final_name)
            handler.body_left = 0
        except files.UploadError as error:
            handler.body_left = 0
            self.budget.release(length)
            with self.lock:
                game.uploading.discard(name)
                game.uploading_bytes.pop(name, None)
            raise ApiError(error.status, error.code, error.why) from None
        joined_file = self.store(game, name, path, length, expect_sha)
        if joined_file:
            game_relay = game.relay
            if game_relay and game_relay.dropin:
                if name.endswith('.x4join.gz'):
                    path = self.unpack_join(game, game_relay, path)
                # once a join's two files are here they are verified, then served: on a thread of its own, since reading
                # a 190 MB package takes about 20 s, longer than a client waits for its upload's answer (live, 23 Nov)
                threading.Thread(target=self.check_join, args=(game, game_relay, path), name='master-join-check',
                                 daemon=True).start()
            with self.lock:
                game.touch()   # the saver's send_join list may be shorter now
        return {'name': name, 'size': length, 'sha256': expect_sha}

    def check_game_room(self, game, name, length):
        """(Under the lock.) ApiError 413 game_full when `length` more bytes of `name` would take the game's files past
        MasterLimits.game_bytes_max (a file it replaces counts no longer; uploads under way count)."""
        replaced = game.files.get(name) or game.join_sizes.get(name)
        coming = sum(size for other, size in game.uploading_bytes.items() if other != name)
        if game.bytes_stored - (replaced.size if replaced else 0) + coming + length > self.limits.game_bytes_max:
            raise ApiError(413, 'game_full', f'the files of one game may have at most {self.limits.game_bytes_max >> 20} '
                                             'MiB together')

    def check_join(self, game, relay, path):
        """serve.DropIn.stored for one stored join file (its own thread); the lobbies hear when it is done."""
        try:
            if relay.dropin.stored(path):
                self.forget_join(game, files.join_tick(Path(path).name))
        except Exception as error:   # a thread's failure is logged, never lost
            self.log(f'master: game {game.game_id}: join file {Path(path).name} not checked: {type(error).__name__}: {error}')
        finally:
            with self.lock:
                game.touch()

    def forget_join(self, game, tick):
        """The files of a refused join are gone at once and their room is the game's again: its joiner is told to join again,
        and 250 MB a try would fill the game (game_bytes_max) after some tries."""
        with self.lock:
            stored = [game.join_sizes.pop(name) for name in list(game.join_sizes) if files.join_tick(name) == tick]
            size = sum(one.size for one in stored)
            game.bytes_stored -= size
        self.budget.release(size)
        for one in stored:
            self.delete_later(one.path)

    def upload_target(self, game, name, given, expect_sha, ip):
        """Where an upload of `name` goes and whether this request may make it; ApiError otherwise. A session file is the
        host's (the secret), before the start. A join file is the saver's: the relay must have asked a saver for that
        tick, and the request carries that saver's ticket (or the game's secret)."""
        tick = files.join_tick(name)
        if tick is None:
            if not self.matches(given, game.secret):
                raise ApiError(403, 'forbidden', 'the session files are uploaded with the game\'s secret')
            if game.state != 'lobby':
                raise ApiError(409, 'state', 'the session files are fixed once the game has started')
            return self.games_dir / game.game_id / 'files', None
        relay = game.relay
        if relay is None or relay.dropin is None:
            raise ApiError(409, 'state', 'this game takes no join files (a relay-mode game with open slots does)')
        pending = relay.dropin.pending()
        if tick not in pending:
            raise ApiError(409, 'not_asked', f'the relay has not asked for the join files of tick {tick}')
        _slot, saver, package_sha = pending[tick]
        player = self.find_player(game, given)
        if player is None or (player.slot != saver and not self.matches(given, game.secret)):
            raise ApiError(403, 'forbidden', f'the join files of tick {tick} are uploaded by the saver (slot {saver})')
        if name.endswith('.x4join') and expect_sha != package_sha:
            raise ApiError(400, 'bad_sha256', 'this is not the package the relay announced')
        self.saw(game, player, ip)
        return relay.dropin.run_dir / 'join', name

    def unpack_join(self, game, relay, path):
        """A saver's compressed package (j<T>.x4join.gz, about a sixth of the raw one): unpacked beside it as
        j<T>.x4join (counted like an upload), checked against the package the relay announced, and offered to the
        joiner compressed (joinfiles.fetch_package takes it first). Returns the raw package's path; ApiError when the
        bytes are not that package (the saver then sends the raw one)."""
        tick = files.join_tick(path.name)
        asked = relay.dropin.pending().get(tick)
        if asked is None:
            raise ApiError(409, 'not_asked', f'the relay no longer waits for the join files of tick {tick}')
        raw = path.with_name(f'j{tick}.x4join')
        try:
            size, sha = files.gunzip(path, raw, files.JOIN_FILE_MAX)
        except files.UploadError as error:
            raise ApiError(error.status, error.code, error.why) from None
        if sha != asked[2]:
            raw.unlink(missing_ok=True)
            raise ApiError(400, 'bad_sha256', 'the unpacked package is not the one the relay announced')
        try:
            with self.lock:
                self.check_game_room(game, raw.name, size)
        except ApiError:
            raw.unlink(missing_ok=True)
            raise
        if not self.budget.reserve(size):
            raw.unlink(missing_ok=True)
            raise ApiError(503, 'server_full', 'the server has no room for the unpacked package now')
        self.store(game, raw.name, raw, size, sha)
        relay.dropin.offer_packed(path)
        return raw

    @staticmethod
    def take_ready_back(game):
        """The session is new: every joiner fetches it and says ready again (lock held). A joiner that was ready may have
        been silent for 25 s by right (its lobby question, its beat); the short limit of idle_limit counts from here,
        else one of those is gone before its next word (25 Dec, read in the code)."""
        now = time.monotonic()
        for member in game.players.values():
            if not member.host:
                if member.ready:
                    member.seen = now
                member.ready = member.page = False
        game.touch()

    def store(self, game, name, path, size, sha):
        """A finished upload: keep it in the game (True for a join file), or drop it when the game ended meanwhile."""
        join_file = files.join_tick(name) is not None
        replaced = None
        remade = False
        pending_ready = False
        with self.lock:
            game.uploading.discard(name)
            game.uploading_bytes.pop(name, None)
            alive = self.games.get(game.game_id) is game and game.state != 'ended'
            if alive:
                kept = game.join_sizes if join_file else game.files
                previous = kept.get(name)
                kept[name] = games.StoredFile(path=path, size=size, sha256=sha)
                if previous:
                    self.budget.release(previous.size)
                    if not join_file:
                        replaced = previous.path   # a join file is replaced in place, under its own name
                if not join_file and game.state == 'lobby':
                    if previous and previous.sha256 != sha:
                        # the host made the session again before the start (the players' own custom starts, 17 Dec): every
                        # joiner fetches it again (the lobby answer's 'files') and says ready again with it
                        remade = True
                        if name == 'session-save.xml.gz':
                            game.session_sha256 = sha
                        self.take_ready_back(game)
                    elif game.session_pending and all(req in game.files for req in files.SESSION_FILES):
                        # lobby-first (Option B): all 3 session files are now stored; flip session_pending to False,
                        # unready joiners so they fetch and confirm readiness on the built session, and wake long polls
                        pending_ready = True
                        game.session_pending = False
                        game.session_sha256 = game.files['session-save.xml.gz'].sha256
                        self.take_ready_back(game)
                session_bytes = sum(stored.size for stored in game.files.values())
                join_bytes = sum(stored.size for stored in game.join_sizes.values())
                game.bytes_stored = session_bytes + join_bytes
        if not alive:
            self.budget.release(size)
            Path(path).unlink(missing_ok=True)
            raise ApiError(404, 'not_found', 'the game ended during the upload')
        if replaced:
            self.delete_later(replaced)
        self.log(f'master: game {game.game_id}: {name} stored ({size >> 10} KiB)'
                 + ('; the host made the session again: every joiner is unready until it has it' if remade else
                    '; the host uploaded the pending session: every joiner is unready until it has it' if pending_ready else ''))
        return join_file

    def api_download(self, handler, route, query):
        name = route['name']
        given = self.credentials(handler)
        with self.lock:
            game = self.game_or_404(route['game'])
            player = self.find_player(game, given)
            if player is None:
                raise ApiError(403, 'forbidden', 'a file is downloaded with a ticket of the game')
            self.saw(game, player, handler.ip)
            found = self.downloadable(game, name)
        if found is None:
            raise ApiError(404, 'not_found', f'{name} is not offered (not uploaded, or not verified yet)')
        path, size, sha = found
        try:
            wanted = files.parse_range(handler.headers.get('Range'), size)
        except ValueError:
            raise ApiError(416, 'bad_range', f'the file has {size} bytes') from None
        try:
            source = open(path, 'rb')
        except OSError:
            raise ApiError(404, 'not_found', f'{name} is gone') from None
        with source:
            handler.send_file(source, size, sha, wanted)
        return None

    def downloadable(self, game, name):
        """(path, size, sha) of a file a player may fetch: a session file, or a join file once it was verified."""
        stored = game.files.get(name)
        if stored is not None:
            return stored.path, stored.size, stored.sha256
        relay = game.relay
        if files.join_tick(name) is not None and relay and relay.dropin:
            with relay.dropin.service.lock:
                offered = relay.dropin.service.offered.get(name)
            if offered:
                return offered
        return None

    def api_lobby(self, handler, route, query):
        given = self.credentials(handler, query=query)
        since = self.int_query(query, 'since', 0)
        wait = min(self.limits.lobby_wait_s, self.int_query(query, 'wait', int(self.limits.lobby_wait_s)))
        deadline = time.monotonic() + max(0, wait)
        with self.lock:
            game = self.game_or_404(route['game'], ended_too=True)
            player = self.find_player(game, given)
            if player is None and any(self.matches(given, ticket) for ticket in game.removed):
                raise ApiError(403, 'removed', 'the host removed you from this game')
            if player is None:
                raise ApiError(403, 'forbidden', 'the lobby is read with a ticket of the game')
            self.saw(game, player, handler.ip)
            while game.stamp <= since and game.state != 'ended' and not self.stopping.is_set():
                left = deadline - time.monotonic()
                if left <= 0:
                    break
                game.changed.wait(left)
            if game.players.get(player.slot) is not player:
                raise ApiError(403, 'forbidden', 'you are no longer in this game')
            relay = game.relay
            pending = relay.dropin.pending() if relay and relay.dropin else None
            answer = games.lobby_answer(game, player, pending)
        # Problem reports (docs/NETPLAY.md): which players of this game sent one, and the relay's first desync (a
        # relay-mode game: only the master's relay sees the digests), so that every player's page can offer Send report.
        sent = self.reports.recent(game.game_id) if self.reports else []
        if sent:
            answer['reports'] = sent
        desync = relay_desync(relay)
        if desync:
            answer['desync'] = desync
        return answer

    @staticmethod
    def int_query(query, key, default):
        values = query.get(key)
        if not values:
            return default
        if not values[0].isdigit() or len(values[0]) > 12:
            raise ApiError(400, 'bad_request', f'{key}: a whole number')
        return int(values[0])

    def api_ready(self, handler, route, query):
        body = handler.read_json(extra=games.CARD_MAX_BYTES)
        ready = body.get('ready', True)
        if not isinstance(ready, bool):
            raise ApiError(400, 'bad_request', 'ready: true or false')
        card = self.parse(lambda body: games.card_of(body.get('card')), body) if 'card' in body else False
        with self.lock:
            game = self.game_or_404(route['game'])
            player = self.find_player(game, self.credentials(handler, body))
            if player is None:
                raise ApiError(403, 'forbidden', 'ready is said with a ticket of the game')
            self.saw(game, player, handler.ip)
            if 'pings' in body:
                player.pings = pings_of(body.get('pings'))
            player.ready = ready
            player.ready_at = time.time()
            player.page = ready and body.get('page') is True   # a launcher since 9 Dec: its X4 shows the page
            if card is not False:   # a ready without the field (an older launcher, an unready) keeps the last card
                if game.state != 'lobby' and card != player.card:
                    raise ApiError(409, 'state', 'a custom start card is chosen before the start')
                player.card = card
            game.touch()
            starts = self.auto_start_due(game)
        if starts:
            relay_host = self.relay_host(handler)
            threading.Thread(target=self.auto_start, args=(game, relay_host), name='master-autostart', daemon=True).start()
        return {}

    def auto_start_due(self, game):
        """Every slot is taken and every player of the common load is ready: the game starts without the host's click.
        Only for a host of an older release: one that says host_starts (1 Dec) starts it with its Start."""
        if game.state != 'lobby' or game.starting or game.host_starts or game.session_pending:
            return False
        if len(game.players) < game.players_max:
            return False
        return all(game.players[slot].ready for slot in game.present_slots)

    def auto_start(self, game, relay_host):
        try:
            with self.lock:
                if not self.auto_start_due(game):
                    return
                host = game.players.get(game.host_slot)
                mode = self.decide(game, host.ip if host else game.host_ip)
                game.starting = True
            self.begin(game, mode, relay_host)
        except ApiError as error:
            self.log(f'master: game {game.game_id}: no start when every slot was ready ({error.code}: {error.why})')
        except Exception as error:
            with self.lock:
                game.starting = False
            self.log(f'master: game {game.game_id}: the automatic start failed ({error.__class__.__name__})')

    def api_turn(self, handler, route, query):
        """POST /api/v1/games/<id>/turn: mint short-lived Cloudflare TURN credentials for the host (secret only)."""
        body = handler.read_json()
        given = self.credentials(handler, body)
        with self.lock:
            game = self.game_or_404(route['game'])
            if not self.matches(given, game.secret):
                raise ApiError(403, 'forbidden', 'TURN credentials require the game\'s secret')
            if not self.turn_broker.enabled:
                raise ApiError(503, 'turn_unavailable', 'TURN is not enabled on this server')
            host = game.players.get(game.host_slot)
            if host is not None:
                self.saw(game, host, handler.ip)
            game_id = game.game_id
            peers = sorted({p.ip for p in game.players.values() if not p.host and udp.is_ipv4(p.ip)})
        try:
            creds = self.turn_broker.mint(game_id)
        except turn_mod.TurnError as error:
            self.log(f'master: game {game_id}: TURN credential mint failed ({error})')
            raise ApiError(503, 'turn_failed', str(error)) from None
        return {'turn': creds, 'peers': peers}

    def api_start(self, handler, route, query):
        body = handler.read_json()
        given = self.credentials(handler, body)
        with self.lock:
            game = self.game_or_404(route['game'])
            if not self.matches(given, game.secret):
                raise ApiError(403, 'forbidden', 'the game is started with its secret')
            if game.state != 'lobby' or game.starting:
                raise ApiError(409, 'state', 'the game has started already')
            host = game.players.get(game.host_slot)
            if host is None:
                raise ApiError(409, 'state', 'the host has left the game')
            if game.session_pending or (game.manifest is not None and not all(req in game.files for req in files.SESSION_FILES)):
                raise ApiError(409, 'not_ready', 'the host has not uploaded the session yet')
            self.saw(game, host, handler.ip)
            if not host.ready:
                host.ready = True   # the host's click says it is ready
                host.ready_at = time.time()
            if body.get('page') is True:   # the host's X4 shows the page (a launcher since 9 Dec)
                host.page = True
            # Seamless hot-join: a host starting a lobby with unfilled slots may promote them to dormant open_slots at
            # Start time (never slot 1 or an already-occupied slot). Cleanly backward-compatible when omitted.
            start_open = body.get('open_slots')
            if start_open is not None:
                if not (isinstance(start_open, list)
                        and all(type(s) is int and 2 <= s <= game.players_max and s != game.host_slot
                                and s not in game.players for s in start_open)
                        and len(set(start_open)) == len(start_open)):
                    raise ApiError(400, 'bad_request', 'open_slots: unoccupied slots 2..players_max')
                if start_open and game.host_slot != 1:
                    raise ApiError(400, 'bad_request', 'open_slots: a game with drop-in slots is hosted as slot 1')
                if start_open:
                    game.open_slots = tuple(sorted(set(game.open_slots) | set(start_open)))
            # A continued game may start without some saved players (stand_in: slots nobody joined): its relay stands in for
            # them from tick 0, the host's own in a direct game, this server's in relay mode (7 Dec: the relay's adaptive
            # window stands in too); those slots are given out no more.
            stand_in = body.get('stand_in') or []
            if not (isinstance(stand_in, list) and all(type(s) is int and s in game.present_slots and s != game.host_slot
                                                       and s not in game.players for s in stand_in)):
                raise ApiError(400, 'bad_request', 'stand_in: slots of the common load that nobody has joined')
            missing = [slot for slot in game.present_slots
                       if slot not in stand_in and not (slot in game.players and game.players[slot].ready)]
            if missing:
                raise ApiError(409, 'not_ready', 'every slot of the common load needs a ready player; not ready: slot '
                                                 + ', '.join(map(str, missing)))
            # the reach keys the host's lobby took check-ins with before the start (a host since 16 Dec; else none)
            reached = games.parse_reached(body.get('reached'))
            turn_ep = self.parse(games.parse_turn, body.get('turn'))
            mode = self.decide(game, handler.ip, reached, turn=turn_ep)
            if stand_in and mode != 'direct' and game.open_slots:
                raise ApiError(409, 'stand_in', "a game with drop-in slots and without some of its players needs a direct start "
                                                "(the server's drop-in relay cannot stand in for them)")
            game.gone_slots |= set(stand_in)
            game.stand_in = tuple(sorted(stand_in))
            game.starting = True
        start = self.begin(game, mode, self.relay_host(handler), turn=turn_ep)
        return {'mode': start['mode'], 'load_at': start['load_at'], **({'path': start['path']} if start.get('path') else {})}

    def relay_host(self, handler):
        """The address players send to a master relay: --public-host, else the address this request reached."""
        if self.options.public_host:
            return self.options.public_host
        return normal_ip(handler.connection.getsockname()[0])

    def probe_passed(self, ip, ports):
        record = self.probes.get(ip, {}).get((ports['udp_port'], ports['tcp_port']))
        if not record:
            return False
        reached, when = record
        return reached and time.monotonic() - when <= self.limits.probe_valid_s

    def decide(self, game, host_ip, reached=(), turn=None):
        """direct or relay (docs/NETPLAY.md, "Starting a game" and "The connection path"); ApiError when the game can have
        neither. Sets game.path: 'vlan' for a direct game over virtual LAN, or 'turn' for a host-local relay bridged
        through Cloudflare Realtime TURN (zero master relay ports used)."""
        game.path = ''
        direct_ok = bool(game.direct) and self.probe_passed(host_ip, game.direct)
        if game.want == 'direct' and not direct_ok:
            raise ApiError(409, 'unreachable', 'the server\'s probe did not reach your direct ports (or is older than an '
                                               'hour): probe again, or host with want relay')
        if game.want != 'relay' and direct_ok:
            return 'direct'
        if game.want == 'auto' and self.vlan_reached(game, reached):
            game.path = 'vlan'
            return 'direct'
        if turn and self.turn_broker.enabled and not game.open_slots:
            game.path = 'turn'
            return 'relay'
        if self.options.relay_releases and game.release not in self.options.relay_releases:
            raise ApiError(409, 'incompatible', 'the server\'s relay runs release ' + ', '.join(self.options.relay_releases)
                                                + f', the game {game.release}: host with reachable direct ports instead')
        return 'relay'

    def vlan_reached(self, game, reached):
        """Every joined player but the host proved before the start that it reaches the host's lobby over one of its
        virtual-LAN addresses: its check-in there carried its own reach key (games.reach_key of its ticket), which the
        host's start reports. One player without that proof (an older launcher, a PC off the virtual LAN): False, and the
        game runs on this server's relay for everyone (one relay per game)."""
        if not (self.options.vlan_path and game.vlan and reached):
            return False
        joiners = [player for player in game.players.values() if not player.host]
        return bool(joiners) and all(games.reach_key(player.ticket) in reached for player in joiners)

    def begin(self, game, mode, relay_host, turn=None):
        """Start a decided game: a relay of the pool for relay mode (or Cloudflare TURN when game.path == 'turn'),
        the start record for everyone, the load second."""
        token = secrets.token_hex(16)
        relay = None
        try:
            if mode == 'relay' and game.path == 'turn' and turn:
                relay_info = {'host': turn['host'], 'port': turn['port'], 'token': token, 'region': 'turn'}
                if game.adaptive:
                    relay_info['adaptive'] = True
            elif mode == 'relay':
                region, site_host = self.choose_site(game)
                relay_host = site_host or relay_host
                if not udp.is_ipv4(relay_host):
                    raise ApiError(503, 'no_public_host', 'the server does not know its IPv4 address (--public-host)')
                relay = self.start_relay(game, token, region)
                relay_info = {'host': relay_host, 'port': relay.port, 'token': token, 'region': region}
                if relays.lane_bytes():
                    relay_info['lane_bytes'] = True
                if relays.sector_bytes():
                    relay_info['sector_bytes'] = True
                if relay.settings.adaptive:
                    relay_info['adaptive'] = True   # the players' configs take the adaptive window (netplay.start_adaptive)
                elif relay.settings.measured:
                    relay_info['lookahead'] = relay.settings.lookahead   # a drop-in game's fixed window (start.window)
            else:
                with self.lock:
                    host = game.players.get(game.host_slot)
                    ports = game.direct or game.vlan   # a virtual-LAN game registered no direct ports (the probe failed)
                    relay_info = {'host': host.ip if host else game.host_ip, 'port': ports['udp_port'], 'token': token}
        except BaseException:   # whatever it was, SystemExit of a launcher's part too: the host may press Start again
            with self.lock:
                game.starting = False
            raise
        with self.lock:
            game.starting = False
            stopping = self.stopping.is_set()   # what starts now would be in no file: the lobby is, Start works again there
            if self.games.get(game.game_id) is not game or game.state != 'lobby' or stopping:
                alive = False
            else:
                alive = True
                now = time.time()
                load_at = load_second(game.players.values(), now, self.limits)
                game.start = {'load_at': load_at, 'relay': relay_info, 'mode': mode}
                if game.path and (mode == 'direct' or game.path == 'turn'):
                    game.start['path'] = game.path
                game.state = 'started'
                game.mode = mode
                game.relay = relay
                game.touch()
                for player in game.players.values():
                    if relay and udp.is_ipv4(player.ip):
                        relay.admit(player.ip)
        if not alive:
            if relay:
                self.stop_relay(game.game_id, relay)
            if stopping:
                raise ApiError(503, 'stopping', 'the server restarts just now; press Start again in a minute')
            raise ApiError(404, 'not_found', 'the game ended while it was starting')
        self.log(f'master: game {game.game_id} started: {mode}'
                 + (f' ({game.path})' if game.path else '')
                 + f', {len(game.players)} players, loads at {load_at}'
                 + (f', relay port {relay.port}' if relay else ''))
        return game.start

    def start_relay(self, game, token, region='local'):
        with self.lock:
            stored = game.files.get('play-recipe.json')
            addresses = sorted({player.ip for player in game.players.values() if udp.is_ipv4(player.ip)})
        if stored is None:
            raise ApiError(409, 'no_recipe', 'relay mode needs the session\'s play-recipe.json uploaded')
        try:
            data = Path(stored.path).read_bytes()
            settings = relays.recipe_settings(data, game.players_max, game.open_slots, adaptive=game.adaptive)
            settings.host_slot, settings.stand_in = game.host_slot, tuple(game.stand_in)   # (hostslot, 7 Dec)
            if settings.rejoin_slots:
                with self.lock:
                    game.rejoin_slots |= set(settings.rejoin_slots)
            if settings.measured:
                # A drop-in game (protocol 4, hot join) of a host that asks: the window measured from the present
                # players' round trips to this site, fixed for the game (session.window_for_rtt); every joiner adopts it.
                with self.lock:
                    rtts = [player.pings[region] for player in game.players.values() if region in player.pings]
                rtt = max(rtts) if rtts else relays.DROP_IN_DEFAULT_RTT_MS
                settings.lookahead = session.window_for_rtt(rtt, settings.tick_hz)
                self.log(f'master: game {game.game_id}: drop-in window k={settings.lookahead} for a {rtt:g} ms round trip'
                         + ('' if rtts else ' (nobody measured: the default)'))
        except OSError:
            raise ApiError(409, 'no_recipe', 'the uploaded play-recipe.json cannot be read') from None
        except relays.RecipeError as error:
            raise ApiError(409, 'bad_recipe', str(error)) from None
        if not addresses:
            raise ApiError(409, 'ipv4_only', 'the relay needs the players\' IPv4 addresses')
        port = self.pool.take()
        if port is None:
            raise ApiError(503, 'relays_full', 'every relay of the server is in use; host with direct ports or try later')
        game_id = game.game_id

        def relay_log(text):
            self.log(f'master: game {game_id}: ' + text.removeprefix('serve: '))
        relay = relays.RelayGame(settings, port, token, self.games_dir / game_id / 'relay', self.options.bind, addresses,
                                 relay_log, self.limits)
        try:
            relay.start()
        except (OSError, relays.RelayError) as error:
            self.pool.give_back(port)
            self.log(f'master: game {game_id}: the relay did not start ({error})')
            raise ApiError(503, 'relay_failed', 'the server\'s relay did not start; try again') from None
        except BaseException:
            self.pool.give_back(port)
            raise
        return relay

    def stop_relay_after_host(self, game_id, relay, poll_s=1.0):
        until = time.monotonic() + session.HOST_LEFT_S + 15
        while time.monotonic() < until and relays.serves_after_host(relay.status_file):
            time.sleep(poll_s)
        self.stop_relay(game_id, relay)
        self.delete_later(self.games_dir / game_id)     # the game's folder waited for its relay (finish)

    def stop_relay(self, game_id, relay):
        step = relay.step()
        relay.stop()
        self.pool.give_back(relay.port)
        try:
            status = json.loads(relay.status_file.read_text())
        except (OSError, ValueError):
            status = {}
        self.log(f'master: game {game_id}: relay port {relay.port} stopped at step {step}, desync {status.get("desync")}, '
                 f'mismatches {status.get("mismatches")}')
        # the relay's files outlive the game (its folder is deleted with it): kept with the game's reports
        if self.reports is not None:
            with self.lock:
                game = self.games.get(game_id)
                release = game.release if game is not None else ''
                players = len(game.players) if game is not None else 0
                keep_replay = bool(getattr(game, 'report_save', True)) if game is not None else True
                game_files = None
                if game is not None:
                    game_files = dict(game.files or getattr(game, 'ended_files', None) or {})
                    if hasattr(game, 'ended_files'):
                        game.ended_files = {}
            try:
                self.reports.keep_relay(game_id, release, relay.run_dir, players, step, status,
                                        game_dir=self.games_dir / game_id, keep_replay=keep_replay,
                                        game_files=game_files)
            except OSError as error:
                self.log(f'master: game {game_id}: relay files not kept ({error.__class__.__name__})')

    def api_step(self, handler, route, query):
        """POST .../step: a joiner's step (games.parse_step), shown on the host's page (the lobby answer's step); once the
        game has started the host's too (loadui-1: every player's load, shown to every player)."""
        body = handler.read_json()
        step = self.parse(games.parse_step, body.get('step'))
        with self.lock:
            game = self.game_or_404(route['game'])
            player = self.find_player(game, self.credentials(handler, body))
            if player is None or (player.host and game.state != 'started'):
                raise ApiError(403, 'forbidden', 'a step is said with a joiner\'s ticket of the game (the host\'s: after the start)')
            self.saw(game, player, handler.ip)
            if step != player.step:   # a step that moves on (or another one): its age starts again
                player.step_at = time.monotonic()
                player.step = step
                game.touch()
        return {}

    def api_heartbeat(self, handler, route, query):
        body = handler.read_json()
        tick, state = self.parse(games.parse_heartbeat, body)
        given = self.credentials(handler, body)
        with self.lock:
            game = self.game_or_404(route['game'])
            player = self.find_player(game, given)
            if player is None and not self.matches(given, game.secret):
                raise ApiError(403, 'forbidden', 'a heartbeat carries the game\'s secret or a ticket')
            game.heartbeat = time.monotonic()
            if player is not None:
                self.saw(game, player, handler.ip)
                player.tick = tick
                player.state = state
        return {}

    def api_leave(self, handler, route, query):
        body = handler.read_json()
        self.read_relay(route['game'])   # the relay's newest join rows first: a leave right after a cancel (bug-join-12)
        with self.lock:
            game = self.game_or_404(route['game'])
            player = self.find_player(game, self.credentials(handler, body))
            if player is None:
                raise ApiError(403, 'forbidden', 'leave carries a ticket of the game')
            host_left_lobby = player.host and game.state == 'lobby'
            leaving = body.get('step')   # a joiner that leaves for X4's restart, or because its join failed
            if leaving is not None and not player.host and game.state == 'lobby':
                try:   # a leave is never refused for its step
                    step = games.parse_step(leaving)
                except games.BadRequest:
                    step = None
                if step is not None and step['what'] in ('restart', 'error'):
                    game.away[player.slot] = (step, time.monotonic())
            if not host_left_lobby:
                del game.players[player.slot]
                if game.state == 'started' and not self.unplayed(game, player.slot):
                    game.gone_slots.add(player.slot)
                    if self.mid_join(game, player.slot):   # a cancelled drop-in: its seat comes back if the join fails
                        game.leaving_joins.add(player.slot)
                game.touch()
        if host_left_lobby:
            self.finish(game, 'the host left')
        else:
            self.log(f'master: game {game.game_id}: slot {player.slot} left')
        return {}

    def api_slot(self, handler, route, query):
        """POST .../slot {ticket, slot} (9 Dec, slot select): before the start a joiner moves to another free slot of the
        common load (a continued game's: any saved player's, or a new one; the lobby says whose it was). First come:
        a slot taken meanwhile is 409 'taken'. The host's slot is fixed at its create (it picks its player there)."""
        body = handler.read_json()
        slot = body.get('slot')
        if type(slot) is not int or not 1 <= slot <= games.PLAYERS_MAX:
            raise ApiError(400, 'bad_request', 'slot is a player slot 1..8')
        with self.lock:
            game = self.game_or_404(route['game'])
            player = self.find_player(game, self.credentials(handler, body))
            if player is None:
                raise ApiError(403, 'forbidden', 'a slot is taken with a ticket of the game')
            self.saw(game, player, handler.ip)
            if player.host:
                raise ApiError(409, 'host', 'the host plays the slot it hosted as')
            if game.state != 'lobby' or game.starting:
                raise ApiError(409, 'started', 'the game has started: the slots are fixed')
            if slot not in game.present_slots:
                raise ApiError(400, 'bad_request', f'slot {slot} is not a slot of the common load')
            old = player.slot
            if slot != old:
                if slot in game.players or slot in game.gone_slots:
                    raise ApiError(409, 'taken', f'slot {slot} is taken')
                del game.players[old]
                player.slot = slot
                game.players[slot] = player
                game.away.pop(slot, None)
                game.touch()
        if slot != old:
            self.log(f'master: game {game.game_id}: a player moved from slot {old} to slot {slot}')
        return {'slot': slot}

    def api_move(self, handler, route, query):
        """POST .../move {secret, slot, to} (slotui-1, 11 Dec): before the start the HOST puts the joiner of `slot` into
        slot `to` of the common load; when another joiner sits in `to` the two swap. Never the host's slot. Each moved
        player's next lobby answer names its new slot (`slot`). Answer {'moved': {old: new, ...}}."""
        body = handler.read_json()
        slot, to = body.get('slot'), body.get('to')
        if type(slot) is not int or type(to) is not int or not 1 <= slot <= games.PLAYERS_MAX \
                or not 1 <= to <= games.PLAYERS_MAX:
            raise ApiError(400, 'bad_request', 'slot and to are player slots 1..8')
        with self.lock:
            game = self.game_or_404(route['game'])
            if not self.matches(self.credentials(handler, body), game.secret):
                raise ApiError(403, 'forbidden', 'only the host moves a player')
            if game.state != 'lobby' or game.starting:
                raise ApiError(409, 'started', 'the game has started: the slots are fixed')
            if game.host_slot in (slot, to):
                raise ApiError(409, 'host', 'the host plays the slot it hosted as')
            present = game.present_slots
            if slot not in present or to not in present:
                raise ApiError(400, 'bad_request', 'both slots must be slots of the common load')
            player = game.players.get(slot)
            if player is None or player.host:
                raise ApiError(404, 'not_found', 'no player in that slot')
            if to in game.gone_slots:
                raise ApiError(409, 'taken', f'slot {to} is gone')
            moved = {}
            if to != slot:
                other = game.players.get(to)
                del game.players[slot]
                if other is not None:
                    other.slot = slot
                    game.players[slot] = other
                player.slot = to
                game.players[to] = player
                moved = {slot: to, **({to: slot} if other is not None else {})}
                game.away.pop(to, None)
                if other is None:
                    game.away.pop(slot, None)
                game.touch()
        if moved:
            self.log(f'master: game {game.game_id}: the host moved ' + ', '.join(f'slot {a} to {b}' for a, b in moved.items()))
        return {'moved': {str(a): b for a, b in moved.items()}}

    def api_kick(self, handler, route, query):
        """The host removes a player (playtest 7 Dec item 17): before the start the slot is free again; after it the
        slot is gone and a relay-mode game's relay drops it at once (its control file). The removed player's polls are
        answered 403 'removed'. A direct game's relay is the host's: its launcher tells it itself."""
        body = handler.read_json()
        slot = body.get('slot')
        if type(slot) is not int or not 1 <= slot <= games.PLAYERS_MAX:
            raise ApiError(400, 'bad_request', 'slot is a player slot 1..8 (never the host\'s)')
        with self.lock:
            game = self.game_or_404(route['game'])
            if not self.matches(self.credentials(handler, body), game.secret):
                raise ApiError(403, 'forbidden', 'only the host removes a player')
            if slot == game.host_slot:
                raise ApiError(400, 'bad_request', 'the host is never removed')
            player = game.players.get(slot)
            if player is None or player.host:
                raise ApiError(404, 'not_found', 'no player in that slot')
            del game.players[slot]
            game.removed[player.ticket] = slot
            game.away.pop(slot, None)
            if game.state == 'started' and not self.unplayed(game, slot):
                game.gone_slots.add(slot)
            relay = game.relay
            game.touch()
        if relay is not None:
            relays.kick(relay, slot)
        self.log(f'master: game {game.game_id}: the host removed slot {slot}')
        return {}

    def api_resync(self, handler, route, query):
        """After a desync the host's launcher restarts the game for everyone (docs/NETPLAY.md "Restart after a desync
        (master)"): a relay-mode game's relay hears 'resync <info>' in its control file, or 'resync-slot K <info>'
        when `slot` is given for single-player hot-join resync (keeping the running game alive)."""
        body = handler.read_json()
        info = self.parse(games.parse_resync, body)
        raw_slot = body.get('slot') if isinstance(body, dict) else None
        slot = None
        if raw_slot is not None:
            if type(raw_slot) is not int or not 1 <= raw_slot <= games.PLAYERS_MAX:
                raise ApiError(400, 'bad_request', f'slot must be an integer 1..{games.PLAYERS_MAX}')
            slot = raw_slot
        with self.lock:
            game = self.game_or_404(route['game'])
            if not self.matches(self.credentials(handler, body), game.secret):
                raise ApiError(403, 'forbidden', 'only the host restarts the game')
            if slot is not None and (slot > game.players_max or slot == game.host_slot):
                raise ApiError(400, 'bad_request', 'slot must be a non-host player slot of this game')
            relay = game.relay
            if slot is None and games.RESYNC_SAVED.match(info):
                game.restarting = True   # its code waits for its restart (continues) restart_keep_s after its end
        if relay is not None:
            if slot is not None:
                relays.resync_slot(relay, slot, info)
            else:
                relays.resync(relay, info)
        if slot is not None:
            self.log(f'master: game {game.game_id}: hot-join resync for slot {slot} ({info or "no info"})'
                     + ('' if relay is not None else '; no relay here'))
        else:
            self.log(f'master: game {game.game_id}: the host restarts it after a desync ({info or "no info"})'
                     + ('' if relay is not None else '; no relay here'))
        return {}

    def api_delete(self, handler, route, query):
        body = handler.read_json()
        with self.lock:
            game = self.game_or_404(route['game'])
            if not self.matches(self.credentials(handler, body), game.secret):
                raise ApiError(403, 'forbidden', 'a game is deleted with its secret')
        self.finish(game, 'deleted by its host')
        return {}

    def api_probe(self, handler, route, query):
        ip = handler.ip
        if not self.probe_rates.allow(ip):
            raise ApiError(429, 'rate_limited', f'at most {self.limits.probes_per_minute:g} probes a minute')
        body = handler.read_json()
        if any(key in body for key in PROBE_TARGET_FIELDS):
            raise ApiError(400, 'bad_request', 'the probe goes to your own address only; it takes no target')
        ports = []
        for key in ('udp_port', 'tcp_port'):
            port = body.get(key)
            if not games.is_int(port) or not udp.PORT_MIN <= port <= udp.PORT_MAX:
                raise ApiError(400, 'bad_request', f'{key}: a port {udp.PORT_MIN}..{udp.PORT_MAX}')
            ports.append(port)
        nonce = body.get('nonce')
        if not isinstance(nonce, str) or not udp.PROBE_NONCE.fullmatch(nonce):
            raise ApiError(400, 'bad_request', 'nonce: 16 to 64 hex digits')
        if not udp.is_ipv4(ip):
            raise ApiError(400, 'ipv4_only', 'the probe and the relays need IPv4; this request came over IPv6')
        reached = udp.probe(ip, ports[0], ports[1], nonce, self.limits.probe_timeout_s)
        with self.lock:
            self.probes.setdefault(ip, {})[(ports[0], ports[1])] = (reached, time.monotonic())
        self.log(f'master: probe of {ip} udp {ports[0]} tcp {ports[1]}: tcp {"reached" if reached else "not reached"}')
        return {'tcp': reached, 'ip': ip}

    def api_report(self, handler, route, query):
        """POST /api/v1/reports?game=&release=&slot=&kind=&names=&note=[&part=&tick=]: a player's problem report (a
        zip, at most 20 MiB, its SHA-256 in X-X4MP-Sha256; part and tick: a desync report's part and the first desync
        step). Answers its code; the other players of that game learn that one came (api_game_reports), never the code."""
        length = handler.body_length(required=True)
        try:
            game_id, release, slot, kind, note, names, auto = reports.parse_query(query)
            extra = reports.parse_extra(query)
        except reports.ReportError as error:
            raise ApiError(error.status, error.code, error.why) from None
        expect_sha = handler.headers.get(SHA_HEADER, '').strip().lower()
        if not files.SHA256.fullmatch(expect_sha):
            raise ApiError(400, 'bad_sha256', f'the header {SHA_HEADER} must carry the SHA-256 of the bytes')
        if not self.report_rates.allow(handler.ip):
            raise ApiError(429, 'rate_limited', 'too many reports from your address; try again in an hour')
        store = self.reports
        try:
            store.reserve(length)
        except reports.ReportError as error:
            raise ApiError(error.status, error.code, error.why) from None
        relay_dir = None
        keep_replay = True
        with self.lock:
            game = self.games.get(game_id) if game_id else None
            if game is not None and game.relay is not None:
                relay_dir = game.relay.run_dir
                keep_replay = bool(getattr(game, 'report_save', True))
        try:
            meta = store.store(handler.rfile, length, expect_sha, game_id, release, slot, kind, note, names, relay_dir,
                               auto=auto, extra=extra, keep_replay=keep_replay)
        except reports.ReportError as error:
            raise ApiError(error.status, error.code, error.why) from None
        finally:
            handler.body_left = 0
            store.release(length)
        if game is not None:
            with self.lock:
                game.touch()   # the players' lobby polls hear of it at once
        return {'code': meta.code, 'size': meta.size, 'log_token': meta.log_token,
                'others': [row for row in store.recent(game_id) if row['slot'] != slot] if game_id else []}

    def api_report_log(self, handler, route, query):
        """POST /api/v1/reports/<code>/log?name=&index=&count=&bytes=&sha256=[&mode=&start=&end=&raw=&lines=]: one part of a
        report's whole X4 log (report.pack_log's xz, at most 8 MiB a part; its SHA-256 in X-X4MP-Sha256, the report's
        log_token in X-X4MP-Log-Token). The master puts the parts together (reports.ReportStore.store_log_part).
        Answers {code, name, index, have, count, complete}."""
        length = handler.body_length(required=True)
        expect_sha = handler.headers.get(SHA_HEADER, '').strip().lower()
        if not files.SHA256.fullmatch(expect_sha):
            raise ApiError(400, 'bad_sha256', f'the header {SHA_HEADER} must carry the SHA-256 of the bytes')
        if not self.log_rates.allow(handler.ip):
            raise ApiError(429, 'rate_limited', 'too many parts of logs from your address; try again later')
        try:
            part = self.reports.check_log_part(route.group('code'), handler.headers.get(LOG_TOKEN_HEADER, ''), length,
                                               query)
        except reports.ReportError as error:
            raise ApiError(error.status, error.code, error.why) from None
        try:
            return self.reports.store_log_part(part, handler.rfile, length, expect_sha)
        except reports.ReportError as error:
            raise ApiError(error.status, error.code, error.why) from None
        finally:
            handler.body_left = 0

    def api_report_save_check(self, handler, route, query):
        """GET /api/v1/reports/<code>/save?sha256=<64-hex>[&link=1] (authenticated with X-X4MP-Log-Token):
        returns {have: bool, sha256: <hex>[, linked: true]} so the launcher skips uploading already-stored saves."""
        try:
            return self.reports.check_report_save(route.group('code'), handler.headers.get(LOG_TOKEN_HEADER, ''), query)
        except reports.ReportError as error:
            raise ApiError(error.status, error.code, error.why) from None

    def api_report_save_upload(self, handler, route, query):
        """POST /api/v1/reports/<code>/save?kind=<save|journal|recipe|session|relay_log>&index=<i>&count=<n>&bytes=<total>&sha256=<whole_sha>:
        resumable chunked upload for replay files (X-X4MP-Log-Token, part SHA-256 in X-X4MP-Sha256)."""
        length = handler.body_length(required=True)
        expect_sha = handler.headers.get(SHA_HEADER, '').strip().lower()
        if not files.SHA256.fullmatch(expect_sha):
            raise ApiError(400, 'bad_sha256', f'the header {SHA_HEADER} must carry the SHA-256 of the bytes')
        if not self.save_rates.allow(handler.ip):
            raise ApiError(429, 'rate_limited', 'too many replay parts from your address; try again later')
        try:
            part = self.reports.check_save_part(route.group('code'), handler.headers.get(LOG_TOKEN_HEADER, ''),
                                                length, query)
        except reports.ReportError as error:
            raise ApiError(error.status, error.code, error.why) from None
        try:
            return self.reports.store_save_part(part, handler.rfile, length, expect_sha)
        except reports.ReportError as error:
            raise ApiError(error.status, error.code, error.why) from None
        finally:
            handler.body_left = 0

    def api_game_reports(self, handler, route, query):
        """GET /api/v1/reports/game/<id>: which slots of that game sent a report in the last day (no codes)."""
        game_id = route['game']
        if not reports.GAME_ID.fullmatch(game_id or ''):
            raise ApiError(400, 'bad_request', 'a game id')
        return {'game_id': game_id, 'reports': self.reports.recent(game_id)}

    def api_page(self, handler, route, query):
        health = self.api_health(handler, route, query)
        text = page.render(self.public_games(None), health, self.options.public_prefix)
        handler.send_page(text)
        return None

    @staticmethod
    def parse(parser, body):
        try:
            return parser(body)
        except games.BadRequest as error:
            raise ApiError(400, 'bad_request', str(error)) from None

    # ---- housekeeping ----
    def housekeeping(self):
        pruned_at = None
        kept_at = time.monotonic()
        while not self.stopping.wait(1.0):
            with self.lock:
                moved = keep.members(self.games.values()) != self.kept_members   # somebody came or went, a game began or ended
            if moved or time.monotonic() - kept_at >= self.limits.keep_every_s:
                kept_at = time.monotonic()
                self.keep_games()   # for a stop nobody announced
            if self.reports is not None and (pruned_at is None or time.monotonic() - pruned_at > 3600):
                pruned_at = time.monotonic()
                try:
                    self.reports.prune_auto()
                    self.reports.prune()
                except Exception as error:   # noqa: BLE001 - the sweeps go on
                    self.log(f'master: report pruning failed: {error.__class__.__name__}: {error}')
            try:
                self.sweep()
            except Exception as error:   # one bad game must not stop the sweeps of all the others
                self.log(f'master: sweep failed: {error.__class__.__name__}: {error}')

    def sweep(self):
        """Once a second: games without heartbeats end, idle lobby players leave, relays are followed and ended, ended
        games are forgotten, failed deletions are retried."""
        now = time.monotonic()
        ending = []
        followed = []
        with self.lock:
            for game in list(self.games.values()):
                if game.state == 'ended':
                    keep = self.limits.restart_keep_s if game.restarting else self.limits.ended_keep_s
                    if now - game.ended_at > keep:
                        del self.games[game.game_id]
                        if self.reserved.get(game.code) == game.game_id:
                            del self.reserved[game.code]
                    continue
                if now - game.heartbeat > self.limits.heartbeat_s:
                    ending.append((game, f'no heartbeat for {self.limits.heartbeat_s:g} s'))
                    continue
                if game.state == 'lobby':
                    host = game.players.get(game.host_slot)
                    if host is None or now - host.seen > self.limits.player_idle_s:
                        ending.append((game, f'the host sent nothing for {self.limits.player_idle_s:g} s'))
                        continue
                    self.drop_idle_players(game, now)
                elif (game.open_slots or game.rejoin_slots) and game.relay:
                    self.drop_idle_players(game, now)
                if game.relay:
                    followed.append(game)
            self.prune_probes(now)
        for game in followed:
            relay = game.relay
            if relay is None:
                continue
            changed = relay.poll()
            for tick in relay.dropin.take_given_up() if relay.dropin else ():
                self.forget_join(game, tick)
            reason = relay.over(time.time())
            with self.lock:
                if changed:
                    game.touch()
                self.sync_relay_drops(game)
                self.free_failed_joins(game)
            if reason:
                ending.append((game, reason))
        for game, reason in ending:
            self.finish(game, reason)
        self.empty_trash()

    def read_relay(self, game_id):
        """Read a game's relay rows now (outside the master's lock, as the sweep does)."""
        with self.lock:
            game = self.games.get(game_id)
            relay = game.relay if game is not None else None
        if relay is not None:
            changed = relay.poll()
            with self.lock:
                if changed:
                    game.touch()
                self.sync_relay_drops(game)

    def sync_relay_drops(self, game):
        """Under the lock: slots dropped by the relay (NATIVE_GATE DROP) are vacated and become reclaimable by their
        previous owner (name_key) or recyclable by a new player once dormant open slots are exhausted."""
        relay = game.relay
        if relay is None or relay.dropin is None or game.state != 'started':
            return
        drops = relay.dropin.take_drops()
        if not drops:
            return
        now = time.monotonic()
        droppable = set(game.open_slots) | set(game.rejoin_slots)
        for slot in drops:
            if slot == game.host_slot or slot not in droppable:
                continue
            game.players.pop(slot, None)
            game.gone_slots.discard(slot)
            game.leaving_joins.discard(slot)
            game.vacated_slots[slot] = now
            game.touch()
            self.log(f'master: game {game.game_id}: slot {slot} vacated on relay (reclaimable/recyclable)')

    @staticmethod
    def mid_join(game, slot):
        """A drop-in slot whose join the relay holds but has not finished (no 'joined' row yet)."""
        relay = game.relay
        return (slot in game.open_slots and relay is not None and relay.dropin is not None
                and relay.dropin.join_state(slot) not in (None, 'joined'))

    def free_failed_joins(self, game):
        """Under the lock: the seats of players who left during their join come back once the relay says the join
        failed (bug-join-12, 15 Dec: the seat stayed gone for good); a join that reached 'joined' keeps it gone."""
        relay = game.relay
        if not game.leaving_joins or relay is None or relay.dropin is None:
            return
        for slot in sorted(game.leaving_joins):
            state = relay.dropin.join_state(slot)
            if state is None:
                game.leaving_joins.discard(slot)
                if slot not in game.players:
                    game.gone_slots.discard(slot)
                    game.touch()
                    self.log(f'master: game {game.game_id}: slot {slot} free again (its join failed after its player left)')
            elif state == 'joined':
                game.leaving_joins.discard(slot)

    @staticmethod
    def unplayed(game, slot):
        """An open slot of a running relay-mode game that the relay has not taken for a join (none asked, or the join
        failed): its player leaving frees it for the next one."""
        relay = game.relay
        return (slot in game.open_slots and relay is not None and relay.dropin is not None
                and not relay.dropin.played(slot))

    def retake(self, game, launcher):
        """A join from a launcher that holds a slot already (lobbyfix-3, 12 Dec: its first attempt died half-way, a
        failed download, a crash, a stalled job; its retries were refused 'every slot is taken' while its own dead attempt
        held the place): that earlier join is dropped and its slot is free for this one. Only before the start, or a
        drop-in slot the relay never took. The slot (or None)."""
        if not launcher:
            return None
        for slot, player in list(game.players.items()):
            if (not player.host and player.launcher == launcher
                    and (game.state == 'lobby' or self.unplayed(game, slot) or slot in game.rejoin_slots)):
                del game.players[slot]
                game.away.pop(slot, None)
                game.touch()
                return slot
        return None

    def idle_limit(self, player):
        """How long a joined player may send nothing: a joiner that announced its heartbeat period and is not ready yet
        (downloading, building, starting X4) is gone after 3 missed beats (at least JOINING_IDLE_MIN_S), else
        player_idle_s."""
        if player.beat_s and not player.ready:
            return min(self.limits.player_idle_s, max(JOINING_IDLE_MIN_S, 3 * player.beat_s))
        return self.limits.player_idle_s

    def drop_idle_players(self, game, now):
        """Players that sent nothing for their idle limit leave: in the lobby any but the host, in a running game a
        drop-in player whose join the relay never took (its slot is free again)."""
        idle = [slot for slot, player in game.players.items()
                if not player.host and now - player.seen > self.idle_limit(player)
                and (game.state == 'lobby' or self.unplayed(game, slot))]
        for slot in idle:
            limit = self.idle_limit(game.players[slot])
            del game.players[slot]
            self.log(f'master: game {game.game_id}: slot {slot} left (no request for {limit:g} s)')
        if idle:
            game.touch()

    def prune_probes(self, now):
        for ip in list(self.probes):
            fresh = {ports: record for ports, record in self.probes[ip].items()
                     if now - record[1] <= self.limits.probe_valid_s}
            if fresh:
                self.probes[ip] = fresh
            else:
                del self.probes[ip]

    def finish(self, game, reason):
        """The game is over: its code is free, its polls see 'ended', its relay stops, its files are deleted."""
        with self.lock:
            if game.state == 'ended':
                return
            game.state = 'ended'
            game.ended_at = time.monotonic()
            game.end_reason = reason
            if self.codes.get(game.code) == game.game_id:
                del self.codes[game.code]
                if game.restarting:   # no other game gets it; a lookup answers not_found until the restart holds it
                    self.reserved[game.code] = game.game_id
            relay = game.relay
            game.relay = None
            stored = game.bytes_stored
            game.bytes_stored = 0
            game.ended_files = dict(game.files)
            game.files = {}
            game.join_sizes = {}
            self.turn_broker.forget(game.game_id)
            game.touch()
        serving = bool(relay) and relays.serves_after_host(relay.status_file)
        if serving:
            # the host left: the others save (at most session.HOST_LEFT_S), then the relay stops them; it stops after that.
            # Its folder (the relay's status, allow list and files) is deleted once it stopped: on Linux the folder of a
            # running relay goes at once, and the status the wait reads with it.
            self.log(f'master: game {game.game_id}: the host left, its relay serves the others while they save')
            threading.Thread(target=self.stop_relay_after_host, args=(game.game_id, relay), name='relay-after-host',
                             daemon=True).start()
        elif relay:
            self.stop_relay(game.game_id, relay)
        self.budget.release(stored)
        if not serving:
            self.delete_later(self.games_dir / game.game_id)
        self.log(f'master: game {game.game_id} over ({reason})')

    def delete_later(self, path):
        with self.lock:
            self.trash.append(Path(path))
        self.empty_trash()

    def empty_trash(self):
        with self.lock:
            waiting = list(self.trash)
            self.trash = []
        kept = []
        for path in waiting:
            if path.is_dir():
                shutil.rmtree(path, ignore_errors=True)
            else:
                try:
                    path.unlink(missing_ok=True)
                except OSError:
                    pass
            if path.exists():
                kept.append(path)
        if kept:
            with self.lock:
                self.trash.extend(kept)


ROUTES = (
    ('GET', re.compile(r'/api/v1/health'), 'health'),
    ('GET', re.compile(r'/api/v1/games'), 'list_games'),
    ('POST', re.compile(r'/api/v1/games'), 'create'),
    ('GET', re.compile(r'/api/v1/codes/(?P<code>[^/]+)'), 'lookup'),
    ('PUT', re.compile(r'/api/v1/games/(?P<game>[^/]+)/files/(?P<name>[^/]+)'), 'upload'),
    ('GET', re.compile(r'/api/v1/games/(?P<game>[^/]+)/files/(?P<name>[^/]+)'), 'download'),
    ('POST', re.compile(r'/api/v1/games/(?P<game>[^/]+)/join'), 'join'),
    ('GET', re.compile(r'/api/v1/games/(?P<game>[^/]+)/lobby'), 'lobby'),
    ('POST', re.compile(r'/api/v1/games/(?P<game>[^/]+)/ready'), 'ready'),
    ('POST', re.compile(r'/api/v1/games/(?P<game>[^/]+)/turn'), 'turn'),
    ('POST', re.compile(r'/api/v1/games/(?P<game>[^/]+)/start'), 'start'),
    ('POST', re.compile(r'/api/v1/games/(?P<game>[^/]+)/heartbeat'), 'heartbeat'),
    ('POST', re.compile(r'/api/v1/games/(?P<game>[^/]+)/step'), 'step'),
    ('POST', re.compile(r'/api/v1/games/(?P<game>[^/]+)/leave'), 'leave'),
    ('POST', re.compile(r'/api/v1/games/(?P<game>[^/]+)/kick'), 'kick'),
    ('POST', re.compile(r'/api/v1/games/(?P<game>[^/]+)/slot'), 'slot'),
    ('POST', re.compile(r'/api/v1/games/(?P<game>[^/]+)/move'), 'move'),
    ('POST', re.compile(r'/api/v1/games/(?P<game>[^/]+)/resync'), 'resync'),
    ('DELETE', re.compile(r'/api/v1/games/(?P<game>[^/]+)'), 'delete'),
    ('POST', re.compile(r'/api/v1/probe'), 'probe'),
    ('POST', re.compile(r'/api/v1/reports'), 'report'),
    ('POST', re.compile(r'/api/v1/reports/(?P<code>R-[A-Z0-9]{4})/log'), 'report_log'),
    ('GET', re.compile(r'/api/v1/reports/(?P<code>R-[A-Z0-9]{4})/save'), 'report_save_check'),
    ('POST', re.compile(r'/api/v1/reports/(?P<code>R-[A-Z0-9]{4})/save'), 'report_save_upload'),
    ('GET', re.compile(r'/api/v1/reports/game/(?P<game>[^/]+)'), 'game_reports'),
    ('GET', re.compile(r'/'), 'page'),
)


def relay_desync(relay):
    """{tick, mismatches} of a relay's first digest mismatch (its desync-status.json), or None."""
    if relay is None:
        return None
    try:
        status = json.loads(Path(relay.status_file).read_text())
    except (OSError, ValueError, AttributeError):
        return None
    first = status.get('first_mismatch') if isinstance(status, dict) else None
    if not isinstance(first, int):
        return None
    mismatches = status.get('mismatches')
    return {'tick': first, 'mismatches': mismatches if isinstance(mismatches, int) else 1}


def route_for(method, path):
    """(endpoint name, match) for a request; ApiError 404 for an unknown path, 400 for a known path's wrong method."""
    known = False
    for route_method, pattern, name in ROUTES:
        match = pattern.fullmatch(path)
        if match is None:
            continue
        known = True
        if route_method == method:
            return name, match
    if known:
        raise ApiError(400, 'bad_method', f'{method} is not an answer of {path}')
    raise ApiError(404, 'not_found', 'no such path (the API is /api/v1/...)')


def busy_answer(request):
    """The answer to a connection over the caps, written at once (the accept thread must not wait on it). Then the
    sending side is closed: the socket goes to the closer, which reads the request away before closing. A socket closed
    with unread data is reset on Windows, and the client then sees "connection aborted" instead of this answer (the
    connection-cap test under load, 23 Nov)."""
    body = json.dumps({'ok': False, 'error': 'server_full', 'why': 'too many connections; try again shortly'}).encode()
    head = (f'HTTP/1.0 503 Service Unavailable\r\nContent-Type: application/json\r\nContent-Length: {len(body)}\r\n'
            'Retry-After: 5\r\nConnection: close\r\n\r\n').encode('ascii')
    try:
        request.settimeout(1.0)
        request.sendall(head + body)
        request.shutdown(socket.SHUT_WR)
    except OSError:
        pass


class Closer:
    """One thread that closes answered over-cap connections gracefully: it reads what the client sent (at most 64 KiB,
    at most 0.5 s per socket) and closes. A full queue closes at once, so a flood never holds threads or memory."""
    def __init__(self, size=256):
        import queue
        self.queue = queue.Queue(maxsize=size)
        threading.Thread(target=self.run, name='master-closer', daemon=True).start()

    def hand(self, sock):
        try:
            self.queue.put_nowait(sock)
        except Exception:
            close_quietly(sock)

    def run(self):
        while True:
            sock = self.queue.get()
            deadline = time.monotonic() + 0.5
            read = 0
            try:
                while read < 65536 and time.monotonic() < deadline:
                    sock.settimeout(max(0.01, deadline - time.monotonic()))
                    data = sock.recv(4096)
                    if not data:
                        break
                    read += len(data)
            except OSError:
                pass
            close_quietly(sock)


def close_quietly(sock):
    try:
        sock.close()
    except OSError:
        pass


class MasterHTTPServer(http.server.ThreadingHTTPServer):
    """ThreadingHTTPServer with caps on open connections, in all and per peer address (behind a trusted proxy every
    connection comes from the proxy, which then counts toward the total only)."""
    daemon_threads = True
    allow_reuse_address = os.name != 'nt'   # on Windows SO_REUSEADDR would let another process take the port
    request_queue_size = 128

    def __init__(self, address, master):
        self.master = master
        self.count_lock = threading.Lock()
        self.connections = 0
        self.per_peer = {}
        self.closer = Closer()
        self.answered_busy = set()   # over-cap sockets the closer takes instead of socketserver's immediate close
        if ':' in address[0]:
            self.address_family = socket.AF_INET6
        super().__init__(address, Handler)

    def verify_request(self, request, client_address):
        peer = client_address[0]
        limits = self.master.limits
        trusted = self.master.options.trust_proxy and peer in LOOPBACK_PEERS
        with self.count_lock:
            over_total = self.connections >= limits.connections_max
            over_peer = not trusted and self.per_peer.get(peer, 0) >= limits.connections_per_ip
            if not over_total and not over_peer:
                self.connections += 1
                self.per_peer[peer] = self.per_peer.get(peer, 0) + 1
        if over_total or over_peer:
            busy_answer(request)
            with self.count_lock:
                self.answered_busy.add(request)
            return False
        return True

    def shutdown_request(self, request):
        with self.count_lock:
            busy = request in self.answered_busy
            self.answered_busy.discard(request)
        if busy:
            self.closer.hand(request)
        else:
            super().shutdown_request(request)

    def release(self, peer):
        with self.count_lock:
            self.connections -= 1
            left = self.per_peer.get(peer, 1) - 1
            if left > 0:
                self.per_peer[peer] = left
            else:
                self.per_peer.pop(peer, None)

    def process_request(self, request, client_address):
        try:
            super().process_request(request, client_address)
        except Exception:
            self.release(client_address[0])
            raise

    def process_request_thread(self, request, client_address):
        try:
            super().process_request_thread(request, client_address)
        finally:
            self.release(client_address[0])


class Handler(http.server.BaseHTTPRequestHandler):
    """One request (HTTP/1.0: one request per connection, then closed). The endpoints are Master.api_<name>."""
    server_version = 'x4mp-master/1'
    sys_version = ''

    def setup(self):
        self.timeout = self.server.master.limits.socket_timeout_s
        super().setup()
        self.body_left = 0
        self.responded = False
        self.ip = None

    def log_message(self, format, *args):
        """No access log: the master logs one line per notable event (server.Master), never a request's secrets."""

    def do_GET(self):
        self.dispatch('GET')

    def do_POST(self):
        self.dispatch('POST')

    def do_PUT(self):
        self.dispatch('PUT')

    def do_DELETE(self):
        self.dispatch('DELETE')

    def dispatch(self, method):
        master = self.server.master
        try:
            self.body_left = self.declared_length()
            self.ip = master.client_ip(self)
            if not master.requests.allow(self.ip):
                raise ApiError(429, 'rate_limited', 'too many requests from your address; slow down')
            parts = urlsplit(self.path)
            name, match = route_for(method, parts.path)
            try:
                query = parse_qs(parts.query, keep_blank_values=True, max_num_fields=16)
            except ValueError:
                raise ApiError(400, 'bad_request', 'too many query fields') from None
            answer = getattr(master, 'api_' + name)(self, match, query)
            if answer is not None:
                self.send_json(200, {'ok': True, **answer})
        except ApiError as error:
            self.send_error_json(error)
        except (Exception, SystemExit) as error:   # SystemExit: how the launcher's parts say no; here it is a failed request
            master.log(f'master: {method} {urlsplit(self.path).path[:80]} failed: {error.__class__.__name__}')
            self.send_error_json(ApiError(500, 'internal', 'the server failed on this request'))

    def declared_length(self):
        text = self.headers.get('Content-Length')
        if text is None:
            return 0
        text = text.strip()
        if not text.isdigit() or len(text) > 15:
            return 0
        return int(text)

    def body_length(self, required=False):
        """The request body's length (Content-Length; chunked bodies are not taken)."""
        if 'chunked' in self.headers.get('Transfer-Encoding', '').lower():
            raise ApiError(400, 'bad_request', 'send a Content-Length (chunked bodies are not taken)')
        text = self.headers.get('Content-Length')
        if text is None:
            if required:
                raise ApiError(400, 'bad_request', 'send a Content-Length')
            return 0
        text = text.strip()
        if not text.isdigit() or len(text) > 15:
            raise ApiError(400, 'bad_request', 'Content-Length: a byte count')
        return int(text)

    def read_json(self, extra=0):
        """The JSON object of the request body ({} for none), at most MasterLimits.json_bytes_max bytes (+ `extra`: a
        ready's room for its custom start card)."""
        length = self.body_length()
        most = self.server.master.limits.json_bytes_max + extra
        if length > most:
            raise ApiError(413, 'too_large', f'a request has at most {most >> 10} KiB')
        if length == 0:
            return {}
        data = b''
        try:
            while len(data) < length:
                block = self.rfile.read(length - len(data))
                if not block:
                    break
                data += block
        except OSError:
            pass
        self.body_left = 0
        if len(data) < length:
            raise ApiError(400, 'bad_request', 'the request body ended early')
        try:
            body = json.loads(data.decode('utf-8'))
        except (UnicodeDecodeError, ValueError, RecursionError):
            raise ApiError(400, 'bad_json', 'the body is not JSON') from None
        if not isinstance(body, dict):
            raise ApiError(400, 'bad_json', 'the body is not a JSON object')
        return body

    def send_common(self, status, content_type, length, extra=None):
        self.send_response(status)
        self.send_header('Content-Type', content_type)
        self.send_header('Content-Length', str(length))
        for key, value in COMMON_HEADERS.items():
            self.send_header(key, value)
        for key, value in (extra or {}).items():
            self.send_header(key, value)
        self.end_headers()
        self.responded = True

    def send_json(self, status, payload, extra=None):
        data = json.dumps(payload, separators=(',', ':')).encode('utf-8')
        try:
            self.send_common(status, 'application/json; charset=utf-8', len(data), extra)
            self.wfile.write(data)
        except OSError:
            pass

    def send_error_json(self, error):
        if self.responded:
            return
        extra = {'Retry-After': '10'} if error.status in (429, 503) else {}
        self.send_json(error.status, {'ok': False, 'error': error.code, 'why': error.why}, extra)
        if self.body_left:
            self.drain()

    def drain(self):
        """The request body was not read (refused before it): half-close and read what comes for a moment, so the
        answer is not overtaken by a reset (Windows resets a connection closed with unread data)."""
        try:
            self.wfile.flush()
            self.connection.shutdown(socket.SHUT_WR)
            deadline = time.monotonic() + DRAIN_S
            while True:
                left = deadline - time.monotonic()
                if left <= 0:
                    break
                self.connection.settimeout(left)
                if not self.connection.recv(65536):
                    break
        except OSError:
            pass
        self.body_left = 0
        self.close_connection = True

    def send_page(self, text):
        data = text.encode('utf-8')
        try:
            self.send_common(200, 'text/html; charset=utf-8', len(data), PAGE_HEADERS)
            self.wfile.write(data)
        except OSError:
            pass

    def send_file(self, source, size, sha, wanted):
        """A file's bytes, whole (200) or the asked range (206)."""
        extra = {'Accept-Ranges': 'bytes', SHA_HEADER: sha}
        if wanted is None:
            first = 0
            last = size - 1
            status = 200
        else:
            first, last = wanted
            status = 206
            extra['Content-Range'] = f'bytes {first}-{last}/{size}'
        length = max(0, last - first + 1)
        try:
            self.send_common(status, 'application/octet-stream', length, extra)
            source.seek(first)
            left = length
            while left > 0:
                block = source.read(min(files.CHUNK, left))
                if not block:
                    break
                self.wfile.write(block)
                left -= len(block)
        except OSError:
            pass


def run(options, log=print):
    """x4ls master: serve until stopped (Ctrl+C, or SIGTERM from systemd)."""
    import signal
    master = Master(options, log).start()
    stop = threading.Event()

    def ask_stop(*_):
        stop.set()
    try:
        signal.signal(signal.SIGTERM, ask_stop)
    except (ValueError, OSError):   # not the main thread, or a platform without it
        pass
    try:
        while not stop.wait(1.0):
            pass
    except KeyboardInterrupt:
        pass
    finally:
        master.close()
    return 0
