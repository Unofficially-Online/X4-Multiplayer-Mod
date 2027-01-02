"""Discord Rich Presence for the mod (pure Python stdlib, zero external dependencies).

Talks directly to Discord's local IPC endpoint (Windows named pipe ``\\\\.\\pipe\\discord-ipc-0..9`` via Win32
overlapped I/O with hard timeouts; Linux/macOS Unix domain socket ``discord-ipc-0..9``). Fails silently when
Discord is closed, unavailable, or disabled (``X4LS_DISCORD_RPC=0``).

Privacy invariant: never sends private IP addresses, ports, passwords, relay tokens, or private join codes to
Discord. Session/party identifiers are one-way SHA-256 hashes.
"""
import atexit
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
import re
import socket
import struct
import sys
import threading
import time
import uuid

from .modname import MOD_NAME

DEFAULT_CLIENT_ID = '1583998400695767183'
ENV_ENABLED = 'X4LS_DISCORD_RPC'
ENV_CLIENT_ID = 'X4LS_DISCORD_CLIENT_ID'

OP_HANDSHAKE = 0
OP_FRAME = 1
OP_CLOSE = 2
OP_PING = 3
OP_PONG = 4

MIN_UPDATE_INTERVAL_S = 5.0
RECONNECT_BACKOFF_S = 30.0
IPC_TIMEOUT_S = 0.5
MAX_IPC_SLOTS = 10
MAX_FRAME_BYTES = 1024 * 1024
MAX_TEXT_LEN = 128

LARGE_IMAGE_KEY = 'x4_online'   # the picture's name at Discord
LARGE_IMAGE_TEXT = MOD_NAME

_PRESENCE_LINE_RE = re.compile(r'PRESENCE_STATE\s+activity=([^\r\n]+?)\s+sector=([^\r\n]+)')

_IPV4_RE = re.compile(r'\b(?:\d{1,3}\.){3}\d{1,3}(?::\d{1,5})?\b')
_IPV6_RE = re.compile(r'\b(?:[0-9a-fA-F]{0,4}:){2,7}[0-9a-fA-F]{0,4}\b')
_URL_RE = re.compile(r'https?://\S+', re.IGNORECASE)
_CODE_RE = re.compile(r'\b(?:code|join|token|pass(?:word)?)\s*[:=]\s*\S+', re.IGNORECASE)
_HEX_SECRET_RE = re.compile(r'\b[0-9a-fA-F]{16,}\b')
_CTRL_RE = re.compile(r'[\x00-\x1f\x7f]+')


def is_enabled(environ=None):
    """True unless X4LS_DISCORD_RPC explicitly disables Discord Rich Presence."""
    env = os.environ if environ is None else environ
    raw = str(env.get(ENV_ENABLED, '1')).strip().lower()
    return raw not in ('0', 'false', 'off', 'no')


def client_id(environ=None):
    """Discord Application ID (X4LS_DISCORD_CLIENT_ID override or DEFAULT_CLIENT_ID)."""
    env = os.environ if environ is None else environ
    raw = str(env.get(ENV_CLIENT_ID, '')).strip()
    return raw if raw.isdigit() else DEFAULT_CLIENT_ID


def hash_session_id(session_id):
    """Deterministic privacy-safe anonymous party id (never leaks raw token, code, or IP)."""
    raw = str(session_id or '').strip()
    if not raw:
        return ''
    return 'x4_' + hashlib.sha256(('x4online:party:' + raw).encode('utf-8')).hexdigest()[:24]


def scrub_text(text, limit=MAX_TEXT_LEN):
    """Remove control characters and redact accidental IPs, URLs, tokens, or join codes."""
    clean = str(text or '')
    clean = _CTRL_RE.sub(' ', clean)
    clean = _URL_RE.sub('', clean)
    clean = _IPV4_RE.sub('', clean)
    clean = _IPV6_RE.sub('', clean)
    clean = _CODE_RE.sub('', clean)
    clean = _HEX_SECRET_RE.sub('', clean)
    clean = ' '.join(clean.split())
    if len(clean) > limit:
        clean = clean[:limit - 1].rstrip() + '…'
    return clean


