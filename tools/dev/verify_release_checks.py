"""Log, telemetry, behavioral, perf, census, and privacy assertions for the X4 Online release gate.

Pure analysis library (zero X4 dependency) consumed by `tools/dev/verify_release_gate.py`
and unit-tested directly in `tests/test_verify_release_gate.py`.
"""
from __future__ import annotations

from dataclasses import asdict, dataclass, field
import math
import os
from pathlib import Path
import re
import statistics
import subprocess
from typing import Any, Iterable, Mapping, Sequence

# ---------------------------------------------------------------------------
# Result model
# ---------------------------------------------------------------------------


@dataclass
class CheckResult:
    """Single structured assertion verdict."""

    name: str
    ok: bool
    detail: str
    category: str
    severity: str = 'fail'  # 'fail' | 'warn' | 'info'
    evidence: dict[str, Any] = field(default_factory=dict)

    @property
    def is_failure(self) -> bool:
        return (not self.ok) and self.severity == 'fail'

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)


# ---------------------------------------------------------------------------
# Log / crash / relay / census parsing
# ---------------------------------------------------------------------------

STAMP_RE = re.compile(r'^\[[^\]]*\]\s+(\d+(?:\.\d+)?)\s')
X4LAN_ROW_RE = re.compile(r'\[X4LAN\]\s+(?:NATIVE_GATE\s+)?([A-Z][A-Z0-9_]+)(?:\s+(.*))?$')
FIELD_RE = re.compile(r'([A-Za-z_][\w.-]*)=([^\s;]+)')
SCRIPT_RE = re.compile(r'UI_REPLAY_SCRIPT tick=(\d+) op=(\w+) ok=(\w+) result=(.*)')
CHAIN_STEP_RE = re.compile(r'^step=(\S+) n=(\d+) at=(\d+) ok=(\w+) ?(.*)$')
CHAIN_END_RE = re.compile(r'^chain_end ok=(\w+) steps=(\d+)/(\d+)(?: why=(\S+))?')
MONEY_RE = re.compile(r'UI_TRADE_MONEY tick=(\d+) UITRADE_1:([^;\s]*)')
ACCOUNT_READ_RE = re.compile(r'(?:UI_REPLAY_SCRIPT tick=(\d+) op=(?:account|wallet|money_look) ok=true result=.*?\bmoney=(-?\d+))')
DIGEST_PARTS_RE = re.compile(r'DIGEST_PARTS tick=(\d+)\s+(.*)$')
STOP_REASON_RE = re.compile(r'reason=(\d+)')
STOP_CHECK_RE = re.compile(r'check=([^\s;]+)')
STOP_COMPLETED_RE = re.compile(r'completed=(\d+)')

# Crash note patterns (matching src/lockstep/launcher/exitwhy.py)
CRASH_ROW_RE = re.compile(r'NATIVE_GATE CRASH(?:\s+(.*))?$')
CRASH_CODE_RE = re.compile(r'\bcode=(?:0x)?([0-9a-fA-F]+)')
CRASH_AT_RE = re.compile(r'\bat=(\S+)')
PROCESS_EXIT_RE = re.compile(r'EXIT_NOTE what=process_exit exit_code=(\d+) teardown=(\d)')
TEARDOWN_SAMPLE_RE = re.compile(r'NATIVE_GATE TEARDOWN_SAMPLE n=(\d+) ms=(\d+)')
BEB5A_RE = re.compile(r'0x0*beb5a\b|\bbeb5a\b', re.IGNORECASE)

# Census record format (matching tools/dev/census_record_diff.py)
CENSUS_HEADER_RE = re.compile(
    r'^WORLD_RECORD_([12]) tick=(\d+) objects=(\d+) changed=(\d+) rows=(\d+) state=(\S+)$'
)
CENSUS_ROW_RE = re.compile(
    r'^([0-9a-f]{16}) ([0-9a-f]{8}) ([0-9a-f]{8}) ([0-9a-f]{16})'
    r'((?: [0-9a-f]{16}){4})((?: (?:[0-9a-f]{16}|-{16})){3})?$'
)
CENSUS_DOMAINS = ('topology', 'health', 'motion', 'timing')

# Test mission rows
TESTMISSION_RE = re.compile(r'TESTMISSION\s+(.*)$')
STATION_LOOK_RE = re.compile(
    r'(\S+?)/built=(\d+)/standing=(\d+)/planned=(\d+)/tasks=(\d+)/(\d+)/builders=(\d+)/manager=(\w+)'
)

WINDOW_END_LEAD = 30
FATAL_NTSTATUS_CODES = {
    0xC0000005,  # access violation
    0xC0000409,  # stack buffer overrun / fastfail
    0xC0000374,  # heap corruption
    0xC00000FD,  # stack overflow
    0xC0000017,  # no memory
    0xC000001D,  # illegal instruction
    0xC0000094,  # int div by zero
    0xE06D7363,  # uncaught C++ exception
}


def _iter_lines(source: Path | str | Iterable[str]) -> list[str]:
    """Read lines from a Path, multi-line text string, or iterable of strings."""
    if isinstance(source, Path):
        if not source.is_file():
            return []
        return source.read_text(encoding='utf-8', errors='replace').splitlines()
    if isinstance(source, str):
        p = Path(source)
        # Treat single-line path-like strings that exist on disk as file paths; otherwise treat as raw text.
        if '\n' not in source and '\r' not in source and len(source) < 400 and p.is_file():
            return p.read_text(encoding='utf-8', errors='replace').splitlines()
        return source.splitlines()
    return [line.rstrip('\r\n') for line in source]


def parse_kv(text: str) -> dict[str, str]:
    """Extract `key=value` pairs from a log row (first occurrence wins)."""
    out: dict[str, str] = {}
    for key, val in FIELD_RE.findall(text or ''):
        if key not in out:
            out[key] = val.rstrip(',)')
    return out


def _as_int(value: Any) -> int | None:
    if value is None:
        return None
    if isinstance(value, bool):
        return int(value)
    if isinstance(value, int):
        return value
    s = str(value).strip()
    try:
        if s.lower().startswith('0x'):
            return int(s, 16)
        return int(s)
    except ValueError:
        return None


def _as_float(value: Any) -> float | None:
    if value is None:
        return None
    try:
        return float(value)
    except (TypeError, ValueError):
        return None


def parse_crash_note(source: Path | str | Iterable[str] | None) -> dict[str, Any]:
    """Parse a client's `x4lan-crash.txt` note."""
    if source is None:
        return {
            'present': False,
            'has_crash': False,
            'has_beb5a': False,
            'crash_rows': [],
            'exit_code': None,
            'teardown': None,
            'left': False,
            'teardown_samples': [],
        }
    lines = _iter_lines(source)
    crash_rows: list[str] = []
    has_beb5a = False
    exit_code: int | None = None
    teardown: int | None = None
    left = False
    teardown_samples: list[tuple[int, int]] = []

    for line in lines:
        if 'EXIT_NOTE what=left' in line:
            left = True
        m_exit = PROCESS_EXIT_RE.search(line)
        if m_exit:
            exit_code = int(m_exit.group(1))
            teardown = int(m_exit.group(2))
        m_td = TEARDOWN_SAMPLE_RE.search(line)
        if m_td:
            teardown_samples.append((int(m_td.group(1)), int(m_td.group(2))))
        if CRASH_ROW_RE.search(line):
            crash_rows.append(line.strip())
        if BEB5A_RE.search(line) and ('CRASH' in line or 'fault' in line.lower() or 'teardown' in line.lower() or 'at=' in line.lower()):
            has_beb5a = True

    has_fatal_code = (exit_code is not None) and ((exit_code & 0xFFFFFFFF) in FATAL_NTSTATUS_CODES)
    return {
        'present': bool(lines),
        'has_crash': bool(crash_rows) or has_fatal_code or has_beb5a,
        'has_beb5a': has_beb5a,
        'crash_rows': crash_rows,
        'exit_code': exit_code,
        'teardown': teardown,
        'left': left,
        'teardown_samples': teardown_samples,
    }


def parse_relay_log(source: Path | str | Iterable[str] | None) -> dict[str, Any]:
    """Parse a run's `relay.log` for ticks, mismatches, errors, drops, stand-ins, and resyncs."""
    if source is None:
        return {
            'present': False,
            'last_tick': None,
            'released_tick': None,
            'done': False,
            'mismatches': [],
            'errors': [],
            'drops': [],
            'stand_in_slots': [],
            'resync_events': [],
            'auto_starts': [],
            'last_line': '',
        }
    lines = _iter_lines(source)
    last_tick: int | None = None
    released_tick: int | None = None
    done = False
    mismatches: list[str] = []
    errors: list[str] = []
    drops: list[str] = []
    stand_in_slots: set[int] = set()
    resync_events: list[str] = []
    auto_starts: list[str] = []
    last_line = ''

    for raw in lines:
        line = raw.strip()
        if not line:
            continue
        last_line = line
        m_tick = re.search(r'\btick=(\d+)', line)
        if m_tick:
            t = int(m_tick.group(1))
            last_tick = max(last_tick or 0, t)
        m_rel = re.match(r'NATIVE_GATE tick=(\d+)', line) or re.search(r'\breleased=(\d+)', line)
        if m_rel:
            released_tick = max(released_tick or 0, int(m_rel.group(1)))
        if 'done=True' in line and 'failure=none' in line:
            done = True
        if re.search(r'\b(MISMATCH|DESYNC|DIGEST_MISMATCH)\b', line):
            mismatches.append(line)
        if re.search(r'\bfailure=(?!none\b)\S+', line) or re.search(r'\bERROR\b', line):
            errors.append(line)
        if re.search(r'\b(DROP|DROPPED|STALL_DROP|PEER_DROP)\b', line) and 'stand_in' not in line.lower():
            drops.append(line)
        m_si = re.search(r'stand_in=([0-9,]+)', line)
        if m_si:
            for part in m_si.group(1).split(','):
                if part.strip().isdigit():
                    stand_in_slots.add(int(part.strip()))
        if re.search(r'\bRESYNC\b', line, re.IGNORECASE):
            resync_events.append(line)
        if re.search(r'\b(HOST_AUTO_START|AUTO_START|RESYNC_AUTO_START)\b', line, re.IGNORECASE):
            auto_starts.append(line)

    return {
        'present': bool(lines),
        'last_tick': last_tick,
        'released_tick': released_tick if released_tick is not None else last_tick,
        'done': done,
        'mismatches': mismatches,
        'errors': errors,
        'drops': drops,
        'stand_in_slots': sorted(stand_in_slots),
        'resync_events': resync_events,
        'auto_starts': auto_starts,
        'last_line': last_line,
    }


