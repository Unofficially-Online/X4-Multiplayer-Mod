"""Background release update checker for X4 Online (GitHub Releases API, stdlib only).

Checks the public GitHub Releases API for ``Unofficially-Online/Silvers-Multiplayer-Mod`` in a daemon
thread with a short timeout, caches the result in memory, and never blocks lobby startup or fails
when offline.

Channel rules:
- **Stable** builds (e.g. ``0.29.0``, ``0.28.18.1``) compare against the latest non-prerelease
  release (``/releases/latest``).
- **Experimental** builds (e.g. ``0.29.0.1-experimental``, ``0.28.18.2-experimental``) compare
  against recent releases including prereleases (``/releases?per_page=10``) so experimental users
  see newer experimental OR newer stable releases, and are never told to downgrade to an older
  stable release.

Set ``X4MP_UPDATE_CHECK=0`` to disable network checks (e.g. offline or unit tests).
"""
from __future__ import annotations

import json
import os
import re
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import webbrowser

from . import roots

REPO = 'Unofficially-Online/Silvers-Multiplayer-Mod'
# Its names until 1 January 2027. GitHub leads from them to the new one, and an answer may still name one of them.
OLD_REPOS = ('Unofficially-Online/X4-Multiplayer-Mod', 'Unofficially-Online/X4-Online')
API_BASE = f'https://api.github.com/repos/{REPO}/releases'
API_LATEST = f'{API_BASE}/latest'
API_RELEASES = f'{API_BASE}?per_page=10'
ALLOWED_URL_PREFIXES = tuple(f'https://github.com/{repo}/' for repo in (REPO, *OLD_REPOS))
RELEASES_URL = f'https://github.com/{REPO}/releases'

ENV_SWITCH = 'X4MP_UPDATE_CHECK'
TIMEOUT_S = 4.0
CACHE_TTL_S = 900.0        # 15 minutes between automatic refreshes
UNKNOWN_TTL_S = 120.0      # 2 minutes backoff after offline / rate-limit failure
MAX_RESPONSE_BYTES = 262144
USER_AGENT = 'X4-Online-Launcher'

_VERSION_RE = re.compile(
    r"^(?:(?:Silver's\s+Multiplayer\s+Mod|X4\s+Online)\s+)?"   # a label may begin with the mod's name, or the one it had
    r'v?(\d+(?:\.\d+){1,4})(?:[-.]([A-Za-z0-9][A-Za-z0-9.\-]*))?$',
    re.IGNORECASE,
)
_PRE_TOKEN_RE = re.compile(r'\d+|[A-Za-z]+')

_CACHE_LOCK = threading.Lock()
_CACHE: dict[tuple[str, str], tuple[dict, float, float]] = {}   # (current, channel) -> (snapshot, mono_ts, ttl_s)


def enabled(environ=None) -> bool:
    """Whether update checks are enabled (default True; disabled when X4MP_UPDATE_CHECK is 0/false/off/no)."""
    env = os.environ if environ is None else environ
    raw = str(env.get(ENV_SWITCH, '')).strip().lower()
    if not raw:
        return True
    return raw not in ('0', 'false', 'off', 'no')


def normalize_version(text) -> str:
    """Clean a version or tag string (e.g. 'v0.29.0' -> '0.29.0', 'X4 Online v0.29.0.1-experimental' ->
    '0.29.0.1-experimental'), returning '' when the input is not a valid version."""
    if not isinstance(text, str):
        return ''
    match = _VERSION_RE.fullmatch(text.strip())
    if not match:
        return ''
    core = '.'.join(str(int(part)) for part in match.group(1).split('.'))
    suffix = match.group(2)
    return f'{core}-{suffix}' if suffix else core