def pack_frame(opcode, payload):
    """Encode one Discord IPC binary frame: little-endian (opcode, length) + UTF-8 JSON."""
    data = json.dumps(payload, separators=(',', ':'), ensure_ascii=True).encode('utf-8')
    return struct.pack('<II', int(opcode), len(data)) + data


def unpack_header(raw):
    """Decode an 8-byte Discord IPC header into (opcode, payload_length)."""
    if len(raw) < 8:
        raise ValueError('short Discord IPC header')
    return struct.unpack('<II', raw[:8])


def parse_presence_line(line):
    """Parse ``[X4LAN] PRESENCE_STATE activity=<label> sector=<name>`` into scrubbed ``(activity, sector)`` or None."""
    if not line or 'PRESENCE_STATE' not in str(line):
        return None
    match = _PRESENCE_LINE_RE.search(str(line))
    if not match:
        return None
    activity = scrub_text(match.group(1), limit=48)
    raw_sector = match.group(2).strip()
    sector = '' if raw_sector in ('', '-') else scrub_text(raw_sector, limit=64)
    if not activity and not sector:
        return None
    return activity, sector


def build_activity(
    phase,
    *,
    role='host',
    company='shared',
    connected=0,
    max_players=0,
    session_id='',
    start_ts=None,
    in_sync=True,
    resyncing=False,
    activity='',
    sector='',
):
    """Build a privacy-safe Discord Rich Presence activity dict for the given X4 MP phase."""
    kind = str(phase or '').strip().lower()
    is_joiner = str(role or '').strip().lower() in ('join', 'joiner', 'client')
    if kind in ('lobby', 'hosting', 'waiting'):
        details = 'In Multiplayer Lobby'
        state = 'Joining Session' if is_joiner else 'Hosting · Waiting for players'
    elif kind in ('joining', 'preparing'):
        details = 'In Multiplayer Lobby'
        state = 'Joining Session' if is_joiner else 'Hosting · Preparing Session'
    elif kind == 'loading':
        details = MOD_NAME
        state = 'Loading Shared Universe'
    elif kind == 'resyncing':
        details = MOD_NAME
        state = 'Resyncing Session'
    elif kind == 'hotjoin':   # everybody reloads because a friend joins (joinwords.py)
        details = MOD_NAME
        state = 'Hotjoin · A friend is joining'
    elif kind == 'playing':
        mode_label = 'Own Companies' if str(company or '').strip().lower() == 'own' else 'Co-op'
        clean_act = scrub_text(activity, limit=48)
        clean_sec = scrub_text(sector, limit=64)
        if clean_act and clean_sec:
            details = f'{clean_act} · {clean_sec}'
        elif clean_act:
            details = f'{clean_act} · {MOD_NAME}'
        elif clean_sec:
            details = f'{MOD_NAME} · {clean_sec}'
        else:
            details = f'{MOD_NAME} · {mode_label}'   # Discord writes 'Playing' above it
        state = 'Resyncing...' if (resyncing or not in_sync) else f'{mode_label} · In Sync'
    else:
        return None

    payload = {
        'details': scrub_text(details),
        'state': scrub_text(state),
        'assets': {
            'large_image': LARGE_IMAGE_KEY,
            'large_text': LARGE_IMAGE_TEXT,
        },
    }
    if kind == 'playing' and start_ts is not None:
        try:
            ts = int(start_ts)
            if ts > 0:
                payload['timestamps'] = {'start': ts}
        except (TypeError, ValueError):
            pass

    try:
        cap = int(max_players or 0)
        cur = int(connected or 0)
    except (TypeError, ValueError):
        cap, cur = 0, 0
    if cap >= 2:
        size_now = max(1, min(cur if cur > 0 else 1, cap))
        party = {'size': [size_now, cap]}
        pid = hash_session_id(session_id or f'slot-party-{cap}')
        if pid:
            party['id'] = pid
        payload['party'] = party
    return payload