def parse_client_log(source: Path | str | Iterable[str]) -> dict[str, Any]:
    """Parse one client's `engine-output.log` into structured telemetry & behavioral records."""
    lines = _iter_lines(source)
    out: dict[str, Any] = {
        'line_count': len(lines),
        'stops': [],
        'reason_164_stops': [],
        'errors': [],
        'desyncs': [],
        'drops': [],
        'beb5a_hits': [],
        'digest_parts': {},
        'world_hash_rows': [],
        'world_hash_stop': None,
        'background_rows': [],
        'background_latest': {},
        'ui_ref_split': [],
        'nav_mesh': [],
        'zone_pending': [],
        'path_parallel': [],
        'path_stamp': [],
        'frame_timing': [],
        'money_series': [],
        'account_reads': [],
        'load_fast_events': [],
        'resync_events': [],
        'host_auto_starts': [],
        'stand_in_rows': [],
        'unknown_station_rows': [],
        'gravidar_rows': [],
        'station_look_rows': [],
        'steps': {},
        'ops': {},
        'chain_end': None,
        'talks': [],
        'conversation_owners': [],
        'test_missions': [],
        'ui_build_applied': [],
        'ui_build_refused': [],
        'duplicate_captain_faults': [],
        'ui_errors': [],
        'figures': [],
    }

    stamp: float | None = None
    for raw in lines:
        m_st = STAMP_RE.match(raw)
        if m_st:
            stamp = float(m_st.group(1))

        # Check for 0xbeb5a teardown crash references in log too
        if BEB5A_RE.search(raw) and ('CRASH' in raw or 'fault' in raw.lower() or 'teardown' in raw.lower()):
            out['beb5a_hits'].append(raw.strip()[:240])

        # Unknown Station check anywhere in station/gravidar/map/HUD/script output
        if 'Unknown Station' in raw:
            out['unknown_station_rows'].append(raw.strip()[:240])

        # Duplicate captain / chair phasing faults
        if re.search(r'DUPLICATE_CAPTAIN|dup_captain=[1-9]|CHAIR_PHASE|CHAIR_OCCUPIED_FAULT', raw):
            out['duplicate_captain_faults'].append(raw.strip()[:240])

        # On-foot / UI frame errors
        if 'CHAT_FRAME_ERROR' in raw or 'ONFOOT_UI_ERROR' in raw:
            out['ui_errors'].append(raw.strip()[:240])

        # Money series (UI_TRADE_MONEY & explicit account reads)
        m_mon = MONEY_RE.search(raw)
        if m_mon:
            out['money_series'].append((int(m_mon.group(1)), m_mon.group(2)))
        m_acc = ACCOUNT_READ_RE.search(raw)
        if m_acc:
            out['account_reads'].append((int(m_acc.group(1)), int(m_acc.group(2))))

        # Digest parts
        m_dp = DIGEST_PARTS_RE.search(raw)
        if m_dp:
            out['digest_parts'][int(m_dp.group(1))] = parse_kv(m_dp.group(2))

        # Stops
        if 'NATIVE_GATE STOP' in raw or 'PILOT_STOP_WHY' in raw or 'FOOT_FIGURE_REFUSED' in raw:
            body = raw.split('[X4LAN] ')[-1].strip()[:300]
            m_r = STOP_REASON_RE.search(body)
            m_c = STOP_CHECK_RE.search(body)
            m_comp = STOP_COMPLETED_RE.search(body)
            entry = {
                'raw': body,
                'reason': int(m_r.group(1)) if m_r else None,
                'check': m_c.group(1) if m_c else None,
                'completed': int(m_comp.group(1)) if m_comp else None,
            }
            out['stops'].append(entry)
            if entry['reason'] == 164 or 'ui_ref_mismatch' in body:
                out['reason_164_stops'].append(entry)

        # Script ops & chain steps
        m_sc = SCRIPT_RE.search(raw)
        if m_sc:
            tick = int(m_sc.group(1))
            op = m_sc.group(2)
            ok = m_sc.group(3) == 'true'
            result = re.sub(r' scope=\d\s*$', '', m_sc.group(4).rstrip())
            if op == 'chain':
                if not ok:
                    out['chain_end'] = {'ok': False, 'done': 0, 'of': 0, 'why': 'error: ' + result[:200], 'tick': tick}
                else:
                    for part in result.split(' | '):
                        ms = CHAIN_STEP_RE.match(part)
                        if ms:
                            out['steps'].setdefault(ms.group(1), []).append({
                                'tick': tick,
                                'n': int(ms.group(2)),
                                'at': int(ms.group(3)),
                                'ok': ms.group(4) == 'true',
                                'text': ms.group(5),
                            })
                            continue
                        me = CHAIN_END_RE.match(part)
                        if me:
                            out['chain_end'] = {
                                'ok': me.group(1) == 'true',
                                'done': int(me.group(2)),
                                'of': int(me.group(3)),
                                'why': me.group(4),
                                'tick': tick,
                            }
            else:
                out['ops'].setdefault(op, []).append({'tick': tick, 'ok': ok, 'result': result})
                if op == 'station_look' and ok:
                    out['station_look_rows'].append({'tick': tick, 'result': result})
                if op in ('gravidar_look', 'station_names') and ok:
                    out['gravidar_rows'].append({'tick': tick, 'op': op, 'result': result, 'fields': parse_kv(result)})

        # General [X4LAN] tag dispatch
        m_row = X4LAN_ROW_RE.search(raw)
        if not m_row:
            continue
        tag = m_row.group(1)
        rest = (m_row.group(2) or '').strip()
        kv = parse_kv(rest)
        tick_val = _as_int(kv.get('tick'))

        if tag == 'ERROR':
            if 'DEGRADED' not in rest:
                out['errors'].append({'tick': tick_val, 'raw': rest[:260]})
        elif tag in ('DESYNC', 'DIGEST_MISMATCH', 'HASH_MISMATCH'):
            out['desyncs'].append({'tick': tick_val, 'tag': tag, 'raw': rest[:260]})
        elif tag in ('PILOT_DROP', 'PEER_DROP', 'DROP') and 'stand_in' not in rest.lower():
            out['drops'].append({'tick': tick_val, 'tag': tag, 'raw': rest[:260]})
        elif tag == 'WORLD_HASH':
            out['world_hash_rows'].append({'tick': tick_val, 'fields': kv, 'raw': rest[:260]})
        elif tag == 'WORLD_HASH_STOP':
            out['world_hash_stop'] = {
                'scans': _as_int(kv.get('scans')),
                'failures': _as_int(kv.get('failures')),
                'raw': rest[:260],
            }
        elif tag in ('BACKGROUND', 'PERF_W2'):
            row_dict = {'tick': tick_val, 'tag': tag, 'fields': kv}
            out['background_rows'].append(row_dict)
            out['background_latest'].update(kv)
        elif tag == 'UI_REF_SPLIT':
            out['ui_ref_split'].append({'tick': tick_val, 'fields': kv, 'raw': rest[:260]})
        elif tag in ('NAV_MESH', 'NAV_MESH_STOP'):
            out['nav_mesh'].append({'tick': tick_val, 'tag': tag, 'fields': kv, 'raw': rest[:260]})
        elif tag == 'ZONE_PENDING':
            out['zone_pending'].append({'tick': tick_val, 'fields': kv, 'raw': rest[:260]})
        elif tag in ('PATH_PARALLEL', 'PATH_DETERMINISM'):
            out['path_parallel'].append({'tick': tick_val, 'tag': tag, 'fields': kv})
        elif tag == 'PATH_STAMP':
            out['path_stamp'].append({'tick': tick_val, 'fields': kv})
        elif tag == 'FRAME_TIMING':
            out['frame_timing'].append({
                'tick': tick_val,
                'sim_us': _as_float(kv.get('sim_us')),
                'pre_us': _as_float(kv.get('pre_us')),
                'rframe_us': _as_float(kv.get('rframe_us')),
            })
        elif tag == 'LOAD_FAST':
            out['load_fast_events'].append({'tick': tick_val, 'fields': kv, 'raw': rest[:260]})
        elif tag in ('RESYNC', 'IN_PLACE_RESYNC', 'RESYNC_COMPLETE', 'RESYNC_START', 'UI_LOAD_RESHOW'):
            out['resync_events'].append({'tick': tick_val, 'tag': tag, 'fields': kv, 'raw': rest[:260]})
        elif tag in ('HOST_AUTO_START', 'RESYNC_AUTO_START', 'SESSION_START'):
            if tag != 'SESSION_START' or 'auto' in rest.lower() or kv.get('auto_start') in ('1', 'true'):
                out['host_auto_starts'].append({'tick': tick_val, 'tag': tag, 'fields': kv, 'raw': rest[:260]})
        elif tag in ('STAND_IN', 'RESYNC_STAND_IN'):
            out['stand_in_rows'].append({'tick': tick_val, 'fields': kv, 'raw': rest[:260]})
        elif tag in ('GRAVIDAR', 'GRAVIDAR_STATUS', 'GRAVIDAR_NAMES'):
            out['gravidar_rows'].append({'tick': tick_val, 'tag': tag, 'fields': kv, 'raw': rest[:260]})
        elif tag == 'UI_TALK':
            out['talks'].append({'tick': tick_val, 'fields': kv, 'raw': rest[:260]})
        elif tag == 'CONVERSATION_OWNER':
            out['conversation_owners'].append({'tick': tick_val, 'fields': kv, 'raw': rest[:260]})
        elif tag == 'TESTMISSION':
            out['test_missions'].append({'tick': tick_val, 'fields': kv, 'raw': rest[:260]})
        elif tag == 'UI_BUILD_APPLIED':
            out['ui_build_applied'].append({'tick': tick_val, 'fields': kv, 'raw': rest[:260]})
        elif tag == 'UI_BUILD_REFUSED':
            out['ui_build_refused'].append({'tick': tick_val, 'fields': kv, 'raw': rest[:260]})
        elif tag == 'FOOT_AVATAR_AT':
            m_pos = re.search(r'at=position\.\[([^\]]*)\]', rest)
            xyz = [float(v.strip().rstrip('m') or 0.0) for v in m_pos.group(1).split(',')] if m_pos else [0.0, 0.0, 0.0]
            out['figures'].append({
                'slot': _as_int(kv.get('slot')),
                'room': kv.get('room'),
                'x': xyz[0] if len(xyz) > 0 else 0.0,
                'y': xyz[1] if len(xyz) > 1 else 0.0,
                'z': xyz[2] if len(xyz) > 2 else 0.0,
                'stamp': stamp,
            })

    return out