def parse_version(text):
    """Parse a version string into ``(core_tuple, prerelease_tuple_or_None)``, or ``None`` if invalid.

    ``core_tuple`` is a tuple of ints (e.g. ``(0, 29, 0)`` or ``(0, 28, 18, 1)``).
    ``prerelease_tuple_or_None`` is ``None`` for stable releases, or a tuple of ``(kind, value)``
    tokens where numeric tokens are ``(0, int)`` and alphabetic tokens are ``(1, lower_str)``.
    """
    if not isinstance(text, str):
        return None
    match = _VERSION_RE.fullmatch(text.strip())
    if not match:
        return None
    core = tuple(int(part) for part in match.group(1).split('.'))
    suffix = match.group(2)
    if not suffix:
        return core, None
    tokens = []
    for chunk in re.split(r'[.\-]+', suffix):
        if not chunk:
            continue
        for part in _PRE_TOKEN_RE.findall(chunk):
            if part.isdigit():
                tokens.append((0, int(part)))
            else:
                tokens.append((1, part.lower()))
    return core, (tuple(tokens) if tokens else ((1, suffix.lower()),))


def is_experimental(text) -> bool:
    """True when ``text`` represents an experimental / prerelease build."""
    parsed = parse_version(text)
    if parsed is not None:
        return parsed[1] is not None
    return isinstance(text, str) and 'experimental' in text.lower()


def channel_of(text) -> str:
    """Return ``'experimental'`` for prerelease/experimental versions, else ``'stable'``."""
    return 'experimental' if is_experimental(text) else 'stable'


def compare_versions(a: str, b: str) -> int:
    """Compare two version strings: returns ``-1`` if ``a < b``, ``0`` if ``a == b``, ``1`` if ``a > b``.

    Numeric cores are zero-padded to equal length (so ``0.29.0 == 0.29.0.0`` and ``0.29.0.1 > 0.29.0``).
    For equal numeric cores, a stable release is strictly newer than any prerelease
    (``0.29.0 > 0.29.0-experimental``).
    """
    pa = parse_version(a)
    pb = parse_version(b)
    if pa is None or pb is None:
        raise ValueError(f'invalid version comparison: {a!r} vs {b!r}')
    core_a, pre_a = pa
    core_b, pre_b = pb
    width = max(len(core_a), len(core_b))
    pad_a = core_a + (0,) * (width - len(core_a))
    pad_b = core_b + (0,) * (width - len(core_b))
    if pad_a != pad_b:
        return -1 if pad_a < pad_b else 1
    if pre_a is None and pre_b is None:
        return 0
    if pre_a is None:
        return 1
    if pre_b is None:
        return -1
    for tok_a, tok_b in zip(pre_a, pre_b):
        if tok_a != tok_b:
            return -1 if tok_a < tok_b else 1
    if len(pre_a) != len(pre_b):
        return -1 if len(pre_a) < len(pre_b) else 1
    return 0


def is_newer(candidate: str, current: str) -> bool:
    """True iff both strings are valid versions and ``candidate`` is strictly newer than ``current``."""
    try:
        return compare_versions(candidate, current) > 0
    except ValueError:
        return False


def validate_release_url(url) -> str | None:
    """Strictly validate that ``url`` is an HTTPS GitHub URL of our repository, under its name or one it had."""
    if not isinstance(url, str):
        return None
    cleaned = url.strip()
    if not cleaned or not cleaned.startswith(ALLOWED_URL_PREFIXES):
        return None
    if '\\' in cleaned or any(ch.isspace() or ord(ch) < 32 for ch in cleaned):
        return None
    parts = urllib.parse.urlsplit(cleaned)
    if parts.scheme != 'https' or parts.netloc != 'github.com':
        return None
    if parts.username or parts.password or parts.port is not None:
        return None
    if not parts.path.startswith(tuple(f'/{repo}/' for repo in (REPO, *OLD_REPOS))):
        return None
    if '..' in parts.path.split('/'):
        return None
    return cleaned


def open_release_url(url, opener=None) -> bool:
    """Open a strictly validated GitHub release URL in the user's default browser."""
    safe = validate_release_url(url)
    if not safe:
        return False
    try:
        (opener or webbrowser.open)(safe)
        return True
    except Exception:   # noqa: BLE001 - never crash the launcher on browser launch errors
        return False