def _dedup_key(activity):
    """Normalize an activity dict for deduplication (ignores minor timestamp float noise)."""
    if activity is None:
        return None
    return json.dumps(activity, sort_keys=True, separators=(',', ':'))


# ---- Platform Transports (Windows Named Pipe with Overlapped Timeouts / Unix Domain Socket) ----

if sys.platform == 'win32':
    _GENERIC_READ = 0x80000000
    _GENERIC_WRITE = 0x40000000
    _OPEN_EXISTING = 3
    _FILE_FLAG_OVERLAPPED = 0x40000000
    _INVALID_HANDLE_VALUE = ctypes.c_void_p(-1).value
    _ERROR_IO_PENDING = 997
    _WAIT_OBJECT_0 = 0

    class _OVERLAPPED(ctypes.Structure):
        _fields_ = [
            ('Internal', ctypes.c_void_p),
            ('InternalHigh', ctypes.c_void_p),
            ('Offset', wintypes.DWORD),
            ('OffsetHigh', wintypes.DWORD),
            ('hEvent', wintypes.HANDLE),
        ]

    _kernel32 = ctypes.WinDLL('kernel32', use_last_error=True)
    _kernel32.CreateFileW.argtypes = [
        wintypes.LPCWSTR,
        wintypes.DWORD,
        wintypes.DWORD,
        ctypes.c_void_p,
        wintypes.DWORD,
        wintypes.DWORD,
        wintypes.HANDLE,
    ]
    _kernel32.CreateFileW.restype = wintypes.HANDLE
    _kernel32.CreateEventW.argtypes = [ctypes.c_void_p, wintypes.BOOL, wintypes.BOOL, wintypes.LPCWSTR]
    _kernel32.CreateEventW.restype = wintypes.HANDLE
    _kernel32.WriteFile.argtypes = [
        wintypes.HANDLE,
        ctypes.c_void_p,
        wintypes.DWORD,
        ctypes.POINTER(wintypes.DWORD),
        ctypes.POINTER(_OVERLAPPED),
    ]
    _kernel32.WriteFile.restype = wintypes.BOOL
    _kernel32.ReadFile.argtypes = [
        wintypes.HANDLE,
        ctypes.c_void_p,
        wintypes.DWORD,
        ctypes.POINTER(wintypes.DWORD),
        ctypes.POINTER(_OVERLAPPED),
    ]
    _kernel32.ReadFile.restype = wintypes.BOOL
    _kernel32.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    _kernel32.WaitForSingleObject.restype = wintypes.DWORD
    _kernel32.GetOverlappedResult.argtypes = [
        wintypes.HANDLE,
        ctypes.POINTER(_OVERLAPPED),
        ctypes.POINTER(wintypes.DWORD),
        wintypes.BOOL,
    ]
    _kernel32.GetOverlappedResult.restype = wintypes.BOOL
    _kernel32.CancelIo.argtypes = [wintypes.HANDLE]
    _kernel32.CancelIo.restype = wintypes.BOOL
    _kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
    _kernel32.CloseHandle.restype = wintypes.BOOL


