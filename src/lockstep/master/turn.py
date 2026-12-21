"""Cloudflare Realtime TURN credential broker for the master server.

Holds the operator's TURN Token ID and API Token exclusively on the master server (loaded from environment variables
or a chmod-600 env file such as /etc/x4mp-master/turn.env — never stored in the repository or shipped to clients).
Mints short-lived per-game TURN credentials via Cloudflare's Realtime TURN API so hosts behind CGNAT / double NAT
can relay UDP lockstep traffic through Cloudflare's global edge instead of the master's local relay pool.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import threading
import time
import urllib.error
import urllib.request

DEFAULT_ENV_PATH = Path('/etc/x4mp-master/turn.env')
API_BASE = 'https://rtc.live.cloudflare.com'
USER_AGENT = 'x4-online-master/1.0'
DEFAULT_TTL_S = 28800      # 8 hours: comfortably covers a full multiplayer session
MIN_TTL_S = 300
MAX_TTL_S = 86400
CACHE_MARGIN_S = 300       # re-mint once a cached credential is within 5 min of expiry


class TurnError(RuntimeError):
    """Cloudflare TURN credential minting failed (caller falls back to the master's own relay)."""


def load_env_file(path: Path | str | None) -> dict[str, str]:
    """Read KEY=VALUE lines from an env file (missing or unreadable returns {})."""
    if not path:
        return {}
    p = Path(path)
    try:
        if not p.is_file():
            return {}
        text = p.read_text(encoding='utf-8')
    except OSError:
        return {}
    out: dict[str, str] = {}
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith('#') or '=' not in line:
            continue
        k, v = line.split('=', 1)
        k = k.strip()
        v = v.strip().strip('"').strip("'")
        if k:
            out[k] = v
    return out


def extract_udp_turn(payload: dict, ttl: int) -> dict:
    """Parse Cloudflare's generate-ice-servers JSON into {urls, username, credential, ttl}.

    Raises TurnError if no usable UDP TURN server + credentials are present.
    """
    servers = payload.get('iceServers') if isinstance(payload, dict) else None
    if isinstance(servers, dict):
        servers = [servers]
    if not isinstance(servers, list):
        raise TurnError('TURN response missing iceServers')
    for entry in servers:
        if not isinstance(entry, dict):
            continue
        username = str(entry.get('username') or '').strip()
        credential = str(entry.get('credential') or '').strip()
        urls_raw = entry.get('urls')
        if isinstance(urls_raw, str):
            urls_raw = [urls_raw]
        if not (username and credential and isinstance(urls_raw, list)):
            continue
        udp_urls = [str(u).strip() for u in urls_raw
                    if isinstance(u, str) and u.strip().startswith('turn:') and 'transport=udp' in u]
        if not udp_urls:
            # RFC 7065: bare turn:host:port defaults to UDP
            udp_urls = [str(u).strip() for u in urls_raw
                        if isinstance(u, str) and u.strip().startswith('turn:') and 'transport=tcp' not in u]
        if udp_urls:
            return {'urls': udp_urls, 'username': username, 'credential': credential, 'ttl': int(ttl)}
    raise TurnError('TURN response contained no UDP TURN server with credentials')


class TurnBroker:
    """Thread-safe Cloudflare Realtime TURN credential broker with per-game caching."""

    def __init__(self, key_id: str = '', api_token: str = '', *, env_file: Path | str | None = None,
                 api_base: str = API_BASE, ttl: int = DEFAULT_TTL_S, opener=None, log=print):
        file_env: dict[str, str] = {}
        if not (key_id and api_token):
            if env_file is not None:
                file_env = load_env_file(env_file)
            else:
                env_override = os.environ.get('X4MP_TURN_ENV', '').strip()
                if env_override and env_override != '0':
                    file_env = load_env_file(env_override)
                elif env_override != '0':
                    file_env = load_env_file(DEFAULT_ENV_PATH)
        self.key_id = (key_id or os.environ.get('CF_TURN_KEY_ID', '') or file_env.get('CF_TURN_KEY_ID', '')).strip()
        self.api_token = (api_token or os.environ.get('CF_TURN_API_TOKEN', '')
                          or file_env.get('CF_TURN_API_TOKEN', '')).strip()
        self.api_base = api_base.rstrip('/')
        self.ttl = max(MIN_TTL_S, min(MAX_TTL_S, int(ttl)))
        self.opener = opener or urllib.request.urlopen
        self.log = log
        self._lock = threading.Lock()
        self._cache: dict[str, tuple[float, dict]] = {}   # game_id -> (expires_monotonic, creds)

    @property
    def enabled(self) -> bool:
        return bool(self.key_id and self.api_token)

    def forget(self, game_id: str) -> None:
        with self._lock:
            self._cache.pop(str(game_id), None)

    def mint(self, game_id: str, ttl: int | None = None, timeout: float = 8.0) -> dict:
        """Return short-lived UDP TURN credentials for `game_id`, caching per game until near expiry."""
        if not self.enabled:
            raise TurnError('TURN is not configured on this master server')
        gid = str(game_id)
        use_ttl = max(MIN_TTL_S, min(MAX_TTL_S, int(ttl if ttl is not None else self.ttl)))
        now = time.monotonic()
        with self._lock:
            cached = self._cache.get(gid)
            if cached is not None and cached[0] - now > CACHE_MARGIN_S:
                return dict(cached[1])
        url = f'{self.api_base}/v1/turn/keys/{self.key_id}/credentials/generate-ice-servers'
        body = json.dumps({'ttl': use_ttl, 'customIdentifier': f'g-{gid}'[:64]}).encode('utf-8')
        req = urllib.request.Request(
            url,
            data=body,
            headers={
                'Authorization': f'Bearer {self.api_token}',
                'Content-Type': 'application/json',
                'User-Agent': USER_AGENT,
            },
            method='POST',
        )
        try:
            with self.opener(req, timeout=timeout) as resp:
                raw = resp.read()
        except urllib.error.HTTPError as err:
            raise TurnError(f'TURN API returned HTTP {err.code}') from None
        except (OSError, urllib.error.URLError, TimeoutError) as err:
            raise TurnError(f'TURN API unreachable: {type(err).__name__}') from None
        try:
            payload = json.loads(raw.decode('utf-8'))
        except (UnicodeDecodeError, ValueError):
            raise TurnError('TURN API returned invalid JSON') from None
        creds = extract_udp_turn(payload, use_ttl)
        with self._lock:
            self._cache[gid] = (time.monotonic() + use_ttl, creds)
            if len(self._cache) > 512:
                # prune expired entries
                cutoff = time.monotonic()
                for k in [k for k, (exp, _) in self._cache.items() if exp <= cutoff]:
                    self._cache.pop(k, None)
        return dict(creds)
