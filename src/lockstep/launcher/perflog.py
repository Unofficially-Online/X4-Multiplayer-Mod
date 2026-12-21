"""Lightweight, thread-safe, privacy-safe client-side lifecycle & MSI performance profiling.

Records stage timings as compact JSONL rows into `<run_dir>/perf-timings.jsonl` (and `<local>/perf-timings.jsonl`
for helper/pre-run events) plus `<local>/install-perf.json` for MSI install/upgrade timings.

Design invariants:
- ZERO PII: never records usernames, hostnames, absolute paths, IP addresses, invite codes, or game names.
  Only stage names, durations (ms), byte sizes (bytes), counts, cache-hit booleans, and coarse error/status codes.
- ZERO UX overhead & fail-safe: every call swallows I/O and serialization errors silently and never slows down or
  crashes install, launch, host, join, load, save, or resync.
- Opt-out via `X4MP_PERF_LOG=0` (default ON).
"""
from contextlib import contextmanager
import json
import math
import os
from pathlib import Path
import re
import threading
import time

SCHEMA = 1
ENV_SWITCH = 'X4MP_PERF_LOG'
TIMINGS_FILE = 'perf-timings.jsonl'
INSTALL_PERF_FILE = 'install-perf.json'
MAX_STR_LEN = 64
POST_INSTALL_WINDOW_S = 600.0   # only attach post-install helper/window timings within 10 min of MSI finish

# Keys that could ever carry PII or paths — dropped unconditionally.
DISALLOWED_KEYS = frozenset({
    'user', 'username', 'user_name', 'pc', 'pc_name', 'host', 'hostname', 'computer',
    'ip', 'ipv4', 'ipv6', 'address', 'addr', 'url', 'endpoint',
    'path', 'dir', 'folder', 'file', 'filename', 'filepath', 'log_path', 'save_path',
    'code', 'join_code', 'invite', 'token', 'secret', 'ticket', 'password', 'key', 'auth',
    'name', 'player', 'player_name', 'steam_user', 'steam_id', 'steamid', 'game_name', 'email',
})

# Patterns that must never appear in any string metadata value.
_UNSAFE_VALUE = re.compile(
    r'(?i)'
    r'[a-z]:[\\/]'                                        # Windows drive path
    r'|\\\\[^\\]'                                         # UNC path
    r'|/(?:home|users|var|tmp|etc|opt|mnt|media)/'        # POSIX path
    r'|\\(?:users|windows|program files|appdata)\\'       # Windows profile/system path
    r'|(?<![\d.])\d{1,3}(?:\.\d{1,3}){3}(?!\.?\d)'        # IPv4
    r'|(?:[0-9a-f]{0,4}:){3,7}[0-9a-f]{0,4}'              # IPv6
    r'|@'                                                 # email
    r'|7656119\d{10}'                                     # SteamID64
    r'|[2-9A-HJ-NP-Z]{4}-[2-9A-HJ-NP-Z]{4}'               # join code
    r'|x4mp-'                                             # LAN invite
    r'|[0-9a-f]{32,}'                                     # token / secret hex
)
_SAFE_IDENT = re.compile(r'^[A-Za-z0-9_.:/-]{1,64}$')
_MSI_TIME = re.compile(r'^\s*(\d{1,2})[:.](\d{2})[:.](\d{2})(?:\s*([AaPp][Mm]))?\s*$')
_VERSION_CLEAN = re.compile(r'^v?\d{1,3}(?:\.\d{1,5}){1,3}$')

_LOCK = threading.Lock()
_STATE = {'run_dir': None, 'local_dir': None}


def enabled(environ=None):
    """True unless X4MP_PERF_LOG is 0 / false / off / no."""
    env = os.environ if environ is None else environ
    raw = str(env.get(ENV_SWITCH, '1')).strip().lower()
    return raw not in ('0', 'false', 'off', 'no')


def set_run_dir(run_dir):
    """Bind the active run folder (`<run_dir>/perf-timings.jsonl`) for this process."""
    with _LOCK:
        _STATE['run_dir'] = Path(run_dir) if run_dir is not None else None


def get_run_dir():
    with _LOCK:
        return _STATE['run_dir']


def set_local_dir(local_dir):
    """Bind the fallback `.local` folder (`<local>/perf-timings.jsonl`) for helper/pre-run events."""
    with _LOCK:
        _STATE['local_dir'] = Path(local_dir) if local_dir is not None else None