def _coerce_clients(client_logs: Mapping[int, Any] | Sequence[Any]) -> dict[int, dict[str, Any]]:
    """Accept `{slot: parsed_or_path_or_text}` or `[client1, client2, ...]`."""
    out: dict[int, dict[str, Any]] = {}
    if isinstance(client_logs, Mapping):
        items = sorted(client_logs.items(), key=lambda kv: int(kv[0]))
    else:
        items = [(i + 1, item) for i, item in enumerate(client_logs)]
    for slot, item in items:
        if isinstance(item, dict) and 'line_count' in item:
            out[int(slot)] = item
        else:
            out[int(slot)] = parse_client_log(item)
    return out


def _filter_window_end_stops(stops: Sequence[dict[str, Any]], relay: dict[str, Any]) -> list[dict[str, Any]]:
    """Drop only the expected reason=1 stop at the end of a clean window; never drop real fault stops."""
    if not relay.get('done') or relay.get('last_tick') is None:
        return list(stops)
    end_tick = relay['last_tick']
    filtered: list[dict[str, Any]] = []
    for stop in stops:
        if stop.get('reason') == 1 and stop.get('completed') is not None:
            if end_tick <= stop['completed'] <= end_tick + WINDOW_END_LEAD:
                continue
        filtered.append(stop)
    return filtered


# ---------------------------------------------------------------------------
# 1. Core Sync, Crash, Error & Drop Assertions
# ---------------------------------------------------------------------------


def check_sync_and_health(
    client_logs: Mapping[int, Any] | Sequence[Any],
    relay_log: Any = None,
    crash_notes: Mapping[int, Any] | Sequence[Any] | None = None,
    expected_stops: Sequence[str] = (),
    allowed_drop_slots: Sequence[int] = (),
) -> list[CheckResult]:
    """Assert 0 desyncs, 0 errors, 0 crashes, 0 drops, and 0 reason=164 stops."""
    clients = _coerce_clients(client_logs)
    relay = relay_log if isinstance(relay_log, dict) and 'present' in relay_log else parse_relay_log(relay_log)
    results: list[CheckResult] = []

    # 1a. Desyncs (client DESYNC rows + relay mismatches + DIGEST_PARTS comparison up to released tick)
    desync_hits: list[str] = []
    for slot, c in clients.items():
        for d in c['desyncs']:
            desync_hits.append(f"client{slot} {d['tag']}: {d['raw']}")
    for m in relay['mismatches']:
        desync_hits.append(f'relay: {m}')

    # Cross-client DIGEST_PARTS parity up to relay's last released tick
    digest_mismatches: list[str] = []
    slots = sorted(clients)
    if len(slots) >= 2:
        common_ticks = set(clients[slots[0]]['digest_parts'].keys())
        for s in slots[1:]:
            common_ticks &= set(clients[s]['digest_parts'].keys())
        end_cap = relay.get('released_tick')
        for tick in sorted(common_ticks):
            if end_cap is not None and tick > end_cap:
                continue
            ref = clients[slots[0]]['digest_parts'][tick]
            for s in slots[1:]:
                other = clients[s]['digest_parts'][tick]
                for key in sorted((set(ref) | set(other)) - {'runtime_id', 'rtid'}):
                    if ref.get(key) != other.get(key):
                        digest_mismatches.append(
                            f'tick={tick} part={key} c{slots[0]}={ref.get(key)} c{s}={other.get(key)}'
                        )
                        break
            if len(digest_mismatches) >= 5:
                break

    all_desyncs = desync_hits + digest_mismatches
    results.append(CheckResult(
        name='zero_desyncs',
        ok=len(all_desyncs) == 0,
        detail='0 desyncs across all clients and relay' if not all_desyncs else f'{len(all_desyncs)} desync(s): {all_desyncs[0]}',
        category='sync',
        evidence={'count': len(all_desyncs), 'samples': all_desyncs[:5]},
    ))

    # 1b. Errors + unexpected stops
    err_hits: list[str] = []
    for slot, c in clients.items():
        for e in c['errors']:
            err_hits.append(f"client{slot} ERROR: {e['raw']}")
        for stop in _filter_window_end_stops(c['stops'], relay):
            if any(re.search(pat, stop['raw']) for pat in expected_stops):
                continue
            err_hits.append(f"client{slot} STOP: {stop['raw']}")
    for re_err in relay['errors']:
        err_hits.append(f'relay ERROR: {re_err}')
    results.append(CheckResult(
        name='zero_errors',
        ok=len(err_hits) == 0,
        detail='0 gate/relay errors and 0 unexpected stops' if not err_hits else f'{len(err_hits)} error(s): {err_hits[0]}',
        category='sync',
        evidence={'count': len(err_hits), 'samples': err_hits[:5]},
    ))

    # 1c. Crashes (x4lan-crash.txt + 0xbeb5a hits)
    crash_hits: list[str] = []
    if crash_notes is not None:
        note_items = (
            sorted(crash_notes.items(), key=lambda kv: int(kv[0]))
            if isinstance(crash_notes, Mapping)
            else [(i + 1, n) for i, n in enumerate(crash_notes)]
        )
        for slot, note_src in note_items:
            parsed = note_src if isinstance(note_src, dict) and 'has_crash' in note_src else parse_crash_note(note_src)
            if parsed['has_crash']:
                why = parsed['crash_rows'][0] if parsed['crash_rows'] else f"fatal exit_code={parsed['exit_code']}"
                crash_hits.append(f'client{slot} crash: {why}')
    for slot, c in clients.items():
        for hit in c['beb5a_hits']:
            crash_hits.append(f'client{slot} 0xbeb5a: {hit}')
    results.append(CheckResult(
        name='zero_crashes',
        ok=len(crash_hits) == 0,
        detail='0 crashes in x4lan-crash.txt and client logs' if not crash_hits else f'{len(crash_hits)} crash(es): {crash_hits[0]}',
        category='crash',
        evidence={'count': len(crash_hits), 'samples': crash_hits[:5]},
    ))

    # 1d. Drops
    drop_hits: list[str] = []
    allowed = {int(s) for s in allowed_drop_slots} | set(relay.get('stand_in_slots', ()))
    for slot, c in clients.items():
        for d in c['drops']:
            m_sl = re.search(r'\bslot=(\d+)', d['raw'])
            if m_sl and int(m_sl.group(1)) in allowed:
                continue
            drop_hits.append(f"client{slot} {d['tag']}: {d['raw']}")
    for rd in relay['drops']:
        m_sl = re.search(r'\bslot=(\d+)', rd)
        if m_sl and int(m_sl.group(1)) in allowed:
            continue
        drop_hits.append(f'relay: {rd}')
    results.append(CheckResult(
        name='zero_drops',
        ok=len(drop_hits) == 0,
        detail='0 unexpected peer drops' if not drop_hits else f'{len(drop_hits)} drop(s): {drop_hits[0]}',
        category='sync',
        evidence={'count': len(drop_hits), 'samples': drop_hits[:5]},
    ))

    # 1e. No reason=164 (ui_ref_mismatch) stops
    r164_hits = [
        f"client{slot}: {s['raw']}"
        for slot, c in clients.items()
        for s in c['reason_164_stops']
    ]
    results.append(CheckResult(
        name='no_reason_164_ui_ref_mismatch',
        ok=len(r164_hits) == 0,
        detail='0 reason=164 (ui_ref_mismatch) stops' if not r164_hits else f'{len(r164_hits)} reason=164 stop(s): {r164_hits[0]}',
        category='sync',
        evidence={'count': len(r164_hits), 'samples': r164_hits[:5]},
    ))

    return results