class WindowsPipeTransport:
    """Non-blocking overlapped Win32 named-pipe client for ``\\\\.\\pipe\\discord-ipc-N``."""

    def __init__(self, timeout_s=IPC_TIMEOUT_S):
        self.timeout_ms = max(50, int(timeout_s * 1000))
        self.handle = None

    def connect(self):
        if sys.platform != 'win32':
            return False
        self.close()
        for slot in range(MAX_IPC_SLOTS):
            path = rf'\\.\pipe\discord-ipc-{slot}'
            handle = _kernel32.CreateFileW(
                path,
                _GENERIC_READ | _GENERIC_WRITE,
                0,
                None,
                _OPEN_EXISTING,
                _FILE_FLAG_OVERLAPPED,
                None,
            )
            if handle and handle != _INVALID_HANDLE_VALUE:
                self.handle = handle
                return True
        return False

    def _finish_overlapped(self, ov):
        wait = _kernel32.WaitForSingleObject(ov.hEvent, self.timeout_ms)
        if wait != _WAIT_OBJECT_0:
            _kernel32.CancelIo(self.handle)
            raise TimeoutError('Discord IPC pipe timed out')
        transferred = wintypes.DWORD(0)
        if not _kernel32.GetOverlappedResult(self.handle, ctypes.byref(ov), ctypes.byref(transferred), False):
            raise OSError(ctypes.get_last_error(), 'GetOverlappedResult failed')
        return transferred.value

    def write(self, data):
        if not self.handle:
            raise OSError('Discord pipe not connected')
        buf = ctypes.create_string_buffer(data, len(data))
        written = wintypes.DWORD(0)
        event = _kernel32.CreateEventW(None, True, False, None)
        if not event:
            raise OSError(ctypes.get_last_error(), 'CreateEventW failed')
        try:
            ov = _OVERLAPPED()
            ov.hEvent = event
            ok = _kernel32.WriteFile(self.handle, buf, len(data), ctypes.byref(written), ctypes.byref(ov))
            if not ok:
                err = ctypes.get_last_error()
                if err != _ERROR_IO_PENDING:
                    raise OSError(err, 'WriteFile failed')
                count = self._finish_overlapped(ov)
            else:
                count = written.value
            if count != len(data):
                raise OSError('short write to Discord IPC pipe')
        finally:
            _kernel32.CloseHandle(event)

    def read_exact(self, n):
        if not self.handle:
            raise OSError('Discord pipe not connected')
        chunks = bytearray()
        while len(chunks) < n:
            need = n - len(chunks)
            buf = ctypes.create_string_buffer(need)
            read_n = wintypes.DWORD(0)
            event = _kernel32.CreateEventW(None, True, False, None)
            if not event:
                raise OSError(ctypes.get_last_error(), 'CreateEventW failed')
            try:
                ov = _OVERLAPPED()
                ov.hEvent = event
                ok = _kernel32.ReadFile(self.handle, buf, need, ctypes.byref(read_n), ctypes.byref(ov))
                if not ok:
                    err = ctypes.get_last_error()
                    if err != _ERROR_IO_PENDING:
                        raise OSError(err, 'ReadFile failed')
                    count = self._finish_overlapped(ov)
                else:
                    count = read_n.value
                if count <= 0:
                    raise EOFError('Discord IPC pipe closed')
                chunks.extend(buf.raw[:count])
            finally:
                _kernel32.CloseHandle(event)
        return bytes(chunks)

    def close(self):
        if self.handle:
            try:
                _kernel32.CloseHandle(self.handle)
            except OSError:
                pass
            self.handle = None


def unix_ipc_candidates(environ=None):
    """Candidate Unix socket paths for Discord IPC on Linux/macOS."""
    env = os.environ if environ is None else environ
    bases = []
    for key in ('XDG_RUNTIME_DIR', 'TMPDIR', 'TEMP', 'TMP'):
        val = env.get(key)
        if val and val not in bases:
            bases.append(val)
    if '/tmp' not in bases:
        bases.append('/tmp')
    dirs = []
    for base in bases:
        dirs.append(base)
        dirs.append(os.path.join(base, 'app', 'com.discordapp.Discord'))
        dirs.append(os.path.join(base, 'snap.discord'))
    paths = []
    for directory in dirs:
        for slot in range(MAX_IPC_SLOTS):
            paths.append(os.path.join(directory, f'discord-ipc-{slot}'))
    return paths