def get_local_dir():
    with _LOCK:
        return _STATE['local_dir']


def perf_file(folder):
    return Path(folder) / TIMINGS_FILE


def install_perf_path(local_dir):
    return Path(local_dir) / INSTALL_PERF_FILE


def _active_path(explicit=None):
    if explicit is not None:
        p = Path(explicit)
        return p if p.suffix == '.jsonl' else p / TIMINGS_FILE
    with _LOCK:
        run_dir = _STATE['run_dir']
        local_dir = _STATE['local_dir']
    if run_dir is not None:
        return run_dir / TIMINGS_FILE
    if local_dir is not None:
        return local_dir / TIMINGS_FILE
    return None


def _clean_key(key):
    k = str(key or '').strip().lower()
    if not k or len(k) > 32 or k in DISALLOWED_KEYS:
        return None
    if not re.fullmatch(r'[a-z][a-z0-9_]*', k):
        return None
    if any(bad in k for bad in ('path', 'user', 'host', 'addr', 'token', 'secret', 'ticket', 'email', 'password')):
        return None
    return k


def _clean_value(value):
    if value is None or isinstance(value, bool):
        return value
    if isinstance(value, int):
        return value
    if isinstance(value, float):
        if math.isnan(value) or math.isinf(value):
            return None
        return round(value, 3)
    if isinstance(value, str):
        text = value.strip()
        if not text:
            return ''
        if len(text) > MAX_STR_LEN:
            text = text[:MAX_STR_LEN]
        if _UNSAFE_VALUE.search(text):
            return None
        if not _SAFE_IDENT.fullmatch(text):
            # Collapse to safe coarse token (alnum + _ . - : /)
            safe = re.sub(r'[^A-Za-z0-9_.:-]', '_', text)[:MAX_STR_LEN]
            if not safe or _UNSAFE_VALUE.search(safe):
                return None
            return safe
        return text
    return None


def sanitize_meta(meta):
    """Filter metadata dict to privacy-safe, compact scalar values only."""
    out = {}
    if not isinstance(meta, dict):
        return out
    for raw_k, raw_v in meta.items():
        k = _clean_key(raw_k)
        if k is None or k in ('ts', 'cat', 'phase', 'ms'):
            continue
        v = _clean_value(raw_v)
        if v is not None:
            out[k] = v
    return out


def mbps_for(nbytes, ms):
    """Megabits per second (Mbit/s) for `nbytes` transferred in `ms` milliseconds, or None."""
    try:
        b = float(nbytes)
        t = float(ms)
        if b <= 0 or t <= 0:
            return None
        return round((b * 8.0) / (t * 1000.0), 2)
    except (TypeError, ValueError, ZeroDivisionError):
        return None


def mb_s_for(nbytes, ms):
    """Megabytes per second (MiB/s) for `nbytes` in `ms` milliseconds, or None."""
    try:
        b = float(nbytes)
        t = float(ms)
        if b <= 0 or t <= 0:
            return None
        return round((b / (1024.0 * 1024.0)) / (t / 1000.0), 3)
    except (TypeError, ValueError, ZeroDivisionError):
        return None


def record(category, phase, ms, target=None, **meta):
    """Append one privacy-safe timing event to the active (or explicit) perf-timings.jsonl.

    Never raises; returns True if written, False if disabled, no target path, or write failed.
    """
    try:
        if not enabled():
            return False
        dest = _active_path(target)
        if dest is None:
            return False
        cat = _clean_value(str(category or '').strip().lower())
        ph = _clean_value(str(phase or '').strip().lower())
        if not cat or not ph:
            return False
        dur = round(max(0.0, float(ms)), 1)
        clean = sanitize_meta(meta)
        if 'bytes' in clean and 'mbps' not in clean and isinstance(clean['bytes'], (int, float)) and dur > 0:
            rate = mbps_for(clean['bytes'], dur)
            if rate is not None:
                clean['mbps'] = rate
        row = {'ts': round(time.time(), 3), 'cat': cat, 'phase': ph, 'ms': dur, **clean}
        line = json.dumps(row, separators=(',', ':'), sort_keys=True) + '\n'
        with _LOCK:
            dest.parent.mkdir(parents=True, exist_ok=True)
            with dest.open('a', encoding='utf-8') as handle:
                handle.write(line)
        return True
    except BaseException:   # noqa: BLE001 - profiler must never fail or disrupt launcher
        return False