# ---------------------------------------------------------------------------
# 2. Split-Attention (satt_mode=2) & Bubble Remerge Invariants
# ---------------------------------------------------------------------------


def check_split_attention_invariants(
    client_logs: Mapping[int, Any] | Sequence[Any],
    require_apart: bool = True,
    require_world_hash_skipped: bool = True,
) -> list[CheckResult]:
    """Assert Dynamic Sector Loading (satt_mode=2) was actually exercised with all invariants."""
    clients = _coerce_clients(client_logs)
    results: list[CheckResult] = []

    # 2a. satt_mode=2
    satt_bad = []
    satt_seen: dict[str, Any] = {}
    for slot, c in clients.items():
        val = _as_int(c['background_latest'].get('satt_mode'))
        if val is None and any(r['fields'].get('satt') == '2' for r in c['ui_ref_split']):
            val = 2
        satt_seen[f'client{slot}'] = val
        if val != 2:
            satt_bad.append(f'client{slot} satt_mode={val}')
    results.append(CheckResult(
        name='satt_mode_2',
        ok=len(satt_bad) == 0 and bool(clients),
        detail='satt_mode=2 active on all clients' if not satt_bad else '; '.join(satt_bad),
        category='satt',
        evidence=satt_seen,
    ))

    # 2b. brm_mode=2 (and zero unexpected escalations)
    brm_bad = []
    brm_seen: dict[str, Any] = {}
    for slot, c in clients.items():
        val = _as_int(c['background_latest'].get('brm_mode'))
        esc = _as_int(c['background_latest'].get('brm_escalated')) or 0
        brm_seen[f'client{slot}'] = {'brm_mode': val, 'brm_escalated': esc}
        if val != 2:
            brm_bad.append(f'client{slot} brm_mode={val}')
        elif esc != 0:
            brm_bad.append(f'client{slot} brm_escalated={esc}')
    results.append(CheckResult(
        name='brm_mode_2',
        ok=len(brm_bad) == 0 and bool(clients),
        detail='brm_mode=2 active (0 escalations) on all clients' if not brm_bad else '; '.join(brm_bad),
        category='satt',
        evidence=brm_seen,
    ))

    # 2c. UI_REF_SPLIT state=apart
    if require_apart:
        apart_bad = []
        apart_counts: dict[str, int] = {}
        for slot, c in clients.items():
            hits = [r for r in c['ui_ref_split'] if r['fields'].get('state') == 'apart']
            apart_counts[f'client{slot}'] = len(hits)
            if not hits:
                apart_bad.append(f'client{slot} never logged UI_REF_SPLIT state=apart')
        results.append(CheckResult(
            name='ui_ref_split_apart',
            ok=len(apart_bad) == 0 and bool(clients),
            detail='UI_REF_SPLIT state=apart exercised on all clients' if not apart_bad else '; '.join(apart_bad),
            category='satt',
            evidence=apart_counts,
        ))

    # 2d. NAV_MESH deterministic async (free_builds=0) or explicit observe (join_builds=0)
    nav_bad = []
    nav_seen: dict[str, Any] = {}
    for slot, c in clients.items():
        rows = c['nav_mesh']
        if not rows:
            nav_bad.append(f'client{slot} missing NAV_MESH row')
            continue
        last_f = rows[-1]['fields']
        mode = last_f.get('mode')
        jb = _as_int(last_f.get('join_builds'))
        fb = _as_int(last_f.get('free_builds'))
        nav_seen[f'client{slot}'] = {'mode': mode, 'join_builds': jb, 'free_builds': fb}
        if mode == 'async':
            if fb is not None and fb != 0:
                nav_bad.append(f'client{slot} NAV_MESH mode=async free_builds={fb}')
        elif mode == 'observe':
            if jb != 0:
                nav_bad.append(f'client{slot} NAV_MESH mode=observe join_builds={jb}')
        else:
            nav_bad.append(f'client{slot} NAV_MESH mode={mode} join_builds={jb}')
    results.append(CheckResult(
        name='nav_mesh_observe_zero_join_builds',
        ok=len(nav_bad) == 0 and bool(clients),
        detail='NAV_MESH non-blocking deterministic async/observe verified on all clients' if not nav_bad else '; '.join(nav_bad),
        category='satt',
        evidence=nav_seen,
    ))

    # 2e. WORLD_HASH skipped during split (scans <= 1: tick-1 same-sector baseline allowed, 0 split scans)
    if require_world_hash_skipped:
        wh_bad = []
        wh_seen: dict[str, Any] = {}
        for slot, c in clients.items():
            stop = c['world_hash_stop']
            scans = stop.get('scans') if stop else None
            if scans is None and c['world_hash_rows']:
                scans = _as_int(c['world_hash_rows'][-1]['fields'].get('scans'))
            wh_seen[f'client{slot}'] = {'scans': scans, 'world_hash_rows': len(c['world_hash_rows'])}
            if scans is None or scans > 1:
                wh_bad.append(f'client{slot} WORLD_HASH scans={scans} (expected <= 1)')
        results.append(CheckResult(
            name='world_hash_skipped',
            ok=len(wh_bad) == 0 and bool(clients),
            detail='WORLD_HASH skipped during split (scans<=1) on all clients' if not wh_bad else '; '.join(wh_bad),
            category='satt',
            evidence=wh_seen,
        ))

    # 2f. ZONE_PENDING installed=2/2 evq=7 (supports evq=7 or evq=7:<flush>:<offthread>)
    zp_bad = []
    zp_seen: dict[str, Any] = {}
    for slot, c in clients.items():
        rows = c['zone_pending']
        if not rows:
            zp_bad.append(f'client{slot} missing ZONE_PENDING row')
            continue
        last_f = rows[-1]['fields']
        inst = last_f.get('installed')
        evq = last_f.get('evq', '')
        evq_mask = _as_int(evq.split(':')[0]) if evq else None
        zp_seen[f'client{slot}'] = {'installed': inst, 'evq': evq}
        if inst != '2/2' or evq_mask != 7:
            zp_bad.append(f'client{slot} ZONE_PENDING installed={inst} evq={evq}')
    results.append(CheckResult(
        name='zone_pending_installed',
        ok=len(zp_bad) == 0 and bool(clients),
        detail='ZONE_PENDING installed=2/2 evq=7 on all clients' if not zp_bad else '; '.join(zp_bad),
        category='satt',
        evidence=zp_seen,
    ))

    return results


# ---------------------------------------------------------------------------
# 3. 60 Hz Engine Invariants
# ---------------------------------------------------------------------------