def fetch_github_json(url: str, timeout_s: float = TIMEOUT_S):
    """Fetch JSON from the public GitHub Releases API for this repo with a short timeout."""
    if not isinstance(url, str) or not url.startswith(API_BASE):
        raise ValueError(f'disallowed update check API URL: {url!r}')
    req = urllib.request.Request(
        url,
        headers={
            'Accept': 'application/vnd.github+json',
            'User-Agent': USER_AGENT,
        },
    )
    with roots.urlopen(req, timeout=timeout_s) as resp:
        raw = resp.read(MAX_RESPONSE_BYTES)
    return json.loads(raw.decode('utf-8', errors='replace'))


def pick_latest_release(current_version: str, payload, channel: str | None = None):
    """Select ``(latest_version, safe_url)`` from GitHub Releases API JSON according to ``channel``."""
    chan = channel or channel_of(current_version)
    if isinstance(payload, dict):
        items = [payload]
    elif isinstance(payload, list):
        items = payload
    else:
        return None

    best_ver = None
    best_url = ''
    for item in items:
        if not isinstance(item, dict):
            continue
        if item.get('draft') is True:
            continue
        tag = normalize_version(str(item.get('tag_name') or item.get('name') or ''))
        if not tag or parse_version(tag) is None:
            continue
        if chan == 'stable':
            if item.get('prerelease') is True or is_experimental(tag):
                continue
        url = validate_release_url(item.get('html_url') or '') or RELEASES_URL
        if best_ver is None or compare_versions(tag, best_ver) > 0:
            best_ver = tag
            best_url = url
    if best_ver is None:
        return None
    return best_ver, best_url


def make_snapshot(current: str, channel: str, status: str, latest: str = '', url: str = '', checked_at: int = 0) -> dict:
    """Build the structured ``update_check`` dict published in lobby state."""
    safe_url = validate_release_url(url) or ''
    return {
        'current': str(current or ''),
        'channel': 'experimental' if channel == 'experimental' else 'stable',
        'status': str(status or 'unknown'),
        'latest': str(latest or ''),
        'url': safe_url,
        'checked_at': int(checked_at or 0),
    }


def check_once(current_version: str, fetcher=None, timeout_s: float = TIMEOUT_S, now=None) -> dict:
    """Run one synchronous update check and return a clean ``update_check`` dict (never raises)."""
    now_fn = now or time.time
    current = normalize_version(current_version)
    channel = channel_of(current or current_version)
    ts = int(now_fn())
    if not current:
        return make_snapshot('', channel, 'unknown', checked_at=ts)

    api_url = API_RELEASES if channel == 'experimental' else API_LATEST
    fetch = fetcher or fetch_github_json
    try:
        payload = fetch(api_url, timeout_s)
    except Exception:   # noqa: BLE001 - offline, DNS, TLS, timeout, HTTP 403/404/5xx, malformed JSON
        return make_snapshot(current, channel, 'unknown', checked_at=ts)

    picked = pick_latest_release(current, payload, channel=channel)
    if picked is None:
        return make_snapshot(current, channel, 'unknown', checked_at=ts)

    latest, url = picked
    status = 'update_available' if is_newer(latest, current) else 'up_to_date'
    return make_snapshot(current, channel, status, latest=latest, url=url, checked_at=ts)


def clear_cache() -> None:
    """Clear the process-wide in-memory update-check cache (for tests)."""
    with _CACHE_LOCK:
        _CACHE.clear()


