"""The launcher's client of the central server's HTTP API v1 (docs/NETPLAY.md, "The central server").

One method per row of the API table. Every answer is JSON {"ok": true, ...}; anything else becomes a MasterError
with the server's error code, its text for the page ("why") and the HTTP status, or the code 'unreachable' when no
answer came at all (connection refused, timeout, TLS failure, DNS). The page shows `why`; the launcher decides by
`code`.

The base URL is either the master itself ('http://203.0.113.10:47100') or a reverse proxy with a path prefix
('https://master.example.org/x4mp'): API paths are joined onto the prefix. HTTPS is verified (roots.py: the system's
roots and two kept there, host name check); there is deliberately no switch to turn that off. The UDP echo never goes
through a proxy: echo_address() is the base URL's host name and the echo_port the health answer names.

Uploads stream from disk with their sha-256 in X-X4MP-Sha256; downloads resume with Range into <dest>.part, check size
and sha-256 and only then rename, so a half-downloaded session save is never taken for a whole one. A game's secret or
a player's ticket goes in the header X-X4MP-Auth on every call that needs one (the API accepts it there) and also in
the JSON body field the API table names.
"""
import functools
import hashlib
import http.client
import io
import itertools
import json
import os
import random
import socket
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

from . import armclock, report, roots, savereport
from . import game as x4game
from .homecode import kind_of
from .nat import normalize_code

API_PREFIX = '/api/v1'
DEFAULT_PORT = 47100
DEFAULT_ECHO_PORT = 47101
ENVIRONMENT_VARIABLE = 'X4MP_MASTER'
MASTER_FILE = 'master.json'
RELEASE_FILE = 'release.json'
ROOT = Path(__file__).resolve().parents[3]
# JSON answers are small (a list of at most 100 games); a larger one is refused rather than read into memory.
ANSWER_MAX = 4 * 1024 * 1024
ERROR_TEXT_MAX = 200
CHUNK = 256 * 1024
UPLOAD_BLOCKSIZE = 256 * 1024   # http.client defaults to 8 KiB; 256 KiB cuts Python/TLS upload syscalls 32x
USER_AGENT = 'x4mp-launcher/1'
AUTH_HEADER = 'X-X4MP-Auth'
SHA256_HEADER = 'X-X4MP-Sha256'
LOG_TOKEN_HEADER = 'X-X4MP-Log-Token'   # a report's log_token: only its sender adds the parts of its whole log
HTTP_PARTIAL = 206
HTTP_RANGE_NOT_SATISFIABLE = 416
# The server's answer when one address asks too often (429 'rate_limited', "...; slow down"): wait a little and ask again.
# Several players in one house share an address and all ask in the second the host's save is ready; until 24 Dec the one who
# was refused there lost the join at once. The other 'rate_limited' answers (so many games, joins or probes a minute) have
# no such end and go to the caller as they come.
SLOW_DOWN = 'slow down'
SLOW_DOWN_WAITS_S = (0.5, 1, 2, 4, 4)
# From about five players behind one address on these 12 s are not enough: one of them gave his download up, and that ended
# the start for everybody (30 Dec). What a job asks goes on being asked behind them, for as long as the job wants
# (MasterClient.while_busy, netplay.Job.while_busy); the last wait repeats.
BUSY_WAITS_S = (6, 9, 12)
CROWDED_S = 60   # so long after such an answer whoever only looks or tells asks less often (MasterClient.crowded)
NO_CARD = object()   # ready(card=NO_CARD): the ready's 'card' set to null (the start this player brings taken back)
# The send buffer of a connection to the master. Python's socket on Windows keeps 64 KiB: at most 64 KiB unacknowledged
# on the way, so an upload ran at 64 KiB per round trip whatever the player's line (field 18 Dec: 1.4-6 Mbit/s at
# 70-220 ms; measured on a real path: 4 MiB = 2-3.4x the speed at 7 ms). 4 MiB fills 150 Mbit/s at 220 ms.
SEND_BUFFER = 4 * 1024 * 1024
RECV_BUFFER = 4 * 1024 * 1024
SEND_STALL_S = 30         # a file on its way up waits this long for a line that stands still: as long as the server does
DRAIN_MAX_S = 120         # what the last bytes in the send buffer get at the longest: 4 MiB at 0.3 Mbit/s
SLOWEST_BPS = 128 * 1024  # bytes a second: the line that is reckoned with when a file is too small to show its speed
# A report sent by hand (row 299: 'gets stuck on sending' was 10.6 MB at 34 KB/s): its page says how much is out, so on a slow
# line no more than HAND_BUFFER may lie in this PC's own send buffer (4 MiB there are two minutes the page knows nothing of).
HAND_BUFFER = 256 * 1024
HAND_FAST_BPS = 400 * 1024   # from this speed on the buffer is SEND_BUFFER, as every upload's
HAND_ANSWER_S = 60           # the server's answer behind the last byte (it packs the relay's files of the game first)
ZIP_END_S = 45 * 60          # a report's zip from the queue ends at the latest here: before another launcher of this PC takes it
                             # for a dead one's and sends it too (report.CLAIM_STALE_S)
# One connect attempt where the host has several addresses. The master's name has an IPv6 address as well as its
# IPv4 one: a PC with IPv6 that cannot reach it there waited the whole call timeout (10 s) on every call before IPv4.
NET_FAST_VARIABLE = 'X4MP_NET_FAST'   # '0': the master's connections the old way (urllib's own connect, 64 KiB buffer)
CONNECT_TRY_S = 4.0   # past one SYN retransmission (Windows: 3 s): a lost SYN still connects on the first address


def connect(address, timeout=socket._GLOBAL_DEFAULT_TIMEOUT, source_address=None):
    """socket.create_connection for the master's connections: IPv4 addresses first (the master is IPv4: its relays
    allow a player's UDP from the address its HTTP calls came from), the send buffer SEND_BUFFER. Of several addresses each
    is tried for at most CONNECT_TRY_S, and the first that stayed silent once more, so that it has the whole `timeout`: the one
    tried last had that alone, and on a slow line it was the IPv6 one, which no patience helps. The error is the first that is
    more than 'no way there' (a PC without IPv6 is not offline). The socket has `timeout` once connected."""
    host, port = address
    infos = socket.getaddrinfo(host, port, 0, socket.SOCK_STREAM)
    if not infos:
        raise OSError(f'no address for {host}')
    infos.sort(key=lambda info: info[0] != socket.AF_INET)   # stable: the resolver's order within a family
    limit = timeout if isinstance(timeout, (int, float)) else None
    short = CONNECT_TRY_S if limit is None else min(limit, CONNECT_TRY_S)
    errors, silent = [], None
    for info in infos:
        try:
            return dial(info, short if len(infos) > 1 else limit, limit, source_address)
        except OSError as error:
            errors.append(error)
            if silent is None and isinstance(error, TimeoutError):
                silent = info
    if silent is not None and len(infos) > 1 and limit != short:
        try:
            return dial(silent, None if limit is None else limit - short, limit, source_address)
        except OSError as error:
            errors.append(error)
    raise next((error for error in errors if kind_of(error) != 'offline'), errors[0])