def check_60hz_engine_invariants(
    client_logs: Mapping[int, Any] | Sequence[Any],
    own_path_active: bool = False,
    pres_hooks_verify: bool = False,
    path_stamp_budget_us: float = 2000.0,
) -> list[CheckResult]:
    """Assert 60 Hz engine invariants: prh_v_diffs==0, fast_cheap_hits>0, PATH_STAMP budget, no reason=164."""
    clients = _coerce_clients(client_logs)
    results: list[CheckResult] = []

    # 3a. Client 2 HUD parity: prh_v_diffs == 0
    prh_bad = []
    prh_seen: dict[str, Any] = {}
    any_prh = False
    for slot, c in clients.items():
        raw_diffs = c['background_latest'].get('prh_v_diffs')
        diffs = _as_int(raw_diffs)
        if diffs is not None:
            any_prh = True
            prh_seen[f'client{slot}'] = diffs
            if diffs != 0:
                prh_bad.append(f'client{slot} prh_v_diffs={diffs}')
        elif pres_hooks_verify:
            prh_bad.append(f'client{slot} missing prh_v_diffs')
    if any_prh or pres_hooks_verify:
        results.append(CheckResult(
            name='pres_hooks_prh_v_diffs_zero',
            ok=len(prh_bad) == 0,
            detail='prh_v_diffs == 0 (Client 2 HUD parity verified)' if not prh_bad else '; '.join(prh_bad),
            category='perf60',
            evidence=prh_seen,
        ))
    else:
        results.append(CheckResult(
            name='pres_hooks_prh_v_diffs_zero',
            ok=True,
            detail='prh_v_diffs not emitted (X4MP_PRES_HOOKS verify not enabled)',
            category='perf60',
            severity='info',
        ))

    # 3b. fast_cheap_hits > 0 when X4MP_OWN_PATH=2
    fc_bad = []
    fc_seen: dict[str, Any] = {}
    for slot, c in clients.items():
        hits = None
        failures = 0
        for row in c['path_parallel']:
            f = row['fields']
            if 'fast_cheap_hits' in f:
                hits = _as_int(f.get('fast_cheap_hits'))
            fail_v = _as_int(f.get('failures'))
            if fail_v:
                failures = max(failures, fail_v)
        if hits is None and 'fast_cheap_hits' in c['background_latest']:
            hits = _as_int(c['background_latest'].get('fast_cheap_hits'))
        fc_seen[f'client{slot}'] = {'fast_cheap_hits': hits, 'failures': failures}
        if failures != 0:
            fc_bad.append(f'client{slot} PATH_PARALLEL failures={failures}')
        if own_path_active and (hits is None or hits <= 0):
            fc_bad.append(f'client{slot} fast_cheap_hits={hits} (expected > 0)')
    results.append(CheckResult(
        name='own_path_fast_cheap_hits',
        ok=len(fc_bad) == 0,
        detail=(
            f'fast_cheap_hits > 0 verified ({fc_seen})'
            if own_path_active and not fc_bad
            else ('no PATH_PARALLEL failures' if not fc_bad else '; '.join(fc_bad))
        ),
        category='perf60',
        evidence=fc_seen,
    ))

    # 3c. PATH_STAMP within budget and 0 failures/mismatches
    ps_bad = []
    ps_seen: dict[str, Any] = {}
    for slot, c in clients.items():
        rows = c['path_stamp']
        if not rows:
            continue
        totals_us = []
        max_fail = 0
        max_mismatch = 0
        for r in rows:
            f = r['fields']
            lu = _as_float(f.get('list_us')) or 0.0
            pu = _as_float(f.get('plain_us')) or 0.0
            lau = _as_float(f.get('late_us')) or 0.0
            totals_us.append(lu + pu + lau)
            max_fail = max(max_fail, _as_int(f.get('failures')) or 0)
            max_mismatch = max(max_mismatch, _as_int(f.get('stamp_mismatch')) or 0)
        mean_us = statistics.fmean(totals_us) if totals_us else 0.0
        ps_seen[f'client{slot}'] = {
            'mean_us': round(mean_us, 1),
            'budget_us': path_stamp_budget_us,
            'failures': max_fail,
            'stamp_mismatch': max_mismatch,
        }
        if max_fail != 0:
            ps_bad.append(f'client{slot} PATH_STAMP failures={max_fail}')
        if max_mismatch != 0:
            ps_bad.append(f'client{slot} PATH_STAMP stamp_mismatch={max_mismatch}')
        if mean_us > path_stamp_budget_us:
            ps_bad.append(f'client{slot} PATH_STAMP mean={mean_us:.1f}us > budget={path_stamp_budget_us:.1f}us')
    results.append(CheckResult(
        name='path_stamp_within_budget',
        ok=len(ps_bad) == 0,
        detail=(
            f'PATH_STAMP within {path_stamp_budget_us:.0f}us budget (0 failures)'
            if ps_seen and not ps_bad
            else ('no PATH_STAMP rows present' if not ps_seen else '; '.join(ps_bad))
        ),
        category='perf60',
        severity='fail' if ps_bad else ('info' if not ps_seen else 'fail'),
        evidence=ps_seen,
    ))

    # 3d. No reason=164 stops
    r164 = [f"client{s}: {st['raw']}" for s, c in clients.items() for st in c['reason_164_stops']]
    results.append(CheckResult(
        name='perf60_no_ui_ref_mismatch',
        ok=len(r164) == 0,
        detail='0 reason=164 (ui_ref_mismatch) stops' if not r164 else f'{len(r164)} reason=164 stop(s): {r164[0]}',
        category='perf60',
        evidence={'count': len(r164), 'samples': r164[:5]},
    ))

    return results


# ---------------------------------------------------------------------------
# 4. Co-op Company Money / Player Credit Parity (catches silent drift)
# ---------------------------------------------------------------------------


def check_coop_credit_parity(
    client_logs: Mapping[int, Any] | Sequence[Any],
    mode: str = 'coop',
) -> list[CheckResult]:
    """Verify Client 1 and Client 2 agree on co-op company money / player credits at every common tick."""
    clients = _coerce_clients(client_logs)
    slots = sorted(clients)
    results: list[CheckResult] = []
    if len(slots) < 2:
        results.append(CheckResult(
            name='coop_credit_parity',
            ok=True,
            detail='single client log provided; credit parity requires >=2 clients',
            category='credits',
            severity='info',
        ))
        return results

    diffs: list[str] = []
    comparisons = 0

    # Compare UI_TRADE_MONEY series at common ticks
    money_maps = {s: dict(clients[s]['money_series']) for s in slots}
    common_money_ticks = sorted(set.intersection(*(set(m) for m in money_maps.values()))) if all(money_maps.values()) else []
    for tick in common_money_ticks:
        comparisons += 1
        vals = {s: money_maps[s][tick] for s in slots}
        if mode == 'coop' and len(set(vals.values())) > 1:
            diffs.append(f'UI_TRADE_MONEY tick={tick}: ' + ', '.join(f'c{s}={v}' for s, v in vals.items()))

    # Compare explicit account/wallet reads at common ticks
    acc_maps = {s: dict(clients[s]['account_reads']) for s in slots}
    common_acc_ticks = sorted(set.intersection(*(set(m) for m in acc_maps.values()))) if all(acc_maps.values()) else []
    for tick in common_acc_ticks:
        comparisons += 1
        vals = {s: acc_maps[s][tick] for s in slots}
        if mode == 'coop' and len(set(vals.values())) > 1:
            diffs.append(f'account tick={tick}: ' + ', '.join(f'c{s}={v}' for s, v in vals.items()))

    # Compare DIGEST_PARTS account/money/trade hash fields across clients
    dp_ticks = sorted(set.intersection(*(set(clients[s]['digest_parts']) for s in slots)))
    for tick in dp_ticks:
        for key in ('account', 'money', 'credits', 'trade'):
            vals = {s: clients[s]['digest_parts'][tick].get(key) for s in slots}
            if any(v is not None for v in vals.values()):
                comparisons += 1
                if len(set(vals.values())) > 1:
                    diffs.append(f'DIGEST_PARTS[{key}] tick={tick}: ' + ', '.join(f'c{s}={v}' for s, v in vals.items()))

    # Also compare last-known money values if logs recorded UI_TRADE_MONEY at slightly offset ticks in coop
    if mode == 'coop' and not common_money_ticks and all(clients[s]['money_series'] for s in slots):
        last_vals = {s: clients[s]['money_series'][-1][1] for s in slots}
        comparisons += 1
        if len(set(last_vals.values())) > 1:
            diffs.append('final UI_TRADE_MONEY: ' + ', '.join(f'c{s}={v}' for s, v in last_vals.items()))

    results.append(CheckResult(
        name='coop_credit_parity',
        ok=len(diffs) == 0,
        detail=(
            f'co-op credit parity verified across {comparisons} sample(s)'
            if not diffs and comparisons > 0
            else ('no credit telemetry rows observed' if not diffs else f'{len(diffs)} credit drift(s): {diffs[0]}')
        ),
        category='credits',
        severity='fail' if diffs else ('info' if comparisons == 0 else 'fail'),
        evidence={'comparisons': comparisons, 'drift_count': len(diffs), 'samples': diffs[:5]},
    ))
    return results


# ---------------------------------------------------------------------------
# 5. Gameplay Behavioral Regression Checks
# ---------------------------------------------------------------------------


def _last_step(client: dict[str, Any], name: str, starts: str | None = None) -> dict[str, Any] | None:
    for row in reversed(client['steps'].get(name, [])):
        if row['ok'] and (starts is None or row['text'].startswith(starts)):
            return row
    return None


def verify_autopilot(client_logs: Mapping[int, Any] | Sequence[Any], min_progress_m: int = 1000) -> list[CheckResult]:
    """Verify engaging autopilot actually engages AND moves ship toward target (no stall)."""
    clients = _coerce_clients(client_logs)
    failures: list[str] = []
    evidence: dict[str, Any] = {}

    for slot, c in clients.items():
        legs_checked = 0
        for leg in ('a', 'b'):
            on = _last_step(c, f'{leg}_on', 'guidance=')
            before = _last_step(c, f'{leg}_before', 'guidance=')
            after = _last_step(c, f'{leg}_after', 'guidance=')
            if not any((on, before, after)):
                continue
            legs_checked += 1
            engaged = bool(on) and 'autopilot=true' in on['text']
            d0_m = re.search(r'distance=(\d+)', before['text']) if before else None
            d1_m = re.search(r'distance=(\d+)', after['text']) if after else None
            d0 = int(d0_m.group(1)) if d0_m else None
            d1 = int(d1_m.group(1)) if d1_m else None
            moved = d0 is not None and d1 is not None and (d0 - d1) >= min_progress_m
            evidence[f'client{slot}_{leg}'] = {'engaged': engaged, 'd0': d0, 'd1': d1}
            if not engaged:
                failures.append(f'client{slot} leg {leg}: autopilot did not engage')
            if not moved:
                failures.append(f'client{slot} leg {leg}: ship stalled under autopilot (d0={d0}, d1={d1})')
        if legs_checked == 0:
            failures.append(f'client{slot}: no autopilot leg telemetry (a_on/a_before/a_after) found')

    return [CheckResult(
        name='gameplay_autopilot',
        ok=len(failures) == 0,
        detail='autopilot engaged and moved ships toward target on all clients' if not failures else '; '.join(failures),
        category='gameplay',
        evidence=evidence,
    )]