@contextmanager
def span(category, phase, target=None, **meta):
    """Context manager measuring wall-clock duration via time.monotonic().

    Yields a mutable dict `info` so the caller can attach extra metadata inside the block
    (e.g. `info['bytes'] = n`, `info['cache_hit'] = True`). On exception records `ok=False`
    and coarse `err=<ExceptionClassName>` (never exception message text) and re-raises.
    """
    info = dict(meta)
    t0 = time.monotonic()
    exc_name = None
    try:
        yield info
    except BaseException as exc:
        exc_name = type(exc).__name__
        raise
    finally:
        try:
            elapsed_ms = (time.monotonic() - t0) * 1000.0
            if exc_name is not None:
                info.setdefault('ok', False)
                info.setdefault('err', exc_name)
            else:
                info.setdefault('ok', True)
            record(category, phase, elapsed_ms, target=target, **info)
        except BaseException:   # noqa: BLE001
            pass


# ---- MSI install/upgrade timing helpers ----

def parse_msi_time(text):
    """Parse Windows Installer `[Time]` (HH:MM:SS, 24h or 12h with AM/PM) -> seconds since midnight, or None."""
    if not text:
        return None
    m = _MSI_TIME.match(str(text))
    if not m:
        return None
    hour, minute, second, ampm = int(m.group(1)), int(m.group(2)), int(m.group(3)), m.group(4)
    if ampm:
        ap = ampm.lower()
        if ap == 'pm' and hour < 12:
            hour += 12
        elif ap == 'am' and hour == 12:
            hour = 0
    if not (0 <= hour <= 23 and 0 <= minute <= 59 and 0 <= second <= 59):
        return None
    return hour * 3600 + minute * 60 + second


def msi_delta_ms(t_start, t_end):
    """Milliseconds between two MSI `[Time]` stamps (handles midnight rollover), or None."""
    s0 = parse_msi_time(t_start)
    s1 = parse_msi_time(t_end)
    if s0 is None or s1 is None:
        return None
    diff = s1 - s0
    if diff < -43200:   # crossed midnight (e.g. 23:59:50 -> 00:00:10)
        diff += 86400
    if diff < 0 or diff > 7200:   # implausible clock jump
        return None
    return round(diff * 1000.0, 1)


def _clean_version(text):
    s = str(text or '').strip()
    return s if _VERSION_CLEAN.fullmatch(s) else ''


def _write_json_atomic(path, data):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(f'{path.name}.{os.getpid()}.tmp')
    tmp.write_text(json.dumps(data, indent=1, sort_keys=True) + '\n', encoding='utf-8')
    os.replace(tmp, path)


def record_msi_install(local_dir, version='', upgrade=False, from_version='', file_count=0,
                       t_start='', t_stop='', t_keep='', t_files='', now=None):
    """Write `<local_dir>/install-perf.json` from MSI custom-action timestamps. Fail-safe, zero PII."""
    try:
        if not enabled() or local_dir is None:
            return None
        now = float(time.time() if now is None else now)
        stages = {}
        d_stop = msi_delta_ms(t_start, t_stop)
        if d_stop is not None:
            stages['stop_running'] = d_stop
        if upgrade:
            d_keep = msi_delta_ms(t_stop or t_start, t_keep)
            if d_keep is not None:
                stages['keep_sessions'] = d_keep
        files_base = (t_keep if (upgrade and parse_msi_time(t_keep) is not None) else (t_stop or t_start))
        d_files = msi_delta_ms(files_base, t_files)
        if d_files is not None:
            stages['install_files'] = d_files
        d_total = msi_delta_ms(t_start, t_files)
        if d_total is not None:
            stages['msi_total'] = d_total
            stages['total'] = d_total
        data = {
            'schema': SCHEMA,
            'recorded_at': round(now, 3),
            'msi_finish_ts': round(now, 3),
            'upgrade': bool(upgrade),
            'from_version': _clean_version(from_version),
            'to_version': _clean_version(version),
            'file_count': max(0, int(file_count or 0)),
            'stages_ms': stages,
        }
        target = install_perf_path(local_dir)
        with _LOCK:
            _write_json_atomic(target, data)
        return data
    except BaseException:   # noqa: BLE001
        return None