class UnixSocketTransport:
    """Unix domain socket client for ``discord-ipc-N`` on Linux/macOS."""

    def __init__(self, timeout_s=IPC_TIMEOUT_S, environ=None):
        self.timeout_s = timeout_s
        self.environ = environ
        self.sock = None

    def connect(self):
        if not hasattr(socket, 'AF_UNIX'):
            return False
        self.close()
        for path in unix_ipc_candidates(self.environ):
            if not os.path.exists(path):
                continue
            sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            sock.settimeout(self.timeout_s)
            try:
                sock.connect(path)
                self.sock = sock
                return True
            except OSError:
                try:
                    sock.close()
                except OSError:
                    pass
        return False

    def write(self, data):
        if not self.sock:
            raise OSError('Discord socket not connected')
        self.sock.sendall(data)

    def read_exact(self, n):
        if not self.sock:
            raise OSError('Discord socket not connected')
        chunks = bytearray()
        while len(chunks) < n:
            part = self.sock.recv(n - len(chunks))
            if not part:
                raise EOFError('Discord IPC socket closed')
            chunks.extend(part)
        return bytes(chunks)

    def close(self):
        if self.sock:
            try:
                self.sock.close()
            except OSError:
                pass
            self.sock = None


def default_transport(timeout_s=IPC_TIMEOUT_S, environ=None):
    """Return the platform-native Discord IPC transport."""
    if sys.platform == 'win32':
        return WindowsPipeTransport(timeout_s=timeout_s)
    return UnixSocketTransport(timeout_s=timeout_s, environ=environ)


# ---- DiscordPresence Client ----