def verify_teleport_chair_crew(client_logs: Mapping[int, Any] | Sequence[Any]) -> list[CheckResult]:
    """Verify teleport, stand-up/sit-in-chair without phasing, and crew fire without duplicate captain."""
    clients = _coerce_clients(client_logs)
    results: list[CheckResult] = []

    # Teleport / board check
    tele_bad: list[str] = []
    chair_bad: list[str] = []
    crew_bad: list[str] = []
    ev: dict[str, Any] = {}

    for slot, c in clients.items():
        # Teleport step (optional if scenario is dockseat/crew only, required if teleport/goto step present)
        tele_step = _last_step(c, 'teleport') or _last_step(c, 'tele') or _last_step(c, 'goto')
        if tele_step is not None:
            if 'fail' in tele_step['text'].lower() or 'error' in tele_step['text'].lower():
                tele_bad.append(f"client{slot} teleport failed: {tele_step['text'][:120]}")

        # Stand up & sit in captain's chair
        stood = _last_step(c, 'stood') or _last_step(c, 'stood0') or _last_step(c, 'stood3')
        sat = _last_step(c, 'sat') or _last_step(c, 'sat1') or _last_step(c, 'sat3')
        stood_kv = parse_kv(stood['text']) if stood else {}
        sat_kv = parse_kv(sat['text']) if sat else {}
        if stood and stood_kv.get('occupied') != '0':
            chair_bad.append(f"client{slot} stand-up failed: {stood['text'][:120]}")
        if sat and sat_kv.get('occupied') in (None, '0', 'nil', 'false'):
            chair_bad.append(f"client{slot} sit-in-chair failed: {sat['text'][:120]}")
        if not stood and not sat:
            chair_bad.append(f'client{slot} missing stand/sit foot_where telemetry')

        # Floor phasing check (y-drop > 15m below station floor)
        ys = [fig['y'] for fig in c['figures'] if fig.get('slot') == slot]
        if ys and (max(ys) - min(ys)) > 15.0 and min(ys) < -10.0:
            chair_bad.append(f'client{slot} possible floor phasing detected (y range {min(ys):.1f}..{max(ys):.1f})')

        # Crew fire / duplicate captain check
        if c['duplicate_captain_faults']:
            crew_bad.append(f"client{slot} duplicate captain fault: {c['duplicate_captain_faults'][0]}")
        fire_step = _last_step(c, 'fire_crew') or _last_step(c, 'fire_pilot') or _last_step(c, 'fired')
        if fire_step is not None and ('fail' in fire_step['text'].lower() or 'error' in fire_step['text'].lower()):
            crew_bad.append(f"client{slot} crew fire failed: {fire_step['text'][:120]}")
        ev[f'client{slot}'] = {
            'stood_occupied': stood_kv.get('occupied'),
            'sat_occupied': sat_kv.get('occupied'),
            'dup_captain_faults': len(c['duplicate_captain_faults']),
        }

    results.append(CheckResult(
        name='gameplay_teleport_chair_crew',
        ok=not (tele_bad or chair_bad or crew_bad),
        detail=(
            'teleport, captain chair stand/sit, no phasing, and crew fire (0 duplicate captains) verified'
            if not (tele_bad or chair_bad or crew_bad)
            else '; '.join(tele_bad + chair_bad + crew_bad)
        ),
        category='gameplay',
        evidence=ev,
    ))
    return results


def verify_dock_undock_onfoot_trader(client_logs: Mapping[int, Any] | Sequence[Any]) -> list[CheckResult]:
    """Verify dock, exit to platform, on-foot UI active, P2 trader dialogue, and clean undock."""
    clients = _coerce_clients(client_logs)
    failures: list[str] = []
    ev: dict[str, Any] = {}

    for slot, c in clients.items():
        docked = _last_step(c, 'dock') or _last_step(c, 'docked')
        stood = _last_step(c, 'stood') or _last_step(c, 'at_pad') or _last_step(c, 'out')
        undocked = _last_step(c, 'undocked') or _last_step(c, 'flying')
        dock_ok = bool(docked) and ('docked' in docked['text'].lower() or 'ok' in docked['text'].lower())
        stood_ok = bool(stood) and ('occupied=0' in stood['text'] or 'room=' in stood['text'] or 'pad' in stood['text'].lower())
        undock_ok = (undocked is None) or ('docked=false' in undocked['text'] or 'docked=0' in undocked['text'])
        ui_ok = len(c['ui_errors']) == 0

        if not dock_ok:
            failures.append(f'client{slot}: dock step missing or failed')
        if not stood_ok:
            failures.append(f'client{slot}: exit-to-platform / on-foot state missing or failed')
        if not undock_ok:
            failures.append(f'client{slot}: undock failed ({undocked["text"][:100] if undocked else "-"})')
        if not ui_ok:
            failures.append(f"client{slot}: on-foot UI error ({c['ui_errors'][0]})")

        ev[f'client{slot}'] = {'dock_ok': dock_ok, 'stood_ok': stood_ok, 'undock_ok': undock_ok, 'ui_errors': len(c['ui_errors'])}

    # Player 2 trader dialogue check
    p2 = clients.get(2)
    p2_trader_ok = False
    if p2 is not None:
        talked_step = _last_step(p2, 'talked') or _last_step(p2, 'trader') or _last_step(p2, 'bought')
        if talked_step and ('owner=2' in talked_step['text'] or 'bought' in talked_step['text'].lower() or 'wares' in talked_step['text'].lower()):
            p2_trader_ok = True
        if any(t['fields'].get('slot') == '2' or t['fields'].get('owner') == '2' for t in p2['talks']):
            p2_trader_ok = True
        if any(co['fields'].get('owner') == '2' for co in p2['conversation_owners']):
            p2_trader_ok = True
        if not p2_trader_ok:
            failures.append('player 2: trader dialogue / conversation ownership not confirmed')
        ev['p2_trader_ok'] = p2_trader_ok

    return [CheckResult(
        name='gameplay_dock_undock_onfoot_trader',
        ok=len(failures) == 0,
        detail='dock/undock, on-foot platform UI, and P2 trader dialogue verified' if not failures else '; '.join(failures),
        category='gameplay',
        evidence=ev,
    )]


def verify_missions_and_station_build(client_logs: Mapping[int, Any] | Sequence[Any]) -> list[CheckResult]:
    """Verify P1 & P2 mission accept and station build parity."""
    clients = _coerce_clients(client_logs)
    failures: list[str] = []
    ev: dict[str, Any] = {}

    # Missions: check TESTMISSION accepted rows for P1 and P2 (or mission_accept step)
    mission_accepted_owners: set[int] = set()
    for slot, c in clients.items():
        for tm in c['test_missions']:
            f = tm['fields']
            if f.get('state') in ('accepted', 'done', 'step1') or 'accepted' in tm['raw']:
                owner = _as_int(f.get('owner') or f.get('slot'))
                if owner is not None:
                    mission_accepted_owners.add(owner)
        acc_step = _last_step(c, 'mission_accept') or _last_step(c, 'tm_accept')
        if acc_step is not None and 'ok' in acc_step['text'].lower():
            mission_accepted_owners.add(slot)
    if len(clients) >= 2 and not ({1, 2} <= mission_accepted_owners):
        failures.append(f'mission accept missing for players (accepted owners={sorted(mission_accepted_owners)})')
    ev['mission_accepted_owners'] = sorted(mission_accepted_owners)

    # Station build: check station_look planned/built parity & zero UI_BUILD_REFUSED
    for slot, c in clients.items():
        if c['ui_build_refused']:
            failures.append(f"client{slot} UI_BUILD_REFUSED: {c['ui_build_refused'][0]['raw']}")
    if all(clients[s]['station_look_rows'] for s in clients):
        slots = sorted(clients)
        look_maps = {s: {r['tick']: r['result'] for r in clients[s]['station_look_rows']} for s in slots}
        common = sorted(set.intersection(*(set(m) for m in look_maps.values())))
        mismatched = [t for t in common if len({look_maps[s][t] for s in slots}) > 1]
        if mismatched:
            failures.append(f'station_look diverged between clients at tick {mismatched[0]}')
        last_text = clients[slots[0]]['station_look_rows'][-1]['result']
        parsed_st = STATION_LOOK_RE.findall(last_text)
        planned_or_built = any((int(m[1]) + int(m[2]) + int(m[3])) > 0 for m in parsed_st)
        if not planned_or_built:
            failures.append('no planned or standing station modules observed in station_look')
        ev['station_look_common_ticks'] = len(common)
        ev['station_look_mismatches'] = len(mismatched)

    return [CheckResult(
        name='gameplay_missions_station_build',
        ok=len(failures) == 0,
        detail='P1 & P2 mission accept and station build verified' if not failures else '; '.join(failures),
        category='gameplay',
        evidence=ev,
    )]


def verify_station_names_and_gravidar(
    client_logs: Mapping[int, Any] | Sequence[Any],
    require_gravidar_rows: bool = False,
) -> list[CheckResult]:
    """Assert nearby visible stations are named (never 'Unknown Station') and Gravidar is intact."""
    clients = _coerce_clients(client_logs)
    failures: list[str] = []
    ev: dict[str, Any] = {}

    for slot, c in clients.items():
        unk = c['unknown_station_rows']
        grav = c['gravidar_rows']
        ev[f'client{slot}'] = {'unknown_station_hits': len(unk), 'gravidar_rows': len(grav)}
        if unk:
            failures.append(f"client{slot}: saw 'Unknown Station' ({len(unk)}x, e.g. {unk[0][:100]})")
        if require_gravidar_rows and not grav:
            failures.append(f'client{slot}: missing Gravidar visibility telemetry')
        for g in grav:
            f = g.get('fields', {})
            named = _as_int(f.get('named_stations') or f.get('named'))
            unknown = _as_int(f.get('unknown_stations') or f.get('unknown'))
            if unknown is not None and unknown > 0:
                failures.append(f'client{slot}: Gravidar reported unknown_stations={unknown}')
            if named is not None and named <= 0:
                failures.append(f'client{slot}: Gravidar reported named_stations={named} (expected > 0)')

    return [CheckResult(
        name='station_names_and_gravidar',
        ok=len(failures) == 0,
        detail='all visible stations named (0 "Unknown Station") and Gravidar intact' if not failures else '; '.join(failures),
        category='gameplay',
        evidence=ev,
    )]