def update_msi_post(local_dir, stage, ms=None, from_version='', now=None):
    """Append a post-MSI milestone (`steam_setup`, `helper_start`, `show_installed`) to `install-perf.json`
    if an MSI install completed recently (within POST_INSTALL_WINDOW_S). Fail-safe, zero PII."""
    try:
        if not enabled() or local_dir is None:
            return None
        target = install_perf_path(local_dir)
        if not target.is_file():
            return None
        now = float(time.time() if now is None else now)
        st = _clean_value(str(stage or '').strip().lower())
        if not st:
            return None
        with _LOCK:
            try:
                data = json.loads(target.read_text(encoding='utf-8'))
            except (OSError, ValueError):
                return None
            if not isinstance(data, dict) or data.get('schema') != SCHEMA:
                return None
            finish_ts = float(data.get('msi_finish_ts') or 0.0)
            age_s = now - finish_ts
            if age_s < -5.0 or age_s > POST_INSTALL_WINDOW_S:
                return None
            stages = data.setdefault('stages_ms', {})
            if not isinstance(stages, dict):
                stages = data['stages_ms'] = {}
            if st in stages:   # first occurrence after install only
                return data
            val = round(max(0.0, float(ms)), 1) if ms is not None else round(max(0.0, age_s * 1000.0), 1)
            stages[st] = val
            if from_version and not data.get('from_version'):
                data['from_version'] = _clean_version(from_version)
            msi_total = float(stages.get('msi_total') or 0.0)
            if ms is None:
                # wall-clock elapsed since msi_finish_ts already covers up to this post-install milestone
                stages['total'] = round(max(float(stages.get('total') or 0.0), msi_total + val), 1)
            else:
                stages['total'] = round(max(float(stages.get('total') or 0.0), msi_total + val), 1)
            _write_json_atomic(target, data)
            return data
    except BaseException:   # noqa: BLE001
        return None


def read_install_perf(local_dir):
    """Read and sanitize `install-perf.json` from `local_dir` (or kit parent fallback), or None."""
    if local_dir is None:
        return None
    local = Path(local_dir)
    candidates = [install_perf_path(local)]
    # Fallback: <kit>/../install-perf.json (if local is <kit>/repo/.local)
    try:
        if local.name == '.local' and local.parent.name == 'repo':
            candidates.append(local.parent.parent.parent / INSTALL_PERF_FILE)
    except OSError:
        pass
    for path in candidates:
        try:
            if not path.is_file():
                continue
            raw = json.loads(path.read_text(encoding='utf-8'))
        except (OSError, ValueError):
            continue
        if not isinstance(raw, dict):
            continue
        stages_in = raw.get('stages_ms') if isinstance(raw.get('stages_ms'), dict) else {}
        stages = {}
        for k, v in stages_in.items():
            ck = _clean_key(k)
            if ck and isinstance(v, (int, float)) and not isinstance(v, bool) and v >= 0:
                stages[ck] = round(float(v), 1)
        return {
            'schema': int(raw.get('schema') or SCHEMA),
            'recorded_at': round(float(raw['recorded_at']), 3) if isinstance(raw.get('recorded_at'), (int, float)) else None,
            'upgrade': bool(raw.get('upgrade')),
            'from_version': _clean_version(raw.get('from_version')),
            'to_version': _clean_version(raw.get('to_version')),
            'file_count': max(0, int(raw.get('file_count') or 0)),
            'stages_ms': stages,
        }
    return None


# ---- Summarization / Rollup ----

def _percentile(values, p):
    if not values:
        return 0.0
    s = sorted(values)
    idx = (len(s) - 1) * (p / 100.0)
    lo = int(math.floor(idx))
    hi = int(math.ceil(idx))
    if lo == hi:
        return round(float(s[lo]), 1)
    return round(float(s[lo] + (s[hi] - s[lo]) * (idx - lo)), 1)


def read_events(path):
    """Read valid timing events from a JSONL file (skipping corrupt/empty lines)."""
    events = []
    path = Path(path)
    if not path.is_file():
        return events
    try:
        with path.open('r', encoding='utf-8', errors='replace') as handle:
            for line in handle:
                line = line.strip()
                if not line:
                    continue
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                if (isinstance(row, dict) and isinstance(row.get('cat'), str)
                        and isinstance(row.get('phase'), str)
                        and isinstance(row.get('ms'), (int, float))
                        and not isinstance(row.get('ms'), bool)):
                    events.append(row)
    except OSError:
        return []
    return events