def dial(info, wait, limit, source_address=None):
    """A socket connected to one of getaddrinfo's rows within `wait`, with the timeout `limit` from then on."""
    family, kind, proto, _name, sockaddr = info
    sock = socket.socket(family, kind, proto)
    try:
        for option, size in ((socket.SO_SNDBUF, SEND_BUFFER), (socket.SO_RCVBUF, RECV_BUFFER)):
            try:
                sock.setsockopt(socket.SOL_SOCKET, option, size)
            except OSError:
                pass   # the stack's own buffer then
        sock.settimeout(wait)
        if source_address:
            sock.bind(source_address)
        sock.connect(sockaddr)
        sock.settimeout(limit)
        return sock
    except OSError:
        sock.close()
        raise


def net_fast():
    """The master's connections through connect() (the default); X4MP_NET_FAST=0 is the old way."""
    return os.environ.get(NET_FAST_VARIABLE, '').strip() != '0'


def drain_s(sent, seconds, buffer=None):
    """How much longer than usual the server's answer may take when `sent` bytes were handed over in `seconds`: the last of
    them, up to SEND_BUFFER, still lie in this PC's own buffer and go out at the line's speed (twice that long, for a line
    that stumbles). The speed is what went out before them; a file no larger than the buffer shows none (SLOWEST_BPS), and
    a longer one may show a slower line than that. Never more than DRAIN_MAX_S: nobody's Cancel is heard meanwhile. A small
    request: nothing."""
    left = min(sent, buffer or SEND_BUFFER)
    gone = sent - left
    rate = max(gone / seconds, SLOWEST_BPS / 8) if gone > left / 4 and seconds > 0 else SLOWEST_BPS
    return min(2 * left / rate, DRAIN_MAX_S)


class _Answered(Exception):
    """The server has answered and wants no more of the body."""


class _Rest(io.RawIOBase):
    """What comes on a socket whose first byte was read already."""

    def __init__(self, first, raw):
        super().__init__()
        self.first, self.raw = first, raw

    def readable(self):
        return True

    def readinto(self, buffer):
        if self.first and len(buffer):
            buffer[0], self.first = self.first[0], b''
            return 1
        return self.raw.readinto(buffer)

    def close(self):
        if not self.closed:
            self.raw.close()
        super().close()


class _Begun:
    """The socket as http.client.HTTPResponse uses it, with the byte that _Sending.look read put back in front."""

    def __init__(self, first, sock):
        self.first, self.sock = first, sock

    def makefile(self, _mode):
        return io.BufferedReader(_Rest(self.first, self.sock.makefile('rb', buffering=0)))


def _response(first, sock, *args, **kwargs):
    return http.client.HTTPResponse(_Begun(first, sock), *args, **kwargs)


class _Sending:
    """A connection that waits for the answer until its own last bytes can have arrived. With the 10 s of every call, no
    upload of more than a few MB ended on a line slower than 3.4 Mbit/s: each was given up behind its last byte, sent once
    more from its start, and given up again."""
    sent, began = 0, None
    hand = False    # a report sent by hand: SEND_STALL_S for every block, and HAND_BUFFER until the line shows that it is fast
    full, judged = None, False
    looks = False   # a part of a report on its way: is the server's answer there before the whole body went out (look)

    def request(self, method, url, body=None, headers=None, **more):
        self.looks = isinstance(body, (Throttled, Counted))
        try:
            super().request(method, url, body, headers or {}, **more)
        except _Answered:
            pass   # getresponse reads what it says

    def look(self):
        """The server refuses an upload before it reads it, and then closes the line behind a while. Nobody read that answer while
        the body still went out: a save the server had no room for was sent for 48 s, ended as 'the line was cut' and was sent
        again, seven times (31 Dec 2026)."""
        usual = self.sock.gettimeout()
        try:
            self.sock.settimeout(0)
            first = self.sock.recv(1)
        except OSError:   # nothing there (BlockingIOError, SSLWantReadError), or a dead line: the next send says so
            return
        finally:
            self.sock.settimeout(usual)
        if first:
            self.response_class = functools.partial(_response, first)
            raise _Answered

    def connect(self):
        super().connect()
        if self.hand:
            self.buffer(HAND_BUFFER)

    def buffer(self, size):
        try:
            self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_SNDBUF, size)
        except (OSError, AttributeError):
            pass

    def send(self, data):
        if self.looks and self.began is not None and self.sock is not None:
            self.look()
        if self.began is None:
            self.began = time.monotonic()
        elif self.hand and self.sock is not None:
            self.sock.settimeout(SEND_STALL_S)
            now = time.monotonic()
            if self.full is None and self.sent >= 3 * HAND_BUFFER:
                self.full = now, self.sent   # the first bytes only fill the buffers on the way: they show no speed
            elif self.full and not self.judged and self.sent >= self.full[1] + 2 * HAND_BUFFER:
                self.judged = True
                if self.sent - self.full[1] > HAND_FAST_BPS * (now - self.full[0]):
                    self.buffer(SEND_BUFFER)
        elif self.sent > UPLOAD_BLOCKSIZE and self.sock is not None and isinstance(self.timeout, (int, float)):
            self.sock.settimeout(max(self.timeout, SEND_STALL_S))
        super().send(data)
        if isinstance(data, (bytes, bytearray, memoryview)):
            self.sent += len(data)

    def getresponse(self):
        if self.sock is not None and isinstance(self.timeout, (int, float)):
            usual = max(self.timeout, SEND_STALL_S) if self.sent > UPLOAD_BLOCKSIZE else self.timeout
            self.sock.settimeout(usual + drain_s(self.sent, time.monotonic() - (self.began or 0), HAND_BUFFER if self.hand else None))
        return super().getresponse()


class _HTTPConnection(_Sending, http.client.HTTPConnection):
    def __init__(self, *args, hand=False, **kwargs):
        self.hand = hand
        kwargs.setdefault('blocksize', UPLOAD_BLOCKSIZE)
        super().__init__(*args, **kwargs)
        self._create_connection = connect