class DiscordPresence:
    """Fail-silent, rate-limited Discord Rich Presence client over local IPC."""

    def __init__(
        self,
        *,
        environ=None,
        clock=time.monotonic,
        wall_clock=time.time,
        transport_factory=None,
        min_interval_s=MIN_UPDATE_INTERVAL_S,
        reconnect_backoff_s=RECONNECT_BACKOFF_S,
        pid=None,
    ):
        self.environ = environ
        self.clock = clock
        self.wall_clock = wall_clock
        self.transport_factory = transport_factory or (lambda: default_transport(environ=self.environ))
        self.min_interval_s = float(min_interval_s)
        self.reconnect_backoff_s = float(reconnect_backoff_s)
        self.pid = int(pid if pid is not None else os.getpid())
        self._lock = threading.RLock()
        self._transport = None
        self._connected = False
        self._last_connect_try = None
        self._last_sent_at = None
        self._last_phase = None
        self._last_key = None
        self._session_start_ts = None

    def enabled(self):
        return is_enabled(self.environ)

    def app_id(self):
        return client_id(self.environ)

    def _send_and_recv(self, opcode, payload):
        self._transport.write(pack_frame(opcode, payload))
        header = self._transport.read_exact(8)
        resp_op, length = unpack_header(header)
        if length > MAX_FRAME_BYTES:
            raise ValueError('oversized Discord IPC frame')
        body = self._transport.read_exact(length) if length else b''
        if resp_op == OP_CLOSE:
            raise EOFError('Discord closed IPC connection')
        return resp_op, json.loads(body.decode('utf-8')) if body else {}

    def _ensure_connected(self):
        if self._connected and self._transport is not None:
            return True
        now = self.clock()
        if self._last_connect_try is not None and (now - self._last_connect_try) < self.reconnect_backoff_s:
            return False
        self._last_connect_try = now
        transport = self.transport_factory()
        try:
            if not transport.connect():
                transport.close()
                return False
            self._transport = transport
            self._send_and_recv(OP_HANDSHAKE, {'v': 1, 'client_id': self.app_id()})
            self._connected = True
            return True
        except Exception:   # noqa: BLE001 - fail-silent when Discord is unavailable
            try:
                transport.close()
            except Exception:   # noqa: BLE001
                pass
            self._transport = None
            self._connected = False
            return False

    def _disconnect(self, send_close=False):
        transport = self._transport
        self._transport = None
        self._connected = False
        if transport is None:
            return
        if send_close:
            try:
                transport.write(pack_frame(OP_CLOSE, {'v': 1, 'client_id': self.app_id()}))
            except Exception:   # noqa: BLE001
                pass
        try:
            transport.close()
        except Exception:   # noqa: BLE001
            pass

    def _set_activity(self, activity):
        args = {'pid': self.pid}
        if activity is not None:
            args['activity'] = activity
        payload = {
            'cmd': 'SET_ACTIVITY',
            'args': args,
            'nonce': uuid.uuid4().hex,
        }
        try:
            self._send_and_recv(OP_FRAME, payload)
            return True
        except Exception:   # noqa: BLE001 - disconnect cleanly on broken pipe/socket
            self._disconnect(send_close=False)
            return False

    def update(
        self,
        phase,
        *,
        role='host',
        company='shared',
        connected=0,
        max_players=0,
        session_id='',
        start_ts=None,
        in_sync=True,
        resyncing=False,
        activity='',
        sector='',
        force=False,
    ):
        """Publish an X4 MP presence state to Discord (rate-limited, deduped, fail-silent)."""
        with self._lock:
            if not self.enabled():
                return False
            kind = str(phase or '').strip().lower()
            if kind == 'playing':
                if start_ts is not None:
                    self._session_start_ts = int(start_ts)
                elif self._session_start_ts is None:
                    self._session_start_ts = int(self.wall_clock())
                effective_start = self._session_start_ts
            else:
                if kind in ('lobby', 'hosting', 'waiting', 'joining', 'preparing'):
                    self._session_start_ts = None
                effective_start = start_ts

            payload = build_activity(
                kind,
                role=role,
                company=company,
                connected=connected,
                max_players=max_players,
                session_id=session_id,
                start_ts=effective_start,
                in_sync=in_sync,
                resyncing=resyncing,
                activity=activity,
                sector=sector,
            )
            if payload is None:
                return False

            key = _dedup_key(payload)
            now = self.clock()
            phase_changed = kind != self._last_phase
            if not force:
                if key == self._last_key and self._connected:
                    return False
                if not phase_changed and self._last_sent_at is not None and (now - self._last_sent_at) < self.min_interval_s:
                    return False

            if not self._ensure_connected():
                return False
            if self._set_activity(payload):
                self._last_sent_at = now
                self._last_phase = kind
                self._last_key = key
                return True
            return False

    def clear(self):
        """Clear Discord activity and close the IPC connection cleanly."""
        with self._lock:
            self._last_phase = None
            self._last_key = None
            self._session_start_ts = None
            if not self._connected or self._transport is None:
                self._disconnect(send_close=False)
                return True
            ok = self._set_activity(None)
            self._disconnect(send_close=True)
            return ok


# ---- Lightweight Non-Blocking Launcher Singleton ----