# ---------------------------------------------------------------------------
# 6. In-Place Resync + Dropped-Slot + Zero-Restart Lifecycle
# ---------------------------------------------------------------------------


def check_resync_lifecycle(
    client_logs: Mapping[int, Any] | Sequence[Any],
    relay_log: Any = None,
    crash_notes: Mapping[int, Any] | Sequence[Any] | None = None,
    dropped_slots: Sequence[int] = (),
) -> list[CheckResult]:
    """Verify in-place /resync lifecycle: 0 0xbeb5a crashes, host auto-start, Gravidar/names, LOAD_FAST reset, stand-in."""
    clients = _coerce_clients(client_logs)
    relay = relay_log if isinstance(relay_log, dict) and 'present' in relay_log else parse_relay_log(relay_log)
    results: list[CheckResult] = []

    # 6a. Zero 0xbeb5a teardown crashes
    beb5a_hits: list[str] = []
    for slot, c in clients.items():
        for h in c['beb5a_hits']:
            beb5a_hits.append(f'client{slot}: {h}')
    if crash_notes is not None:
        note_items = (
            sorted(crash_notes.items(), key=lambda kv: int(kv[0]))
            if isinstance(crash_notes, Mapping)
            else [(i + 1, n) for i, n in enumerate(crash_notes)]
        )
        for slot, src in note_items:
            parsed = src if isinstance(src, dict) and 'has_beb5a' in src else parse_crash_note(src)
            if parsed['has_beb5a'] or parsed['has_crash']:
                beb5a_hits.append(f"client{slot} crash note: {parsed['crash_rows'][:1]}")
    results.append(CheckResult(
        name='resync_zero_beb5a_crash',
        ok=len(beb5a_hits) == 0,
        detail='0 0xbeb5a teardown crashes during resync' if not beb5a_hits else '; '.join(beb5a_hits),
        category='resync',
        evidence={'hits': beb5a_hits[:5]},
    ))

    # 6b. Host auto-start without manual Start click
    c1 = clients.get(1)
    auto_seen = bool(relay['auto_starts']) or bool(c1 and c1['host_auto_starts'])
    resync_seen = bool(relay['resync_events']) or any(c['resync_events'] for c in clients.values())
    results.append(CheckResult(
        name='resync_host_auto_start',
        ok=auto_seen and resync_seen,
        detail=(
            'in-place resync completed and host auto-started without manual Start click'
            if (auto_seen and resync_seen)
            else f'missing resync/auto-start evidence (resync_seen={resync_seen}, auto_start={auto_seen})'
        ),
        category='resync',
        evidence={'resync_seen': resync_seen, 'auto_start_seen': auto_seen},
    ))

    # 6c. Post-resync Gravidar & station names intact
    results.extend(verify_station_names_and_gravidar(clients, require_gravidar_rows=True))

    # 6d. LOAD_FAST catalog clean reset
    lf_bad: list[str] = []
    lf_ev: dict[str, Any] = {}
    for slot, c in clients.items():
        bg = c['background_latest']
        p_mis = _as_int(bg.get('lf_patch_mismatches')) or 0
        t_mis = _as_int(bg.get('lf_tpl_mismatches')) or 0
        o_mis = _as_int(bg.get('lf_octree_mismatches')) or 0
        inv = _as_int(bg.get('lf_tpl_invalidations')) or 0
        reset_events = [e for e in c['load_fast_events'] if 'reset' in e['raw'].lower() or e['fields'].get('reset') in ('1', 'true')]
        lf_ev[f'client{slot}'] = {
            'mismatches': p_mis + t_mis + o_mis,
            'tpl_invalidations': inv,
            'reset_events': len(reset_events),
        }
        if (p_mis + t_mis + o_mis) > 0:
            lf_bad.append(f'client{slot} LOAD_FAST mismatches={p_mis + t_mis + o_mis}')
        if not reset_events and inv == 0 and _as_int(bg.get('lf_mode')) not in (None, 0):
            lf_bad.append(f'client{slot} LOAD_FAST active without catalog reset/invalidation on resync')
    results.append(CheckResult(
        name='resync_load_fast_catalog_reset',
        ok=len(lf_bad) == 0,
        detail='LOAD_FAST catalog reset cleanly on resync (0 mismatches)' if not lf_bad else '; '.join(lf_bad),
        category='resync',
        evidence=lf_ev,
    ))

    # 6e. Dropped-slot / 3-player partial-lobby stand_in does not block
    if dropped_slots:
        want = {int(s) for s in dropped_slots}
        seen_si = set(relay.get('stand_in_slots', ()))
        for c in clients.values():
            for row in c['stand_in_rows']:
                si_str = row['fields'].get('stand_in') or row['fields'].get('slots') or row['fields'].get('slot') or ''
                for part in si_str.split(','):
                    if part.strip().isdigit():
                        seen_si.add(int(part.strip()))
        missing = sorted(want - seen_si)
        progressed = (relay.get('released_tick') or 0) > 0 or relay.get('done', False)
        ok_si = (not missing) and progressed
        results.append(CheckResult(
            name='resync_dropped_slot_stand_in',
            ok=ok_si,
            detail=(
                f'partial-lobby stand_in covered dropped slot(s) {sorted(want)} without blocking'
                if ok_si
                else f'dropped-slot stand_in check failed (missing={missing}, progressed={progressed})'
            ),
            category='resync',
            evidence={'expected': sorted(want), 'observed': sorted(seen_si), 'progressed': progressed},
        ))

    return results


# ---------------------------------------------------------------------------
# 7. A/B Census Parity (x4lan-census-*.txt bit-identical comparison)
# ---------------------------------------------------------------------------


def read_census_record(path: Path) -> dict[str, Any]:
    """Parse one `x4lan-census-*.txt` record file."""
    lines = path.read_text(encoding='ascii', errors='replace').splitlines()
    m = CENSUS_HEADER_RE.match(lines[0]) if lines else None
    if not m:
        raise ValueError(f'{path}: invalid census header')
    version = int(m.group(1))
    items: dict[str, tuple[str, str, str, tuple[str, ...]]] = {}
    for line in lines[1:]:
        r = CENSUS_ROW_RE.match(line)
        if not r or (r.group(6) is None) != (version == 1):
            raise ValueError(f'{path}: malformed census row {line[:80]!r}')
        items[r.group(1)] = (r.group(2), r.group(3), r.group(4), tuple(r.group(5).split()))
    return {
        'tick': int(m.group(2)),
        'objects': int(m.group(3)),
        'changed': int(m.group(4)),
        'rows': int(m.group(5)),
        'state': m.group(6),
        'version': version,
        'items': items,
    }


def load_census_dir(folder: Path) -> dict[int, dict[str, Any]]:
    """Load `{tick: record}` from a client folder holding `x4lan-census-*.txt`."""
    out: dict[int, dict[str, Any]] = {}
    if not folder.is_dir():
        return out
    for path in sorted(folder.glob('x4lan-census-*.txt')):
        rec = read_census_record(path)
        out[rec['tick']] = rec
    return out


def check_census_ab_parity(
    run_a: Path,
    run_b: Path,
    label: str = 'ab_census_parity',
    client_slot: int = 1,
) -> list[CheckResult]:
    """Compare census records between run A (feature ON) and run B (feature OFF) for bit-identical parity."""
    dir_a = run_a / f'client{client_slot}' if (run_a / f'client{client_slot}').is_dir() else run_a
    dir_b = run_b / f'client{client_slot}' if (run_b / f'client{client_slot}').is_dir() else run_b
    recs_a = load_census_dir(dir_a)
    recs_b = load_census_dir(dir_b)
    common = sorted(set(recs_a) & set(recs_b))
    if not common:
        return [CheckResult(
            name=label,
            ok=False,
            detail=f'no common census capture ticks found between {dir_a} and {dir_b}',
            category='census',
            evidence={'ticks_a': sorted(recs_a), 'ticks_b': sorted(recs_b)},
        )]

    diffs: list[dict[str, Any]] = []
    for tick in common:
        a, b = recs_a[tick], recs_b[tick]
        if a['state'] != b['state'] or a['items'] != b['items']:
            diff_objs = sorted(k for k in (set(a['items']) | set(b['items'])) if a['items'].get(k) != b['items'].get(k))
            diffs.append({
                'tick': tick,
                'state_a': a['state'],
                'state_b': b['state'],
                'diff_objects': diff_objs[:10],
                'diff_count': len(diff_objs),
            })

    return [CheckResult(
        name=label,
        ok=len(diffs) == 0,
        detail=(
            f'bit-identical census across {len(common)} capture(s) ({common[0]}..{common[-1]})'
            if not diffs
            else f'census diverged at {len(diffs)}/{len(common)} capture(s), first tick={diffs[0]["tick"]}'
        ),
        category='census',
        evidence={'common_ticks': len(common), 'diffs': diffs[:5]},
    )]