def summarize(paths, install_perf=None):
    """Compact rollup of one or more `perf-timings.jsonl` files (and optional `install-perf.json` dict).

    Returns:
      {
        "schema": 1,
        "events": <int>,
        "categories": {
          "<cat>": {
            "total_ms": <float>,
            "phases": {
              "<phase>": {"n": <int>, "total_ms": <float>, "p50_ms": <float>, "max_ms": <float>,
                          ["bytes": <int>, "mb_s": <float>, "cache_hits": <int>, "errors": <int>]}
            },
            ["meta": {...}]
          }
        }
      }
    """
    if isinstance(paths, (str, os.PathLike)):
        path_list = [Path(paths)]
    else:
        path_list = [Path(p) for p in (paths or ()) if p is not None]

    grouped = {}   # cat -> phase -> list of events
    total_events = 0
    seen_files = set()
    for path in path_list:
        try:
            key = str(path.resolve())
        except OSError:
            key = str(path)
        if key in seen_files:
            continue
        seen_files.add(key)
        for ev in read_events(path):
            cat = ev['cat']
            ph = ev['phase']
            grouped.setdefault(cat, {}).setdefault(ph, []).append(ev)
            total_events += 1

    categories = {}
    for cat in sorted(grouped):
        phases_out = {}
        cat_total = 0.0
        for ph in sorted(grouped[cat]):
            rows = grouped[cat][ph]
            durations = [float(r['ms']) for r in rows]
            ph_total = round(sum(durations), 1)
            cat_total += ph_total
            entry = {
                'n': len(rows),
                'total_ms': ph_total,
                'p50_ms': _percentile(durations, 50),
                'max_ms': round(max(durations), 1),
            }
            nbytes = sum(int(r['bytes']) for r in rows if isinstance(r.get('bytes'), (int, float)) and not isinstance(r.get('bytes'), bool) and r['bytes'] > 0)
            if nbytes > 0:
                entry['bytes'] = nbytes
                rate = mb_s_for(nbytes, ph_total)
                if rate is not None:
                    entry['mb_s'] = rate
            hits = sum(1 for r in rows if r.get('cache_hit') is True)
            if hits:
                entry['cache_hits'] = hits
            errs = sum(1 for r in rows if r.get('ok') is False)
            if errs:
                entry['errors'] = errs
            phases_out[ph] = entry
        categories[cat] = {'total_ms': round(cat_total, 1), 'phases': phases_out}

    if isinstance(install_perf, dict) and install_perf.get('stages_ms'):
        msi_phases = {}
        for st, val in sorted(install_perf['stages_ms'].items()):
            if isinstance(val, (int, float)) and not isinstance(val, bool) and val >= 0:
                v = round(float(val), 1)
                msi_phases[st] = {'n': 1, 'total_ms': v, 'p50_ms': v, 'max_ms': v}
        if msi_phases:
            msi_total = msi_phases.get('total', msi_phases.get('msi_total', {})).get('total_ms')
            if msi_total is None:
                msi_total = round(sum(p['total_ms'] for p in msi_phases.values()), 1)
            categories['msi'] = {
                'total_ms': msi_total,
                'phases': msi_phases,
                'meta': {
                    'upgrade': bool(install_perf.get('upgrade')),
                    'from_version': install_perf.get('from_version') or '',
                    'to_version': install_perf.get('to_version') or '',
                    'file_count': int(install_perf.get('file_count') or 0),
                },
            }
            total_events += len(msi_phases)

    return {'schema': SCHEMA, 'events': total_events, 'categories': categories}


def summarize_report(run=None, local=None):
    """Build the compact `perf` summary dict for a report's `summary.json` from run + local files.

    Returns None when no timing data exists yet (keeps summary.json clean in minimal synthetic tests).
    """
    paths = []
    if run is not None:
        p = perf_file(run)
        if p.is_file():
            paths.append(p)
    if local is None and run is not None:
        parent = Path(run).parent
        if parent.name == 'runs':
            local = parent.parent
    if local is not None:
        lp = perf_file(local)
        if lp.is_file():
            paths.append(lp)
    inst = read_install_perf(local) if local is not None else None
    if not paths and inst is None:
        return None
    rolled = summarize(paths, install_perf=inst)
    return rolled if rolled['events'] > 0 else None