class _AsyncBridge:
    """Coalesces launcher lifecycle hooks onto a single daemon worker so launcher threads never block."""

    def __init__(self):
        self._lock = threading.Lock()
        self._event = threading.Event()
        self._pending = None
        self._client = None
        self._worker = None
        self._atexit_registered = False
        self._context = {
            'role': 'host',
            'company': 'shared',
            'connected': 0,
            'max_players': 0,
            'session_id': '',
            'activity': '',
            'sector': '',
        }

    def _ensure_worker(self):
        if self._worker is not None and self._worker.is_alive():
            return
        if self._client is None:
            self._client = DiscordPresence()
        if not self._atexit_registered:
            self._atexit_registered = True
            atexit.register(self.shutdown)
        self._worker = threading.Thread(target=self._run, name='x4ls-discord-rpc', daemon=True)
        self._worker.start()

    def _run(self):
        while True:
            self._event.wait(timeout=5.0)
            with self._lock:
                item = self._pending
                self._pending = None
                self._event.clear()
            if item is None:
                continue
            action, kwargs = item
            try:
                if action == 'clear':
                    self._client.clear()
                elif action == 'update':
                    self._client.update(**kwargs)
            except Exception:   # noqa: BLE001 - never crash the launcher
                pass

    def post_update(self, phase, **kwargs):
        if not is_enabled():
            return
        with self._lock:
            if phase in ('lobby', 'hosting', 'waiting', 'joining', 'preparing'):
                self._context['activity'] = ''
                self._context['sector'] = ''
            for key in ('role', 'company', 'connected', 'max_players', 'session_id'):
                val = kwargs.get(key)
                if val is not None and val != '' and val != 0:
                    self._context[key] = val
            for key in ('activity', 'sector'):
                if key in kwargs and kwargs[key] is not None:
                    self._context[key] = kwargs[key]
            merged = dict(self._context)
            merged.update({k: v for k, v in kwargs.items() if v is not None})
            merged['phase'] = phase
            self._pending = ('update', merged)
            self._event.set()
            self._ensure_worker()

    def post_clear(self):
        with self._lock:
            self._context = {
                'role': 'host',
                'company': 'shared',
                'connected': 0,
                'max_players': 0,
                'session_id': '',
                'activity': '',
                'sector': '',
            }
            if self._client is None:
                return
            self._pending = ('clear', {})
            self._event.set()
            self._ensure_worker()

    def shutdown(self):
        try:
            if self._client is not None:
                self._client.clear()
        except Exception:   # noqa: BLE001
            pass


_BRIDGE = _AsyncBridge()


def notify(phase, **kwargs):
    """Non-blocking launcher hook to publish a Discord Rich Presence phase."""
    try:
        _BRIDGE.post_update(phase, **kwargs)
    except Exception:   # noqa: BLE001
        pass


def clear():
    """Non-blocking launcher hook to clear Discord Rich Presence."""
    try:
        _BRIDGE.post_clear()
    except Exception:   # noqa: BLE001
        pass


def on_client_line(line):
    """Consume a live client log line; publishes ``PRESENCE_STATE`` updates to Discord Rich Presence."""
    try:
        parsed = parse_presence_line(line)
        if parsed is None:
            return False
        act, sec = parsed
        notify('playing', activity=act, sector=sec)
        return True
    except Exception:   # noqa: BLE001
        return False


def on_progress_phase(phase, fields=None, kind=None):
    """Map a launcher progress/netplay phase update to a privacy-safe Discord Rich Presence state."""
    try:
        fields = fields if isinstance(fields, dict) else {}
        game = fields.get('game') if isinstance(fields.get('game'), dict) else {}
        players = fields.get('players') if isinstance(fields.get('players'), list) else []
        connected = sum(1 for row in players if isinstance(row, dict) and row.get('state') != 'waiting') or len(players)
        max_players = game.get('players_max') or fields.get('players_max') or 0
        company = game.get('company') or fields.get('company') or None
        session_id = game.get('id') or fields.get('session_id') or ''
        role = 'join' if kind in ('join', 'restart_join') or phase in ('joining', 'waiting') else 'host'
        if phase == 'idle' or phase == 'error':
            clear()
            return
        if kind in ('restart_host', 'restart_join') or phase == 'resyncing':
            from . import joinwords
            notify(joinwords.presence(), role=role, company=company, connected=connected, max_players=max_players,
                   session_id=session_id)
        elif phase in ('hosting', 'waiting'):
            notify('lobby', role=role, company=company, connected=connected, max_players=max_players,
                   session_id=session_id)
        elif phase in ('preparing', 'joining'):
            notify(phase, role=role, company=company, connected=connected, max_players=max_players,
                   session_id=session_id)
        elif phase in ('loading', 'session'):
            notify('loading', role=role, company=company, connected=connected, max_players=max_players,
                   session_id=session_id)
    except Exception:   # noqa: BLE001
        pass