# ---------------------------------------------------------------------------
# 8. Privacy & Secret Leak Scanner
# ---------------------------------------------------------------------------


# Codes that tests, examples and help texts may show. They are invented: the lobby server never gave one of them out.
INVENTED_REPORT_CODES = ('7KQ2', '9XWZ', '9XYZ', 'AAAA', 'BBBB', 'CCCC', 'HAND', 'HND2', 'TEST', 'XXXX', 'ZZZZ')
# A player's report (R- and four of the server's letters) or game (G- and 16 hex digits). A comment says what was
# reported, never by whom. The look behind stands after the letter: that is quick over the whole tree.
REPORT_CODE = re.compile(
    r'(?:R-(?<![A-Za-z0-9-]R-)(?!(?:' + '|'.join(INVENTED_REPORT_CODES) + r')(?![A-Za-z0-9]))[A-HJ-NP-Z2-9]{4}'
    r'|G-(?<![A-Za-z0-9-]G-)(?!0123456789abcdef)[0-9a-f]{16})(?![A-Za-z0-9])')


def private_words() -> list[str]:
    """What must stay out of the repository and is known to this PC alone: a line each in $X4MP_PRIVATE_WORDS, else in
    ~/.x4mp/private_words.txt (an address, a name). Never tracked: a word named here would be public itself."""
    path = Path(os.environ.get('X4MP_PRIVATE_WORDS') or Path.home() / '.x4mp' / 'private_words.txt')
    try:
        return [word for line in path.read_text(encoding='utf-8').splitlines() if len(word := line.strip()) > 2]
    except OSError:
        return []


def default_privacy_rules() -> list[tuple[str, re.Pattern[str]]]:
    """Build privacy & secret leak regexes programmatically (avoiding self-match literals)."""
    user = re.escape(Path.home().name or 'nobody')
    win_home = r'[A-Za-z]:[\\/]' + 'Users' + r'[\\/]' + user + r'(?![A-Za-z0-9_-])'
    linux_home = r'/home/' + user + r'(?![A-Za-z0-9_-])'
    gh_classic = 'ghp' + '_[A-Za-z0-9]{36}'
    gh_fine = 'github_pat' + '_[A-Za-z0-9_]{22,}'
    aws_key = 'AKIA' + '[0-9A-Z]{16}'
    priv_key = '-----BEGIN ' + '(?:RSA |EC |DSA |OPENSSH )?PRIVATE KEY-----'
    slack_tok = 'xox' + '[baprs]-[0-9A-Za-z-]{10,}'
    return [
        *(('private_word', re.compile(r'(?<![A-Za-z0-9])' + re.escape(word) + r'(?![A-Za-z0-9])', re.IGNORECASE))
          for word in private_words()),
        ('report_code', REPORT_CODE),
        ('windows_home_path', re.compile(win_home, re.IGNORECASE)),
        ('linux_home_path', re.compile(linux_home)),
        ('github_token', re.compile(gh_classic)),
        ('github_pat', re.compile(gh_fine)),
        ('aws_access_key', re.compile(aws_key)),
        ('private_key_block', re.compile(priv_key)),
        ('slack_token', re.compile(slack_tok)),
    ]


BINARY_EXTENSIONS = frozenset({
    '.png', '.jpg', '.jpeg', '.gif', '.ico', '.bmp', '.webp', '.pdf', '.zip',
    '.gz', '.tar', '.xz', '.7z', '.dll', '.exe', '.so', '.dylib', '.lib',
    '.pdb', '.obj', '.o', '.a', '.msi', '.whl', '.pyc', '.wasm', '.ttf',
    '.otf', '.woff', '.woff2', '.mp3', '.wav', '.ogg', '.mp4', '.bin', '.dat',
})


def _is_binary_bytes(sample: bytes) -> bool:
    return b'\x00' in sample[:4096]


def list_tracked_files(repo_root: Path) -> list[Path]:
    """Return git-tracked files under `repo_root`, falling back to recursive walk if not a git repo."""
    try:
        proc = subprocess.run(
            ['git', '-c', 'gc.auto=0', 'ls-files', '-z'],
            cwd=str(repo_root),
            capture_output=True,
            timeout=30,
        )
        if proc.returncode == 0:
            files = []
            for raw in proc.stdout.split(b'\x00'):
                if not raw:
                    continue
                p = repo_root / raw.decode('utf-8', errors='replace')
                if p.is_file():
                    files.append(p)
            return files
    except (OSError, subprocess.SubprocessError):
        pass
    return [
        p for p in sorted(repo_root.rglob('*'))
        if p.is_file() and '.git' not in p.parts and '.local' not in p.parts
    ]


def scan_privacy_leaks(
    target: Path | Sequence[Path],
    *,
    repo_tracked: bool = True,
    rules: Sequence[tuple[str, re.Pattern[str]]] | None = None,
    max_hits: int = 50,
) -> list[CheckResult]:
    """Scan tracked repo files or a target directory/file list for private IPs, home paths, and secrets."""
    active_rules = list(rules) if rules is not None else default_privacy_rules()
    if isinstance(target, Path):
        if target.is_file():
            files = [target]
            base = target.parent
        elif repo_tracked and (target / '.git').exists():
            files = list_tracked_files(target)
            base = target
        else:
            files = [
                p for p in sorted(target.rglob('*'))
                if p.is_file() and '.git' not in p.parts
            ]
            base = target
    else:
        files = [Path(p) for p in target if Path(p).is_file()]
        base = None

    hits: list[dict[str, Any]] = []
    scanned = 0
    for path in files:
        if path.suffix.lower() in BINARY_EXTENSIONS:
            continue
        try:
            raw = path.read_bytes()
        except OSError:
            continue
        if _is_binary_bytes(raw):
            continue
        scanned += 1
        text = raw.decode('utf-8', errors='replace')
        rel = str(path.relative_to(base)).replace('\\', '/') if base and path.is_relative_to(base) else str(path)
        for line_no, line in enumerate(text.splitlines(), 1):
            for rule_name, pattern in active_rules:
                if pattern.search(line):
                    hits.append({
                        'rule': rule_name,
                        'file': rel,
                        'line': line_no,
                        'snippet': line.strip()[:120],
                    })
                    if len(hits) >= max_hits:
                        break
            if len(hits) >= max_hits:
                break
        if len(hits) >= max_hits:
            break

    return [CheckResult(
        name='privacy_and_secret_scan',
        ok=len(hits) == 0,
        detail=(
            f'0 privacy/secret leaks across {scanned} scanned file(s)'
            if not hits
            else f'{len(hits)} leak hit(s) found (first: {hits[0]["rule"]} in {hits[0]["file"]}:{hits[0]["line"]})'
        ),
        category='privacy',
        evidence={'files_scanned': scanned, 'hit_count': len(hits), 'hits': hits[:20]},
    )]


# ---------------------------------------------------------------------------
# Convenience bundle for analyzing an existing run directory offline
# ---------------------------------------------------------------------------


def analyze_run_directory(
    run_dir: Path,
    *,
    profile: str = 'satt',
    players: int = 2,
    strict_60hz: bool = False,
    dropped_slots: Sequence[int] = (),
) -> list[CheckResult]:
    """Load client logs, relay log, and crash notes from `run_dir` and run a profile of checks."""
    run_dir = Path(run_dir)
    client_logs: dict[int, Path] = {}
    crash_notes: dict[int, Path] = {}
    for k in range(1, players + 1):
        if k in dropped_slots:
            continue
        cdir = run_dir / f'client{k}'
        log_path = cdir / 'engine-output.log'
        if log_path.is_file():
            client_logs[k] = log_path
        crash_path = cdir / 'x4lan-crash.txt'
        if crash_path.is_file():
            crash_notes[k] = crash_path

    if not client_logs:
        return [CheckResult(
            name='run_logs_present',
            ok=False,
            detail=f'no client engine-output.log files found under {run_dir}',
            category='sync',
        )]

    relay_path = run_dir / 'relay.log'
    parsed_clients = _coerce_clients(client_logs)
    relay = parse_relay_log(relay_path if relay_path.is_file() else None)
    results = check_sync_and_health(
        parsed_clients,
        relay_log=relay,
        crash_notes=crash_notes,
        allowed_drop_slots=dropped_slots,
    )
    if profile in ('satt', 'all', 'soak'):
        results.extend(check_split_attention_invariants(parsed_clients))
        results.extend(check_60hz_engine_invariants(
            parsed_clients,
            own_path_active=strict_60hz,
            pres_hooks_verify=strict_60hz,
        ))
        results.extend(check_coop_credit_parity(parsed_clients))
        results.extend(verify_station_names_and_gravidar(parsed_clients))
    elif profile == 'autopilot':
        results.extend(verify_autopilot(parsed_clients))
        results.extend(check_coop_credit_parity(parsed_clients))
    elif profile == 'teleport_chair_crew':
        results.extend(verify_teleport_chair_crew(parsed_clients))
    elif profile == 'dock_onfoot_trader':
        results.extend(verify_dock_undock_onfoot_trader(parsed_clients))
    elif profile == 'missions_station_build':
        results.extend(verify_missions_and_station_build(parsed_clients))
        results.extend(verify_station_names_and_gravidar(parsed_clients))
        results.extend(check_coop_credit_parity(parsed_clients))
    elif profile == 'resync':
        results.extend(check_resync_lifecycle(
            parsed_clients,
            relay_log=relay,
            crash_notes=crash_notes,
            dropped_slots=dropped_slots,
        ))
    return results