class UpdateChecker:
    """Asynchronous, cached, non-blocking background update checker for the launcher lobby."""

    def __init__(
        self,
        current_version: str,
        on_update=None,
        fetcher=None,
        timeout_s: float = TIMEOUT_S,
        cache_ttl_s: float = CACHE_TTL_S,
        log=None,
        environ=None,
        now=None,
        monotonic=None,
        shared_cache: bool | None = None,
    ):
        self.current = normalize_version(current_version)
        self.channel = channel_of(self.current or current_version)
        self._on_update = on_update
        self._fetcher = fetcher
        self._timeout_s = float(timeout_s)
        self._cache_ttl_s = float(cache_ttl_s)
        self._log = log
        self._environ = environ
        self._now = now or time.time
        self._monotonic = monotonic or time.monotonic
        self._use_shared = (fetcher is None) if shared_cache is None else bool(shared_cache)
        self._local_cache: dict[tuple[str, str], tuple[dict, float, float]] = {}
        self._lock = threading.Lock()
        self._checking = False
        self._thread: threading.Thread | None = None
        initial_status = 'checking' if (self.current and enabled(self._environ)) else 'unknown'
        self._snapshot = make_snapshot(self.current, self.channel, initial_status)

    def snapshot(self) -> dict:
        """Current ``update_check`` state dict (copy)."""
        with self._lock:
            return dict(self._snapshot)

    def _read_cache(self):
        key = (self.current, self.channel)
        now_m = self._monotonic()
        if self._use_shared:
            with _CACHE_LOCK:
                entry = _CACHE.get(key)
        else:
            entry = self._local_cache.get(key)
        if entry is None:
            return None
        snap, stored_at, ttl_s = entry
        if (now_m - stored_at) < ttl_s:
            return dict(snap)
        return None

    def _write_cache(self, snap: dict) -> None:
        key = (self.current, self.channel)
        ttl_s = self._cache_ttl_s if snap.get('status') in ('up_to_date', 'update_available') else min(self._cache_ttl_s, UNKNOWN_TTL_S)
        entry = (dict(snap), self._monotonic(), ttl_s)
        if self._use_shared:
            with _CACHE_LOCK:
                _CACHE[key] = entry
        else:
            self._local_cache[key] = entry

    def _emit(self, snap: dict) -> None:
        if callable(self._on_update):
            try:
                self._on_update(dict(snap))
            except Exception:   # noqa: BLE001 - never crash background daemon thread
                pass

    def start(self, force: bool = False) -> bool:
        """Trigger a background update check unless disabled, already checking, or cached (when ``force=False``).

        Returns ``True`` if a background thread was spawned, ``False`` otherwise. Never blocks.
        """
        if not self.current or not enabled(self._environ):
            with self._lock:
                self._snapshot = make_snapshot(self.current, self.channel, 'unknown')
                snap = dict(self._snapshot)
            self._emit(snap)
            return False

        if not force:
            cached = self._read_cache()
            if cached is not None:
                with self._lock:
                    self._snapshot = cached
                self._emit(cached)
                return False

        with self._lock:
            if self._checking:
                return False
            self._checking = True
            self._snapshot = make_snapshot(
                self.current,
                self.channel,
                'checking',
                latest=self._snapshot.get('latest', ''),
                url=self._snapshot.get('url', ''),
                checked_at=self._snapshot.get('checked_at', 0),
            )
            checking_snap = dict(self._snapshot)
            thread = threading.Thread(target=self._run, name='x4mp-update-check', daemon=True)
            self._thread = thread

        self._emit(checking_snap)
        thread.start()
        return True

    def refresh(self) -> bool:
        """Force an asynchronous re-check (e.g. user clicked Check for updates)."""
        return self.start(force=True)

    def wait(self, timeout: float = 5.0) -> bool:
        """Wait for an in-flight check thread to finish (used by tests)."""
        with self._lock:
            thread = self._thread
        if thread is not None:
            thread.join(timeout)
            return not thread.is_alive()
        return True

    def _run(self) -> None:
        try:
            snap = check_once(self.current, fetcher=self._fetcher, timeout_s=self._timeout_s, now=self._now)
            self._write_cache(snap)
            with self._lock:
                self._snapshot = snap
                self._checking = False
            if self._log is not None:
                try:
                    if snap['status'] == 'update_available':
                        self._log(f"updatecheck: new version available: v{snap['latest']} (installed v{snap['current']}, {snap['channel']})")
                    elif snap['status'] == 'up_to_date':
                        self._log(f"updatecheck: up to date (v{snap['current']}, {snap['channel']})")
                except Exception:   # noqa: BLE001
                    pass
            self._emit(snap)
        except Exception:   # noqa: BLE001 - guarantee daemon thread never leaks an unhandled error
            fallback = make_snapshot(self.current, self.channel, 'unknown', checked_at=int(self._now()))
            with self._lock:
                self._snapshot = fallback
                self._checking = False
            self._emit(fallback)