class _HTTPSConnection(_Sending, roots.Connection):
    def __init__(self, *args, hand=False, **kwargs):
        self.hand = hand
        kwargs.setdefault('blocksize', UPLOAD_BLOCKSIZE)
        super().__init__(*args, **kwargs)
        self._create_connection = connect


class _HTTPHandler(urllib.request.HTTPHandler):
    def http_open(self, req):
        return self.do_open(_HTTPConnection, req, hand=by_hand(req))


class _HTTPSHandler(roots.Handler):
    def https_open(self, req):
        return self.do_open(_HTTPSConnection, req, context=self._context, hand=by_hand(req))


class SlowLine(OSError):
    """The upload ended itself with bytes left: the server keeps nothing of half a file (files.receive), so the whole goes later
    without coming twice."""


class Counted:
    """The zip of a report, read in small blocks and counted; it can go back to its start (_open's 'slow down').
    hand: a report sent by hand (report.Hand): told(sent, total) hears what was handed to the line, limit(sent, total,
    seconds) says why the upload ends here, or ''. Without it a zip of the queue: it stands back while one by hand goes
    out and ends after ZIP_END_S."""
    BLOCK = 64 * 1024

    def __init__(self, handle, total, hand=None, clock=time.monotonic, sleep=time.sleep):
        self.handle, self.total, self.hand = handle, total, hand
        self.clock, self.sleep = clock, sleep
        self.sent, self.began = 0, None

    def tell(self):
        return self.handle.tell()

    def seek(self, at):
        self.sent, self.began = at, None
        return self.handle.seek(at)

    def ending(self, seconds):
        if self.hand is not None:
            return self.hand.limit(self.sent, self.total, seconds)
        return f'not through after {ZIP_END_S // 60} minutes' if seconds > ZIP_END_S else ''

    def read(self, size=-1):
        if self.began is None:
            self.began = self.clock()
        if self.hand is not None:
            self.hand.told(self.sent, self.total)
        why = self.ending(self.clock() - self.began) if self.sent < self.total else ''
        if why:
            raise SlowLine(why)
        block = self.BLOCK if size is None or size < 0 else min(size, self.BLOCK)
        if self.hand is None and report.BY_HAND.going():
            self.sleep(Throttled.HOLD_GAP_S)
            block = min(block, Throttled.HOLD_BLOCK)
        rate = self.hand.rate if self.hand is not None else 0
        data = self.handle.read(min(block, max(1024, rate // 4)) if rate else block)
        self.sent += len(data)
        if rate:   # a test's slow line
            self.sleep(max(0.0, self.began + self.sent / rate - self.clock()))
        return data


def by_hand(request):
    """Whether the request's body is the zip of a report sent by hand."""
    return isinstance(request.data, Counted) and request.data.hand is not None


class Throttled:
    """A file read at most `rate` bytes a second, in small blocks (http.client sends a file body by reading it): an
    upload beside a running game keeps the player's line free. hold() is asked before every block: '' (go on), or why
    it waits; then a few bytes go every HOLD_GAP_S (the server gives a connection without one up after 30 s). What
    hold() raises ends the upload. A report sent by hand goes first: every upload of this kind is one of the launcher's
    own and stands back while it goes out (report.BY_HAND)."""
    HOLD_GAP_S = 2.0
    HOLD_BLOCK = 64

    def __init__(self, handle, rate, clock=time.monotonic, sleep=time.sleep, hold=None):
        self.handle = handle
        self.hold = hold
        self.rate = max(1024, int(rate))
        self.clock = clock
        self.sleep = sleep
        self.started = None
        self.done = 0

    def read(self, size=-1):
        if self.hold is not None and self.hold() or report.BY_HAND.going():
            self.sleep(self.HOLD_GAP_S)
            self.started, self.done = None, 0   # no burst afterwards for the time it waited
            return self.handle.read(self.HOLD_BLOCK if size is None or size < 0 else min(size, self.HOLD_BLOCK))
        if self.started is None:
            self.started = self.clock()
        block = max(1024, self.rate // 8)
        data = self.handle.read(block if size is None or size < 0 else min(size, block))
        self.done += len(data)
        wait = self.started + self.done / self.rate - self.clock()
        if wait > 0:
            self.sleep(wait)
        return data


class MasterError(Exception):
    """The server's error (code, why, HTTP status), or code 'unreachable' / a local check with status 0."""

    def __init__(self, code, why='', status=0):
        super().__init__(f'{code}: {why}' if why else code)
        self.code = code
        self.why = why
        self.status = status

    @property
    def slow_down(self):
        """True for the server's 'too many requests from your address; slow down': the same request is taken a little later."""
        return self.code == 'rate_limited' and self.why.endswith(SLOW_DOWN)


def normalize_base_url(text):
    """'http://host:47100' for 'host' or 'host:port'; a URL with a scheme is kept as given (a reverse proxy's
    'https://master.example.org/x4mp'), less a trailing slash. None for anything that is not http(s) with a host."""
    if not isinstance(text, str) or not text.strip():
        return None
    value = text.strip()
    if '://' not in value:
        host, separator, port = value.rpartition(':')
        if not separator:
            host = value
            port = str(DEFAULT_PORT)
        if not port.isdigit() or not host:
            return None
        value = f'http://{host}:{port}'
    parts = urllib.parse.urlsplit(value)
    if parts.scheme not in ('http', 'https') or not parts.hostname:
        return None
    if parts.query or parts.fragment:
        return None
    try:
        parts.port
    except ValueError:
        return None
    return urllib.parse.urlunsplit((parts.scheme, parts.netloc, parts.path.rstrip('/'), '', ''))


def _from_master_file(data):
    """The base URL a master.json names: {"url": ...}, {"master": "host[:port]"} or {"host": ..., "port": ...}."""
    if not isinstance(data, dict):
        return None
    for key in ('url', 'master'):
        if isinstance(data.get(key), str):
            return normalize_base_url(data[key])
    host = data.get('host')
    if isinstance(host, str) and host:
        port = data.get('port', DEFAULT_PORT)
        if isinstance(port, int) and 0 < port < 65536:
            return normalize_base_url(f'{host}:{port}')
    return None


def master_url(kit_dir=None, env=os.environ):
    """The master's base URL: the environment variable X4MP_MASTER, else master.json beside the kit, else None.

    Without kit_dir the kit is the folder holding this checkout (a release kit's repo/ folder), and only when it is
    one (release.json beside it): a development checkout never picks up a stray master.json from its parent."""
    configured = env.get(ENVIRONMENT_VARIABLE, '') if env is not None else ''
    if configured.strip():
        return normalize_base_url(configured)
    if kit_dir is None:
        kit = ROOT.parent
        if not (kit / RELEASE_FILE).is_file():
            return None
    else:
        kit = Path(kit_dir)
    try:
        data = json.loads((kit / MASTER_FILE).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return None
    return _from_master_file(data)


def _add_x4_build(body):
    """This PC's X4 build ('x4-<number>', game.local_build) into a create / join body: the master refuses a joiner whose
    build differs from the host's (bug-join-12, 15 Dec: release-only admission let 9.00 and the hotfix into one game).
    Nothing when no installation was verified in this process; an older master ignores the field."""
    build = x4game.local_build()
    if build:
        body['x4'] = build


def _segment(value):
    return urllib.parse.quote(str(value), safe='')


def _file_sha256(path):
    digest = hashlib.sha256()
    with Path(path).open('rb') as handle:
        while True:
            block = handle.read(CHUNK)
            if not block:
                break
            digest.update(block)
    return digest.hexdigest()


class MasterClient:
    def __init__(self, base_url, timeout=10):
        self.base_url = normalize_base_url(base_url)
        if self.base_url is None:
            raise ValueError(f'not a master URL: {base_url!r}')
        self.timeout = timeout
        self.ssl_context = roots.trusted()
        if net_fast():
            self._opener = urllib.request.build_opener(_HTTPHandler(), _HTTPSHandler(context=self.ssl_context))
        else:
            self._opener = urllib.request.build_opener(roots.Handler(context=self.ssl_context))
        self._echo = None
        self.refused_at = None   # when the server last said 'slow down' to this client (crowded)
        self.by_hand = None      # report.Hand: the next report (send_report) is one the player sent by hand
        self.while_busy = None   # while_busy(seconds): True once they are over and a refused request may be asked again
        self.on_refused = None   # called at every 'slow down', on the thread that asked (netplay.Refusals)

    # ---- plumbing ----------------------------------------------------------------------------------------------

    def url(self, path, query=None):
        """The full URL of an API path ('/games/g1/join') on this base URL, prefix included."""
        text = self.base_url + API_PREFIX + path
        if query:
            text += '?' + urllib.parse.urlencode(query)
        return text

    def _request(self, method, path, body=None, auth=None, query=None, headers=None, data=None):
        if body is not None:
            data = json.dumps(body).encode('utf-8')
        request = urllib.request.Request(self.url(path, query), data=data, method=method)
        request.add_header('User-Agent', USER_AGENT)
        request.add_header('Accept', 'application/json')
        if body is not None:
            request.add_header('Content-Type', 'application/json')
        if auth:
            request.add_header(AUTH_HEADER, auth)
        for name, value in (headers or {}).items():
            request.add_header(name, value)
        return request

    def _open(self, request, timeout=None):
        """_open_once, asked again after a wait while the server says 'slow down' (SLOW_DOWN_WAITS_S, about 12 s in all, then
        BUSY_WAITS_S for as long as while_busy says; each a quarter shorter or longer, so that the players of one address do
        not come back together). A file sent as the body starts again where it began; a body that cannot go back is sent
        once."""
        begin = request.data.tell() if hasattr(request.data, 'seek') else None
        waits = SLOW_DOWN_WAITS_S if begin is not None or not hasattr(request.data, 'read') else ()
        for wait in waits:
            try:
                return self._open_once(request, timeout)
            except MasterError as error:
                if not error.slow_down:
                    raise
                self.refused_at = time.monotonic()
            time.sleep(wait * random.uniform(0.75, 1.25))
            if begin is not None:
                request.data.seek(begin)
        longer = itertools.chain(BUSY_WAITS_S, itertools.repeat(BUSY_WAITS_S[-1])) if waits and self.while_busy else ()
        for wait in longer:
            try:
                return self._open_once(request, timeout)
            except MasterError as error:
                if not error.slow_down or not self.while_busy(wait * random.uniform(0.75, 1.25)):
                    raise
                self.refused_at = time.monotonic()
            if begin is not None:
                request.data.seek(begin)
        return self._open_once(request, timeout)

    def crowded(self):
        """True while several launchers behind this address ask more than the server takes, as far as this client was told: the
        lobby's watch and the steps then leave the server's few answers to what a start waits for."""
        return self.refused_at is not None and time.monotonic() - self.refused_at < CROWDED_S

    def _open_once(self, request, timeout=None):
        """The response of a 2xx answer; MasterError for an error answer or none at all. Every answer's Date header goes
        to the master's clock estimate (armclock: the common load second by this PC's clock)."""
        sent = time.monotonic()
        try:
            response = self._opener.open(request, timeout=timeout or self.timeout)
            armclock.note_answer(self.base_url, sent, time.monotonic(), getattr(response, 'headers', None))
            return response
        except urllib.error.HTTPError as error:
            armclock.note_answer(self.base_url, sent, time.monotonic(), getattr(error, 'headers', None))
            try:
                raw = error.read(ANSWER_MAX + 1)
            except (OSError, AttributeError, http.client.HTTPException):
                raw = b''
            finally:
                error.close()
            answer = self._error(error.code, raw)
            if answer.slow_down and self.on_refused is not None:
                self.on_refused()
            raise answer from None
        except (urllib.error.URLError, OSError, http.client.HTTPException, ValueError) as error:
            reason = getattr(error, 'reason', error)
            raise MasterError('slow_line' if isinstance(reason, SlowLine) else 'unreachable', str(reason), 0) from error

    @staticmethod
    def _error(status, raw):
        try:
            answer = json.loads(raw.decode('utf-8'))
        except (UnicodeDecodeError, ValueError):
            answer = None
        if isinstance(answer, dict) and isinstance(answer.get('error'), str):
            return MasterError(answer['error'], str(answer.get('why') or ''), status)
        # Not the master's JSON: a proxy's or a web server's page. Its first line is enough for a log.
        text = raw[:ERROR_TEXT_MAX].decode('utf-8', 'replace').strip().splitlines()
        return MasterError(f'http_{status}', text[0] if text else '', status)

    @staticmethod
    def _answer(status, raw):
        if len(raw) > ANSWER_MAX:
            raise MasterError('bad_answer', 'the answer is too large', status)
        try:
            answer = json.loads(raw.decode('utf-8'))
        except (UnicodeDecodeError, ValueError):
            raise MasterError('bad_answer', 'the answer is not JSON', status) from None
        if not isinstance(answer, dict):
            raise MasterError('bad_answer', 'the answer is not a JSON object', status)
        if answer.get('ok') is not True:
            raise MasterError(str(answer.get('error') or 'error'), str(answer.get('why') or ''), status)
        return answer

    def _call(self, method, path, body=None, auth=None, query=None, timeout=None, patient=True):
        request = self._request(method, path, body=body, auth=auth, query=query)
        response = (self._open if patient else self._open_once)(request, timeout)
        try:
            with response:
                raw = response.read(ANSWER_MAX + 1)
        except (OSError, http.client.HTTPException) as error:
            raise MasterError('unreachable', str(error), 0) from error
        return self._answer(response.status, raw)

    # ---- the API -----------------------------------------------------------------------------------------------

    def health(self):
        """{version, games, relays, uptime_s, echo_port}. The answer is kept (health_seen) and its echo port taken for
        echo_address: the host's set-up asked /health three times in a row before (resync-net, 18 Dec)."""
        answer = self._call('GET', '/health')
        self.last_health = answer if isinstance(answer, dict) else None
        if self._echo is None and isinstance(answer, dict):
            port = answer.get('echo_port')
            if isinstance(port, int) and 0 < port < 65536:
                self._echo = (urllib.parse.urlsplit(self.base_url).hostname, port)
        return answer

    def health_seen(self):
        """The last /health answer of this client (one asked now when there is none)."""
        answer = getattr(self, 'last_health', None)
        return answer if answer is not None else self.health()

    def clock_probe(self):
        """One timed /health for the clock estimate (armclock.sharpen): its answer's Date is the sample. Asked once: a lost
        probe is only a lost sample, and asking again would spend what the players of one address wait for."""
        return self._call('GET', '/health', timeout=5, patient=False)

    def echo_address(self):
        """(host, port) of the master's UDP echo for nat.public_endpoint(), or None (no health answer, no echo).

        The host is the base URL's: behind a reverse proxy only HTTP is proxied, the echo is the same machine. The
        first good answer is kept."""
        if self._echo is not None:
            return self._echo
        try:
            answer = self.health()
        except MasterError:
            return None
        port = answer.get('echo_port')
        if not isinstance(port, int) or not 0 < port < 65536:
            return None
        self._echo = (urllib.parse.urlsplit(self.base_url).hostname, port)
        return self._echo

    def create_game(self, name, public, release, players_max, session_sha256='', open_slots=(), want='auto',
                    direct=None, lan=None, gamestart='', adaptive=False, pings=None, slot_keys=None, host_starts=True,
                    host_slot=1, continues=None, host_name='', slot_names=None, new_slots=(), rejoin_slots=(), vlan=None,
                    session_pending=False, manifest=None, report_save=True):
        """{game_id, code, secret, host_ticket, slot} (and host_slot from a master since 7 Dec). gamestart: the session's start, for the public list (a master
        before 26 Nov leaves it out). adaptive: the session can run the adaptive window, so the master's relay may run it
        (a master before 1 Dec ignores it and runs the fixed window; its start then does not say adaptive).
        slot_keys: a continued game's {slot: key of its player's chat name} (savedgames.name_key; a master before 1 Dec
        leaves it out and gives the slots in join order). host_starts: a full game waits for the host's Start (a master
        before 1 Dec starts a full game by itself, as it did). host_slot: a continued game hosted by its player K
        (hostslot, 7 Dec; slot_keys may then name slot 1); a master before 7 Dec ignores it, answers no host_slot and
        has the host in slot 1 (the launcher then plays player 1, as before).
        continues: {game_id, secret} of the game this one restarts after a desync (0.26.3): the master gives it that
        game's code if it can. A master that answers rejoin: 1 takes it and POST .../resync (resync()); an older master
        ignores it and gives a new code.
        host_name, slot_names, new_slots (9 Dec, slot select): the host's chat name, a continued game's {slot: name of the
        player who last played it} and its slots that are new players, for every player's lobby (an older master
        ignores them: the joiners then see no names).
        vlan: this PC's virtual-LAN addresses and ports ({candidates, udp_port, tcp_port, kinds}; docs/NETPLAY.md "The
        connection path", 16 Dec): a master since then gives them to every joiner with its ticket; an older one ignores
        them (the game runs direct or on its relay, as before)."""
        body = {'name': name, 'public': bool(public), 'release': release, 'players_max': players_max,
                'session_sha256': session_sha256 or '', 'open_slots': list(open_slots), 'want': want, 'direct': direct,
                'lan': lan}
        if session_pending:
            body['session_pending'] = True
        if manifest is not None:
            body['manifest'] = dict(manifest)
        if gamestart:
            body['gamestart'] = gamestart
        if adaptive:
            body['adaptive'] = True
        if pings:
            body['pings'] = dict(pings)   # {region: ms} to the relay sites (master/sites.py)
        if slot_keys:
            body['slot_keys'] = dict(slot_keys)
        if host_starts:
            body['host_starts'] = True
        if host_slot != 1:
            body['host_slot'] = int(host_slot)
        if continues:
            body['continues'] = {'game_id': continues['game_id'], 'secret': continues['secret']}
        if host_name:
            body['host_name'] = host_name
        if slot_names:
            body['slot_names'] = {str(slot): str(text) for slot, text in slot_names.items()}
        if new_slots:
            body['new_slots'] = sorted(int(slot) for slot in new_slots)
        if rejoin_slots:   # a join game (sync-4): joined again while it runs; a master that answers rejoin_slots: 1 takes it
            body['rejoin_slots'] = sorted(int(slot) for slot in rejoin_slots)
        if vlan:
            body['vlan'] = dict(vlan)
        if report_save is False:
            body['report_save'] = False
        _add_x4_build(body)
        return self._call('POST', '/games', body=body)

    def upload(self, game_id, secret, name, path, sha256=None):
        """Streams a file to the game ({name, size, sha256}); MasterError('upload_mismatch') if the server stored
        something else. Optional precomputed `sha256` avoids re-reading the file from disk before streaming."""
        path = Path(path)
        size = path.stat().st_size
        digest = str(sha256).lower() if sha256 else _file_sha256(path)
        headers = {'Content-Type': 'application/octet-stream', 'Content-Length': str(size), SHA256_HEADER: digest}
        with path.open('rb') as handle, savereport.upload():   # no piece of a report beside it
            request = self._request('PUT', f'/games/{_segment(game_id)}/files/{_segment(name)}', auth=secret,
                                    headers=headers, data=handle)
            response = self._open(request)
            try:
                with response:
                    raw = response.read(ANSWER_MAX + 1)
            except (OSError, http.client.HTTPException) as error:
                raise MasterError('unreachable', str(error), 0) from error
        answer = self._answer(response.status, raw)
        if answer.get('sha256') != digest or answer.get('size') != size:
            raise MasterError('upload_mismatch', 'the server stored other bytes than were sent', response.status)
        return answer

    def receiving(self, game_id, secret, name):
        """True while the server is still taking in an earlier upload of `name`. Asked with one byte that is not the file (the
        sum given with it says so): the answer is 'busy' then, else 'bad_sha256', and nothing is kept of it."""
        headers = {'Content-Type': 'application/octet-stream', 'Content-Length': '1', SHA256_HEADER: '0' * 64}
        request = self._request('PUT', f'/games/{_segment(game_id)}/files/{_segment(name)}', auth=secret, headers=headers, data=b'x')
        try:
            self._open(request).close()
        except MasterError as error:
            if error.code == 'unreachable' or error.slow_down:
                raise
            return error.code == 'busy'
        return False

    def stands(self, game_id, ticket, name, path):
        """True when the game's file `name` at the server is this one, whole (its size and sum; the lobby answer lists them since
        17 Dec, an older master's does not: False)."""
        there = (self.lobby(game_id, ticket, since=0, wait=0).get('files') or {}).get(name) or {}
        return there.get('size') == Path(path).stat().st_size and there.get('sha256') == _file_sha256(Path(path))

    def send_report(self, path, game_id, release, slot, kind, note='', names=False, auto=False, timeout=120,
                    extra=None, rate=None, hold=None):
        """A problem report (lockstep.launcher.report's zip) to POST /reports: {code, size, others}. The game id links
        the reports of one game's players; others: the slots of that game that sent one already. extra: a desync
        report's {part, tick} (a master of an older release ignores them); rate: at most this many bytes a second (a
        desync report sent while the game runs must not take the player's line); hold: Throttled's (with a rate)."""
        path = Path(path)
        size = path.stat().st_size
        digest = _file_sha256(path)
        query = {'game': game_id or '', 'release': release, 'slot': int(slot or 0), 'kind': kind,
                 'names': '1' if names else '0', 'note': note or '', 'auto': '1' if auto else '0'}
        for key in ('part', 'tick'):
            value = (extra or {}).get(key)
            if isinstance(value, int) and not isinstance(value, bool) and value >= 0:
                query[key] = value
        for key in ('player', 'steam_user'):
            val = (extra or {}).get(key)
            if isinstance(val, str) and val.strip():
                query[key] = val.strip()
        headers = {'Content-Type': 'application/zip', 'Content-Length': str(size), SHA256_HEADER: digest}
        hand = self.by_hand
        with path.open('rb') as raw_handle:
            handle = Throttled(raw_handle, rate, hold=hold) if rate else Counted(raw_handle, size, hand)
            request = self._request('POST', '/reports', query=query, headers=headers, data=handle)
            try:
                response = self._open(request, HAND_ANSWER_S if hand is not None else timeout)
                try:
                    with response:
                        raw = response.read(ANSWER_MAX + 1)
                except (OSError, http.client.HTTPException) as error:
                    raise MasterError('unreachable', str(error), 0) from error
            except MasterError as error:
                error.unsure = not rate and handle.sent >= size and not error.status   # all of it is out and no answer: it may be there
                raise
        answer = self._answer(response.status, raw)
        if not isinstance(answer.get('code'), str) or answer.get('size') != size:
            raise MasterError('bad_answer', 'the server did not confirm the report', response.status)
        return answer

    def send_log_part(self, code, token, name, index, count, path, offset, length, total, sha256, info=None, rate=None,
                      timeout=120, hold=None):
        """One part of a report's whole X4 log (report.pack_log's xz: bytes offset..offset+length of `path`) to POST
        /reports/<code>/log: {code, name, index, have, count, complete}. token: the report's log_token (its answer);
        info: the log's mode, start, end, raw and lines, kept by the master; rate: at most this many bytes a second;
        hold: Throttled's (with a rate)."""
        with Path(path).open('rb') as handle:
            handle.seek(offset)
            data = handle.read(length)
        query = {'name': name, 'index': int(index), 'count': int(count), 'bytes': int(total), 'sha256': sha256}
        for key, value in (info or {}).items():
            if isinstance(value, (int, str)) and not isinstance(value, bool):
                query[key] = value
        headers = {'Content-Type': 'application/octet-stream', 'Content-Length': str(len(data)),
                   SHA256_HEADER: hashlib.sha256(data).hexdigest(), LOG_TOKEN_HEADER: token}
        source = io.BytesIO(data)
        request = self._request('POST', f'/reports/{_segment(code)}/log', query=query, headers=headers,
                                data=Throttled(source, rate, hold=hold) if rate else source)
        response = self._open(request, timeout)
        try:
            with response:
                raw = response.read(ANSWER_MAX + 1)
        except (OSError, http.client.HTTPException) as error:
            raise MasterError('unreachable', str(error), 0) from error
        answer = self._answer(response.status, raw)
        if answer.get('index') != int(index) or answer.get('name') != name:
            raise MasterError('bad_answer', 'the server did not confirm the part of the log', response.status)
        return answer

    def has_report_save(self, code, token, sha256, link=False):
        """GET /api/v1/reports/<code>/save?sha256=<hex>[&link=1]: checks whether the master already holds the
        deduplicated save; with link=True, links the report's replay-bundle.json in the same request."""
        query = {'sha256': str(sha256).lower()}
        if link:
            query['link'] = '1'
        headers = {LOG_TOKEN_HEADER: token}
        request = self._request('GET', f'/reports/{_segment(code)}/save', query=query, headers=headers)
        response = self._open(request)
        try:
            with response:
                raw = response.read(ANSWER_MAX + 1)
        except (OSError, http.client.HTTPException) as error:
            raise MasterError('unreachable', str(error), 0) from error
        answer = self._answer(response.status, raw)
        if not isinstance(answer.get('have'), bool):
            raise MasterError('bad_answer', 'the server did not confirm whether it has the save', response.status)
        return answer

    def send_save_part(self, code, token, kind, index, count, path, offset, length, total, whole_sha, rate=None,
                       timeout=120):
        """One part of a report's replay file (save, journal, recipe, session, relay_log) to
        POST /reports/<code>/save: {code, kind, index, have, count, complete[, already_have]}."""
        with Path(path).open('rb') as handle:
            handle.seek(offset)
            data = handle.read(length)
        query = {'kind': str(kind), 'index': int(index), 'count': int(count),
                 'bytes': int(total), 'sha256': str(whole_sha).lower()}
        headers = {'Content-Type': 'application/octet-stream', 'Content-Length': str(len(data)),
                   SHA256_HEADER: hashlib.sha256(data).hexdigest(), LOG_TOKEN_HEADER: token}
        source = io.BytesIO(data)
        request = self._request('POST', f'/reports/{_segment(code)}/save', query=query, headers=headers,
                                data=Throttled(source, rate) if rate else source)
        response = self._open(request, timeout)
        try:
            with response:
                raw = response.read(ANSWER_MAX + 1)
        except (OSError, http.client.HTTPException) as error:
            raise MasterError('unreachable', str(error), 0) from error
        answer = self._answer(response.status, raw)
        if answer.get('kind') != kind:
            raise MasterError('bad_answer', 'the server did not confirm the replay part', response.status)
        return answer

    def game_reports(self, game_id):
        """[{slot, kind, age_s}]: the reports the players of a game sent in the last day (no codes)."""
        answer = self._call('GET', f'/reports/game/{_segment(game_id)}')
        rows = answer.get('reports')
        return rows if isinstance(rows, list) else []

    def games(self, release):
        """The public games, newest first: [{game_id, name, release, compatible, players, players_max, ...}]."""
        answer = self._call('GET', '/games', query={'release': release})
        games = answer.get('games')
        if not isinstance(games, list):
            raise MasterError('bad_answer', 'no game list', 200)
        return games

    def code(self, code):
        """One game by its join code (public or private). A text that is no join code fails here, unsent."""
        normalized = normalize_code(code)
        if normalized is None:
            raise MasterError('bad_code', 'That is not a join code (8 letters and digits, like K7QX-3FNA).', 0)
        return self._call('GET', f'/codes/{_segment(normalized)}')

    def join(self, game_id, release, code=None, name_key=None, name='', launcher='', beat_s=None, slot=None,
             start=None, fresh=False):
        """{ticket, slot, files: {name: {size, sha256}}}; 409 incompatible / full / started. name_key: the key of this
        player's chat name (savedgames.name_key): a continued game gives it the slot it had, when that one is free.
        name: the chat name itself, shown in every player's lobby (9 Dec; an older master ignores it).
        launcher: this launcher's id (netplay.Flow.launcher_id): a join of it retakes a slot an earlier join of it holds;
        beat_s: its heartbeat period before its ready (a master frees a silent joiner's slot after 3 missed beats);
        an older master ignores both (lobbyfix-3, 12 Dec). slot: the slot this player played in a running join game
        (the join resync, sync-4): given back when it is free; the answer's late: true says the game runs.
        start: optional per-joiner gamestart id (Step 5); fresh: True to start fresh instead of reclaiming old slot."""
        body = {'release': release}
        if slot:
            body['slot'] = int(slot)
        if start:
            body['start'] = str(start)
        if fresh:
            body['fresh'] = True
        if launcher:
            body['launcher'] = launcher
        if beat_s:
            body['beat_s'] = beat_s
        if code is not None:
            body['code'] = normalize_code(code) or code
        if name_key:
            body['name_key'] = name_key
        if name:
            body['name'] = name
        _add_x4_build(body)
        return self._call('POST', f'/games/{_segment(game_id)}/join', body=body)

    def take_slot(self, game_id, ticket, slot):
        """{slot}: before the start this joiner moves to another free slot (9 Dec, slot select); 409 taken / started;
        an older master answers 404 (no such call)."""
        return self._call('POST', f'/games/{_segment(game_id)}/slot', body={'ticket': ticket, 'slot': int(slot)},
                          auth=ticket)

    def move(self, game_id, secret, slot, to):
        """{moved}: before the start the host puts the joiner of `slot` into slot `to`, swapping with a joiner there
        (slotui-1, 11 Dec; a master whose lobby answer says host_move). 409 started / host / taken."""
        return self._call('POST', f'/games/{_segment(game_id)}/move', body={'secret': secret, 'slot': int(slot),
                                                                            'to': int(to)}, auth=secret)

    def lobby(self, game_id, ticket, since=0, wait=25):
        """The long poll: {stamp, state, players, start}. The server holds it at most 25 s; this waits that long plus
        the normal timeout (wait is the server's hold, not a query field: the API table has none)."""
        query = {'ticket': ticket, 'since': since}
        return self._call('GET', f'/games/{_segment(game_id)}/lobby', auth=ticket, query=query,
                          timeout=wait + self.timeout)

    def ready(self, game_id, ticket, pings=None, page=False, card=None):
        """page: this player's X4 shows the Multiplayer page already (a master since 9 Dec then sets the load second a
        few seconds after the start once every player said so; an older master ignores the field). card: this player's
        custom start card (customstarts; a master since 17 Dec passes it to the host, its lobby answer says 'cards'; an
        older master ignores the field; NO_CARD: none from now on, a pick taken back)."""
        body = {'ticket': ticket, 'ready': True}
        if pings:
            body['pings'] = dict(pings)   # {region: ms} to the relay sites (master/sites.py)
        if page:
            body['page'] = True
        if card is NO_CARD:
            body['card'] = None
        elif card is not None:
            body['card'] = card
        return self._call('POST', f'/games/{_segment(game_id)}/ready', body=body, auth=ticket)

    def turn_credentials(self, game_id, secret):
        """POST /games/<id>/turn: request short-lived Cloudflare TURN credentials and peer IPs for the host."""
        return self._call('POST', f'/games/{_segment(game_id)}/turn', body={'secret': secret}, auth=secret)

    def start(self, game_id, secret, stand_in=(), page=False, reached=(), open_slots=(), turn=None):
        """stand_in: a continued game's slots nobody joined (the host's relay stands in for them; a direct game only).
        open_slots: unfilled lobby slots promoted to dormant hot-join slots at Start time (seamless hot-join; an older
        master ignores it).
        page: the host's X4 shows the Multiplayer page (as ready's page; an older master ignores it).
        reached: the reach keys of the joiners that checked in at this PC's lobby before the start (16 Dec, "The
        connection path": a master since then runs the game on this PC's relay when every joiner did; an older one
        ignores them).
        turn: optional {'host': ipv4, 'port': int} Cloudflare TURN relayed endpoint allocated by the host."""
        body = {'secret': secret}
        if page:
            body['page'] = True
        if reached:
            body['reached'] = sorted(str(key) for key in reached)
        if open_slots:
            body['open_slots'] = sorted(int(slot) for slot in open_slots)
        if stand_in:
            body['stand_in'] = sorted(int(slot) for slot in stand_in)
        if isinstance(turn, dict) and turn.get('host') and turn.get('port'):
            body['turn'] = {'host': str(turn['host']), 'port': int(turn['port'])}
        return self._call('POST', f'/games/{_segment(game_id)}/start', body=body, auth=secret)

    def heartbeat(self, game_id, auth, tick=0, state='lobby'):
        """auth is the host's secret or a player's ticket; it travels in X-X4MP-Auth only (the body would have to
        name which of the two it is)."""
        return self._call('POST', f'/games/{_segment(game_id)}/heartbeat', body={'tick': tick, 'state': state},
                          auth=auth)

    def step(self, game_id, ticket, step):
        """A joiner's step for the host's page ({what, done, bytes, why}; a master before 1 Dec answers not_found)."""
        return self._call('POST', f'/games/{_segment(game_id)}/step', body={'ticket': ticket, 'step': dict(step)}, auth=ticket)

    def leave(self, game_id, ticket, step=None):
        """step: why a joiner leaves before the start (restart: X4 starts again for the game; error: the join failed),
        shown on the host's page for a few minutes (a master before 1 Dec ignores it)."""
        body = {'ticket': ticket}
        if step:
            body['step'] = dict(step)
        return self._call('POST', f'/games/{_segment(game_id)}/leave', body=body, auth=ticket)

    def kick(self, game_id, secret, slot):
        """The host removes the player of `slot` (a master before 0.26.3 answers not_found)."""
        return self._call('POST', f'/games/{_segment(game_id)}/kick', body={'secret': secret, 'slot': int(slot)}, auth=secret)

    def resync(self, game_id, secret, info='', slot=None):
        """After a desync the host restarts the game for everyone (or resyncs one slot in place when `slot` is set):
        a relay-mode game's relay hears 'resync <info>' or 'resync-slot K <info>' (info: up to 120 of 0-9 a-f : , -).
        Only a master whose create answered rejoin: 1 has it (an older one answers not_found)."""
        body = {'secret': secret, 'info': info}
        if slot is not None:
            body['slot'] = int(slot)
        return self._call('POST', f'/games/{_segment(game_id)}/resync', body=body, auth=secret)

    def delete(self, game_id, secret, over=False):
        """over: the game that was to go on from this one after a Resync could not be opened. A lookup of its code says so (a
        master before 0.29.5 answers not_found: this game has ended there)."""
        return self._call('DELETE', f'/games/{_segment(game_id)}', body={'secret': secret, **({'over': True} if over else {})},
                          auth=secret)

    def probe(self, udp_port, tcp_port, nonce):
        """{tcp, ip}: the master connects to this PC's public IP; nat.reachable() listens for the UDP half."""
        return self._call('POST', '/probe', body={'udp_port': udp_port, 'tcp_port': tcp_port, 'nonce': nonce})

    # ---- downloads ---------------------------------------------------------------------------------------------

    def download(self, game_id, ticket, name, dest, sha256, size, progress=None):
        """Fetches a game file into dest and returns dest as a Path.

        Bytes land in <dest>.part; a .part left by an interrupted download is continued with Range. Before the
        rename the size and sha-256 must equal what the join answer announced, else the .part is deleted and
        MasterError('download_mismatch') is raised (a resumed download that fails is first tried once from the
        start). A dest that already holds the announced bytes is returned at once. progress(done_bytes, total_bytes)
        is called as bytes arrive. A broken connection keeps the .part for the next call: MasterError('unreachable')."""
        dest = Path(dest)
        expected = sha256.lower()
        if dest.is_file() and dest.stat().st_size == size and _file_sha256(dest) == expected:
            return dest
        dest.parent.mkdir(parents=True, exist_ok=True)
        part = dest.with_name(dest.name + '.part')
        for attempt in range(2):
            try:
                resumed, got_sha = self._fetch(game_id, ticket, name, part, size, progress)
            except MasterError as error:
                if error.code == 'download_mismatch':
                    part.unlink(missing_ok=True)      # the server sent too much: nothing of it is worth resuming
                raise
            actual_sha = got_sha if (got_sha is not None and not resumed) else _file_sha256(part)
            if part.stat().st_size == size and actual_sha == expected:
                os.replace(part, dest)
                return dest
            part.unlink()
            if not resumed or attempt:
                break
        raise MasterError('download_mismatch', f'{name}: the bytes do not match the announced size and sha-256', 0)

    def _fetch(self, game_id, ticket, name, part, size, progress):
        """Fills part up to size bytes; returns (resumed, inline_sha256_or_None)."""
        have = part.stat().st_size if part.is_file() else 0
        if have > size:
            part.unlink()
            have = 0
        if part.is_file() and have == size:
            return True, None
        headers = {'Range': f'bytes={have}-'} if have else {}
        request = self._request('GET', f'/games/{_segment(game_id)}/files/{_segment(name)}', auth=ticket,
                                headers=headers)
        try:
            response = self._open(request)
        except MasterError as error:
            if error.status == HTTP_RANGE_NOT_SATISFIABLE and have:
                return True, None  # the .part already holds everything the server has; the check decides
            raise
        with response:
            if have and response.status != HTTP_PARTIAL:
                have = 0           # the server sent the whole file instead of the range
            elif have and not response.headers.get('Content-Range', '').startswith(f'bytes {have}-'):
                raise MasterError('bad_answer', 'the server answered another range', response.status)
            resumed = bool(have)
            got_sha = self._copy(response, part, have, size, progress)
        return resumed, got_sha

    @staticmethod
    def _copy(response, part, have, size, progress):
        mode = 'ab' if have else 'wb'
        digest = hashlib.sha256() if not have else None
        with part.open(mode) as out:
            while have < size:
                try:
                    block = response.read(min(CHUNK, size - have + 1))
                except (OSError, http.client.HTTPException) as error:
                    raise MasterError('unreachable', f'the download broke off after {have} bytes: {error}', 0) from error
                if not block:
                    break
                if have + len(block) > size:
                    raise MasterError('download_mismatch', 'the server sent more bytes than announced', response.status)
                out.write(block)
                if digest is not None:
                    digest.update(block)
                have += len(block)
                if progress is not None:
                    progress(have, size)
        if have < size:
            raise MasterError('unreachable', f'the download broke off after {have} of {size} bytes', 0)
        return digest.hexdigest() if digest is not None else None
