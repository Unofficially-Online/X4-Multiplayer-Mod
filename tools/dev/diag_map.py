#!/usr/bin/env python3
"""Split-Attention & Sector Sharding Diagnostic Map Server (stdlib-only, live + replay + demo).

Usage:
  python tools/dev/diag_map.py --demo
  python tools/dev/diag_map.py --latest
  python tools/dev/diag_map.py --run .local/runs/20261219-212717
  python tools/dev/diag_map.py --run .local/runs/20261219-212717 --dump-json

Zero external dependencies: pure Python stdlib HTTP + SSE server with an embedded dark tactical
HTML5 Canvas UI preserving the Ring Highway opposite-direction loop, color-coded P1/P2 sector
ownership, dynamic 2-color -> 1-color violet bubble merge/split contours, and live telemetry
panels (Hz, per-PC sim_us/outside_us, SPIKE s1_ev..s9_other slot bars, OOS sharding).
"""
import argparse
from collections import deque
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import math
import os
from pathlib import Path
import re
import sys
import threading
import time
import webbrowser

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_RUNS_DIR = ROOT / '.local' / 'runs'

# Matches key=value pairs (supports numeric, hex, arrow 60->55, slash-lists 0/22/0, comma-lists)
_KV_RE = re.compile(r'\b([A-Za-z][A-Za-z0-9_]*)=([^\s]+)')
_PRESENCE_RE = re.compile(r'PRESENCE_STATE\s+activity=([^\r\n]+?)\s+sector=([^\r\n]+)')
_IDENTITY_RE = re.compile(r'PLAYER_IDENTITY_STATE\s+tick=(\d+)\s+(.+)$')
_SPIKE_SLOT_ORDER = (
    's1_ev',
    's2_ai',
    's3_move',
    's4_phys',
    's5_nav',
    's6_ui',
    's7_net',
    's8_rnd',
    's9_other',
)

# Canonical 10-sector X4 Superhighway Ring + 6 adjacent OOS sectors (matches reference artifact).
RING_SECTORS = (
    {'id': 0, 'code': 'AP', 'name': 'Argon Prime', 'nx': 0.24, 'ny': 0.27, 'load': 95},
    {'id': 1, 'code': 'HC', 'name': "Hatikvah's Choice I", 'nx': 0.37, 'ny': 0.17, 'load': 80},
    {'id': 2, 'code': 'SW', 'name': 'Silent Witness I', 'nx': 0.53, 'ny': 0.17, 'load': 60},
    {'id': 3, 'code': 'PCA', 'name': 'Profit Center Alpha', 'nx': 0.67, 'ny': 0.23, 'load': 75},
    {'id': 4, 'code': 'BP', 'name': 'Bright Promise', 'nx': 0.76, 'ny': 0.40, 'load': 55},
    {'id': 5, 'code': 'TS', 'name': 'Trinity Sanctum III', 'nx': 0.74, 'ny': 0.63, 'load': 90},
    {'id': 6, 'code': 'PM', 'name': 'Pious Mists II', 'nx': 0.61, 'ny': 0.78, 'load': 70},
    {'id': 7, 'code': 'HV', 'name': 'Holy Vision', 'nx': 0.45, 'ny': 0.82, 'load': 85},
    {'id': 8, 'code': 'TrS', 'name': 'True Sight', 'nx': 0.30, 'ny': 0.74, 'load': 65},
    {'id': 9, 'code': 'SC', 'name': 'Second Contact II', 'nx': 0.22, 'ny': 0.53, 'load': 88},
)

OUTER_SECTORS = (
    {'id': 10, 'code': 'TR', 'name': 'The Reach', 'nx': 0.11, 'ny': 0.18, 'link': 0, 'load': 45},
    {'id': 11, 'code': 'AM', 'name': 'Antigone Memorial', 'nx': 0.09, 'ny': 0.56, 'link': 9, 'load': 62},
    {'id': 12, 'code': 'BHS', 'name': 'Black Hole Sun IV', 'nx': 0.14, 'ny': 0.84, 'link': 8, 'load': 72},
    {'id': 13, 'code': '18B', 'name': 'Eighteen Billion', 'nx': 0.88, 'ny': 0.22, 'link': 3, 'load': 68},
    {'id': 14, 'code': 'GE', 'name': 'Grand Exchange I', 'nx': 0.90, 'ny': 0.52, 'link': 4, 'load': 96},
    {'id': 15, 'code': 'PC', 'name': "Pontifex's Claim", 'nx': 0.85, 'ny': 0.82, 'link': 5, 'load': 58},
)

ALL_SECTORS = RING_SECTORS + OUTER_SECTORS


def _parse_kv(line):
    return dict(_KV_RE.findall(line))


def _to_int(val, default=0):
    try:
        return int(val)
    except (TypeError, ValueError):
        return default


def _to_float(val, default=0.0):
    try:
        v = float(val)
        return v if math.isfinite(v) else default
    except (TypeError, ValueError):
        return default


def _percentile(values, pct):
    if not values:
        return 0.0
    ordered = sorted(values)
    idx = (len(ordered) - 1) * (pct / 100.0)
    lo = int(math.floor(idx))
    hi = min(len(ordered) - 1, lo + 1)
    frac = idx - lo
    return ordered[lo] * (1.0 - frac) + ordered[hi] * frac


def find_latest_run(runs_dir=None):
    """Return the most recently modified run directory under `.local/runs`."""
    base = Path(runs_dir) if runs_dir else Path(os.environ.get('X4LS_RUNS_DIR') or DEFAULT_RUNS_DIR)
    if not base.is_dir():
        return None
    candidates = [p for p in base.iterdir() if p.is_dir() and ((p / 'relay.log').is_file() or (p / 'client1').is_dir())]
    if not candidates:
        candidates = [p for p in base.iterdir() if p.is_dir()]
    if not candidates:
        return None
    candidates.sort(key=lambda p: (p.stat().st_mtime, p.name), reverse=True)
    return candidates[0]


def map_sector_name_to_idx(name):
    """Map a real X4 sector name onto a Ring/Outer sector index (fuzzy match + deterministic fallback)."""
    raw = (name or '').strip()
    if not raw or raw == '-':
        return None
    lo = raw.lower()
    for s in ALL_SECTORS:
        sname = s['name'].lower()
        if lo == sname or lo in sname or sname.startswith(lo[:8]):
            return s['id']
    # Deterministic ring slot for sectors outside the core 16 (e.g. Sacred Relic -> Trinity Sanctum / Holy Vision arc)
    h = 0
    for ch in lo:
        h = (h * 31 + ord(ch)) & 0xFFFF
    return h % len(RING_SECTORS)


class ClientState:
    """Rolling telemetry state for one client log (`client1`, `client2`, ...)."""

    def __init__(self, slot):
        self.slot = slot
        self.latest_tick = 0
        self.samples = 0
        self.sim_us = 0
        self.outside_us = 0
        self.frame_us = 0
        self.wait_us = 0
        self.pre_us = 0
        self.join_us = 0
        self.checks_us = 0
        self.slot10_us = 0
        self.sim_rest_us = 0
        self.probe_us = 0
        self.rframes = 0
        self._sim_window = deque(maxlen=160)
        self._out_window = deque(maxlen=160)
        self.history = deque(maxlen=90)
        self.view_points = {}
        self.sector = ''
        self.sector_idx = None
        self.activity = ''
        self.identities = {}
        self.satt = {
            'mode': 0,
            'bubbles': 0,
            'merges': 0,
            'splits': 0,
            'would_split': 0,
            'puppets_tx': 0,
            'puppets_rx': 0,
            'puppets_applied': 0,
            'crc_err': 0,
        }
        self.oos_stride = {'mode': 0, 'w_seen': 0, 'w_stag': 0, 's_seen': 0, 's_skip': 0}
        self.oos_shard = {
            'mode': 0,
            'ha': 0,
            'own': 0,
            'rem': 0,
            'dig': '',
            'moves': 0,
            'offpm': 0,
            'skip8': 0,
        }
        self.spikes = deque(maxlen=24)

    def ingest_line(self, line):
        if 'FRAME_TIMING ' in line:
            kv = _parse_kv(line)
            tick = _to_int(kv.get('tick'), self.latest_tick)
            self.latest_tick = max(self.latest_tick, tick)
            self.samples += 1
            self.sim_us = _to_int(kv.get('sim_us'))
            self.outside_us = _to_int(kv.get('outside_us'))
            self.frame_us = _to_int(kv.get('frame_us'))
            self.wait_us = _to_int(kv.get('wait_us'))
            self.pre_us = _to_int(kv.get('pre_us'))
            self.join_us = _to_int(kv.get('join_us'))
            self.checks_us = _to_int(kv.get('checks_us'))
            self.slot10_us = _to_int(kv.get('slot10_us'))
            self.sim_rest_us = _to_int(kv.get('sim_rest_us'))
            self.probe_us = _to_int(kv.get('probe_us'))
            self.rframes = _to_int(kv.get('rframes'))
            # Ignore tick 1-2 initial save-load warm-up spikes (> 250 ms) in steady-state percentiles
            if tick > 3 or self.sim_us < 250_000:
                self._sim_window.append(self.sim_us)
                self._out_window.append(self.outside_us)
            self.history.append({
                'tick': tick,
                'sim_us': self.sim_us,
                'outside_us': self.outside_us,
                'frame_us': self.frame_us,
                'wait_us': self.wait_us,
            })
            self._ingest_perf_fields(kv)
            return True

        if 'VIEW_POINTS ' in line:
            kv = _parse_kv(line)
            tick = _to_int(kv.get('tick'), self.latest_tick)
            self.latest_tick = max(self.latest_tick, tick)
            ids_raw = kv.get('ids', '')
            self.view_points = {
                'tick': tick,
                'mode': kv.get('mode', ''),
                'armed': _to_int(kv.get('armed')),
                'viewpoints': _to_int(kv.get('viewpoints')),
                'ids': [x for x in ids_raw.split(',') if x] if ids_raw else [],
                'levels': kv.get('levels', ''),
                'differ': _to_int(kv.get('differ')),
                'total_differ': _to_int(kv.get('total_differ')),
                'refreshes': _to_int(kv.get('refreshes')),
                'sector_moves': _to_int(kv.get('sector_moves')),
                'present': _to_int(kv.get('present')),
                'calls': _to_int(kv.get('calls')),
                'evaluations': _to_int(kv.get('evaluations')),
            }
            self._ingest_perf_fields(kv)
            return True

        if 'SPIKE ' in line or 'SAMPLE_SPIKE ' in line:
            kv = _parse_kv(line)
            tick = _to_int(kv.get('tick'), self.latest_tick)
            self.latest_tick = max(self.latest_tick, tick)
            slots = {}
            for k, v in kv.items():
                if re.match(r'^s[1-9]_[A-Za-z0-9_]+$', k):
                    slots[k] = _to_int(v)
            total_us = _to_int(kv.get('total_us') or kv.get('sim_us') or kv.get('step_us'))
            if total_us == 0 and kv.get('ms'):
                total_us = int(round(_to_float(kv.get('ms')) * 1000.0))
            if total_us == 0 and slots:
                total_us = sum(slots.values())
            if total_us > 0 or slots:
                self.spikes.append({
                    'tick': tick,
                    'total_us': total_us,
                    'slots': slots,
                    'top': kv.get('top', ''),
                })
            self._ingest_perf_fields(kv)
            return True

        if 'PLAYER_IDENTITY_STATE ' in line:
            m = _IDENTITY_RE.search(line)
            if m:
                tick = _to_int(m.group(1), self.latest_tick)
                self.latest_tick = max(self.latest_tick, tick)
                entries = {}
                for part in m.group(2).strip().split(','):
                    bits = part.strip().split('/')
                    if len(bits) >= 2 and bits[0].isdigit():
                        entries[bits[0]] = {
                            'ship_id': bits[1],
                            'owner': bits[2] if len(bits) > 2 else '',
                            'faction': bits[3] if len(bits) > 3 else '',
                        }
                if entries:
                    self.identities = entries
                return True

        if 'PRESENCE_STATE ' in line:
            m = _PRESENCE_RE.search(line)
            if m:
                self.activity = m.group(1).strip()
                sec = m.group(2).strip()
                if sec and sec != '-':
                    self.sector = sec
                    self.sector_idx = map_sector_name_to_idx(sec)
                return True

        if any(tok in line for tok in ('satt_', 'oos_mode=', 'oos_sh_', 'OOS_STRIDE', 'OOS_SHARD')):
            kv = _parse_kv(line)
            return self._ingest_perf_fields(kv)

        return False

    def _ingest_perf_fields(self, kv):
        changed = False
        for k, dst in (
            ('satt_mode', 'mode'),
            ('satt_bubbles', 'bubbles'),
            ('satt_merges', 'merges'),
            ('satt_splits', 'splits'),
            ('satt_would_split', 'would_split'),
            ('satt_puppets_tx', 'puppets_tx'),
            ('satt_puppets_rx', 'puppets_rx'),
            ('satt_puppets_applied', 'puppets_applied'),
            ('satt_crc_err', 'crc_err'),
        ):
            if k in kv:
                self.satt[dst] = _to_int(kv[k])
                changed = True
        for k, dst in (
            ('oos_mode', 'mode'),
            ('oos_w_seen', 'w_seen'),
            ('oos_w_stag', 'w_stag'),
            ('oos_s_seen', 's_seen'),
            ('oos_s_skip', 's_skip'),
        ):
            if k in kv:
                self.oos_stride[dst] = _to_int(kv[k])
                changed = True
        for k, dst in (
            ('oos_sh_mode', 'mode'),
            ('oos_sh_ha', 'ha'),
            ('oos_sh_own', 'own'),
            ('oos_sh_rem', 'rem'),
            ('oos_sh_moves', 'moves'),
            ('oos_sh_offpm', 'offpm'),
            ('oos_sh_skip8', 'skip8'),
        ):
            if k in kv:
                self.oos_shard[dst] = _to_int(kv[k])
                changed = True
        if 'oos_sh_dig' in kv:
            self.oos_shard['dig'] = kv['oos_sh_dig']
            changed = True
        return changed

    def to_dict(self):
        sim_p50 = round(_percentile(self._sim_window, 50), 1)
        sim_p95 = round(_percentile(self._sim_window, 95), 1)
        sim_max = max(self._sim_window) if self._sim_window else 0
        out_p50 = round(_percentile(self._out_window, 50), 1)
        out_p95 = round(_percentile(self._out_window, 95), 1)

        # Latest SPIKE slot breakdown, or fall back to live FRAME_TIMING phase breakdown so bars always render cleanly
        if self.spikes:
            latest_spike = self.spikes[-1]
            spike_source = 'spike'
            spike_slots = dict(latest_spike['slots'])
            spike_total_us = latest_spike['total_us']
            spike_tick = latest_spike['tick']
        else:
            spike_source = 'frame_timing'
            spike_slots = {
                's1_ev': max(0, self.pre_us - self.join_us),
                's2_join': max(0, self.join_us),
                's3_sim_rest': max(0, self.sim_rest_us),
                's4_slot10': max(0, self.slot10_us),
                's5_checks': max(0, self.checks_us),
                's6_frame': max(0, self.frame_us),
                's7_probe': max(0, self.probe_us),
                's9_other': max(0, self.outside_us - self.sim_us),
            }
            spike_total_us = sum(spike_slots.values())
            spike_tick = self.latest_tick

        return {
            'slot': self.slot,
            'latest_tick': self.latest_tick,
            'samples': self.samples,
            'sim_us': self.sim_us,
            'outside_us': self.outside_us,
            'frame_us': self.frame_us,
            'wait_us': self.wait_us,
            'pre_us': self.pre_us,
            'join_us': self.join_us,
            'checks_us': self.checks_us,
            'slot10_us': self.slot10_us,
            'sim_rest_us': self.sim_rest_us,
            'probe_us': self.probe_us,
            'rframes': self.rframes,
            'sim_p50_us': sim_p50,
            'sim_p95_us': sim_p95,
            'sim_max_us': sim_max,
            'out_p50_us': out_p50,
            'out_p95_us': out_p95,
            'history': list(self.history),
            'view_points': dict(self.view_points),
            'sector': self.sector,
            'sector_idx': self.sector_idx,
            'activity': self.activity,
            'identities': dict(self.identities),
            'satt': dict(self.satt),
            'oos_stride': dict(self.oos_stride),
            'oos_shard': dict(self.oos_shard),
            'spike_source': spike_source,
            'spike_tick': spike_tick,
            'spike_total_us': spike_total_us,
            'spike_slots': spike_slots,
            'spike_count': len(self.spikes),
            'recent_spikes': list(self.spikes)[-8:],
        }


class RunMonitor:
    """Live tailer + offline parser for an X4 MP run directory (`relay.log` + client logs)."""

    def __init__(self, run_dir=None):
        self.run_dir = Path(run_dir).resolve() if run_dir else None
        self._lock = threading.RLock()
        self._offsets = {}
        self._remainders = {}
        self.lines_parsed = 0
        self.relay = {
            'tick_dynamic': {},
            'current_hz': 60,
            'measured_hz': 0.0,
            'room_hz': 60,
            'busy_ms': 0.0,
            'busy_slot': 0,
            'rate_epoch': 0,
            'rate_why': '',
            'plan': {},
            'stalls': 0,
            'last_stall': None,
            'hz_history': deque(maxlen=100),
            'desyncs': 0,
        }
        self.clients = {}
        self.timeline = deque(maxlen=180)
        self._last_timeline_tick = -1

    def _discover_files(self):
        """Locate relay.log and per-client logs in `self.run_dir`."""
        files = []
        if not self.run_dir or not self.run_dir.exists():
            return files
        relay = self.run_dir / 'relay.log'
        if relay.is_file():
            files.append(('relay', None, relay))
        # Standard run layout: client1/engine-output.log, client2/engine-output.log, ...
        seen_slots = set()
        for slot in range(1, 9):
            candidates = (
                self.run_dir / f'client{slot}' / 'engine-output.log',
                self.run_dir / f'x4ls-c{slot}.log',
                self.run_dir / f'client{slot}.log',
            )
            for cand in candidates:
                if cand.is_file():
                    files.append(('client', slot, cand))
                    seen_slots.add(slot)
                    break
        # Fallback: direct log file if user passed a single file
        if self.run_dir.is_file():
            files.append(('client', 1, self.run_dir))
        return files

    def _ingest_relay_line(self, line):
        if 'TICK_DYNAMIC ' in line:
            kv = _parse_kv(line)
            self.relay['tick_dynamic'] = {
                'min': _to_int(kv.get('min'), 20),
                'max': _to_int(kv.get('max'), 60),
                'start': _to_int(kv.get('start'), 60),
                'floor': _to_int(kv.get('floor'), 20),
                'rate_60hz': _to_int(kv.get('rate_60hz')),
                'rate_120hz': _to_int(kv.get('rate_120hz')),
            }
            if self.relay['rate_epoch'] == 0:
                self.relay['current_hz'] = self.relay['tick_dynamic']['start']
                self.relay['room_hz'] = self.relay['tick_dynamic']['start']
            return True

        if 'NATIVE_GATE RATE ' in line:
            kv = _parse_kv(line)
            hz_raw = kv.get('hz', '')
            if '->' in hz_raw:
                target_hz = _to_int(hz_raw.split('->', 1)[1], self.relay['current_hz'])
            else:
                target_hz = _to_int(hz_raw, self.relay['current_hz'])
            tick = _to_int(kv.get('from') or kv.get('released'))
            self.relay['current_hz'] = target_hz
            if 'measured_hz' in kv:
                self.relay['measured_hz'] = _to_float(kv.get('measured_hz'), self.relay['measured_hz'])
            self.relay['room_hz'] = _to_int(kv.get('room_hz'), target_hz)
            self.relay['busy_ms'] = _to_float(kv.get('busy_ms'))
            self.relay['busy_slot'] = _to_int(kv.get('slot'))
            self.relay['rate_epoch'] = _to_int(kv.get('epoch'))
            self.relay['rate_why'] = kv.get('why', '')
            self.relay['hz_history'].append({
                'tick': tick,
                'hz': target_hz,
                'measured_hz': round(self.relay['measured_hz'], 2),
                'busy_ms': round(self.relay['busy_ms'], 2),
                'slot': self.relay['busy_slot'],
                'why': self.relay['rate_why'],
            })
            return True

        if 'NATIVE_GATE PLAN ' in line:
            kv = _parse_kv(line)
            self.relay['plan'] = {
                'epoch': _to_int(kv.get('epoch')),
                'k': _to_int(kv.get('k')),
                'lag': _to_int(kv.get('lag')),
                'pilot_delay': _to_int(kv.get('pilot_delay')),
                'rtt_p90_ms': _to_float(kv.get('rtt_p90_ms')),
                's1_ms': _to_float(kv.get('s1')),
                's2_ms': _to_float(kv.get('s2')),
                'window': _to_int(kv.get('window')),
            }
            return True

        if 'NATIVE_GATE STALL ' in line:
            kv = _parse_kv(line)
            self.relay['stalls'] += 1
            self.relay['last_stall'] = {
                'slot': _to_int(kv.get('slot')),
                'tick': _to_int(kv.get('tick')),
                'waited_ms': _to_int(kv.get('waited_ms')),
            }
            return True

        if 'DESYNC' in line and 'NATIVE_GATE' in line:
            self.relay['desyncs'] += 1
            return True

        return False

    def _record_timeline_point(self):
        max_tick = max((c.latest_tick for c in self.clients.values()), default=0)
        if max_tick <= 0 or (max_tick - self._last_timeline_tick) < 30:
            return
        self._last_timeline_tick = max_tick
        c1 = self.clients.get(1)
        c2 = self.clients.get(2)
        self.timeline.append({
            'tick': max_tick,
            'hz': self.relay['current_hz'],
            'measured_hz': round(self.relay['measured_hz'], 1),
            'c1_sim_us': c1.sim_us if c1 else 0,
            'c2_sim_us': c2.sim_us if c2 else 0,
            'c1_sector': c1.sector if c1 else '',
            'c2_sector': c2.sector if c2 else '',
            'c1_activity': c1.activity if c1 else '',
            'c2_activity': c2.activity if c2 else '',
        })

    def poll(self):
        """Read any newly appended bytes across relay and client logs. Returns count of newly parsed lines."""
        with self._lock:
            new_lines = 0
            for kind, slot, path in self._discover_files():
                key = str(path)
                try:
                    size = path.stat().st_size
                except OSError:
                    continue
                offset = self._offsets.get(key, 0)
                if size < offset:
                    offset = 0
                    self._remainders.pop(key, None)
                if size == offset:
                    continue
                try:
                    with path.open('rb') as fh:
                        fh.seek(offset)
                        chunk = fh.read()
                except OSError:
                    continue
                self._offsets[key] = offset + len(chunk)
                text = self._remainders.get(key, '') + chunk.decode('utf-8', errors='replace')
                parts = text.splitlines(keepends=True)
                rem = ''
                if parts and not parts[-1].endswith(('\n', '\r')):
                    rem = parts.pop()
                self._remainders[key] = rem
                for raw_line in parts:
                    line = raw_line.rstrip('\r\n')
                    if not line:
                        continue
                    self.lines_parsed += 1
                    new_lines += 1
                    if kind == 'relay':
                        self._ingest_relay_line(line)
                    else:
                        client = self.clients.get(slot)
                        if client is None:
                            client = ClientState(slot)
                            self.clients[slot] = client
                        if client.ingest_line(line):
                            self._record_timeline_point()
            return new_lines

    def _compute_sharding_summary(self):
        c1 = self.clients.get(1)
        c2 = self.clients.get(2)
        # Estimate CPU capacity share inversely proportional to median sim_us (faster PC takes larger share)
        p1_sim = _percentile(c1._sim_window, 50) if (c1 and c1._sim_window) else 0.0
        p2_sim = _percentile(c2._sim_window, 50) if (c2 and c2._sim_window) else 0.0
        if p1_sim > 100 and p2_sim > 100:
            inv1 = 1.0 / p1_sim
            inv2 = 1.0 / p2_sim
            p1_pct = int(round(100.0 * inv1 / (inv1 + inv2)))
            p1_pct = max(20, min(80, p1_pct))
        else:
            p1_pct = 50
        p2_pct = 100 - p1_pct

        # Bubble status from live satt_* telemetry if present, else inferred from sector indices
        satt = c1.satt if c1 else {}
        p1_idx = c1.sector_idx if (c1 and c1.sector_idx is not None) else 0
        p2_idx = c2.sector_idx if (c2 and c2.sector_idx is not None) else (p1_idx if (c1 and c2 and c1.sector and c1.sector == c2.sector) else 5)
        if satt.get('bubbles', 0) > 0:
            bubbles = satt['bubbles']
            merged = bubbles == 1
        elif c1 and c2 and c1.sector and c2.sector:
            merged = c1.sector.lower() == c2.sector.lower()
            bubbles = 1 if merged else 2
        else:
            merged = False
            bubbles = 2

        return {
            'p1_cpu_pct': p1_pct,
            'p2_cpu_pct': p2_pct,
            'p1_sector_idx': p1_idx,
            'p2_sector_idx': p2_idx,
            'bubbles': bubbles,
            'merged': merged,
            'merges': satt.get('merges', 0),
            'splits': satt.get('splits', 0),
            'would_split': satt.get('would_split', 0),
        }

    def snapshot(self):
        with self._lock:
            relay_copy = dict(self.relay)
            relay_copy['hz_history'] = list(self.relay['hz_history'])
            clients_out = {str(slot): c.to_dict() for slot, c in sorted(self.clients.items())}
            files = [str(p.relative_to(self.run_dir)) if self.run_dir and p != self.run_dir else p.name
                     for _, _, p in self._discover_files()]
            return {
                'mode': 'run' if self.run_dir else 'demo',
                'ts': round(time.time(), 3),
                'run_id': self.run_dir.name if self.run_dir else 'demo',
                'run_dir': str(self.run_dir) if self.run_dir else '',
                'files_found': files,
                'lines_parsed': self.lines_parsed,
                'relay': relay_copy,
                'clients': clients_out,
                'sharding': self._compute_sharding_summary(),
                'timeline': list(self.timeline),
            }


# ---- Embedded Self-Contained Dark Tactical UI (Zero External CDN Required) ----

HTML_PAGE = r"""<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>X4 MP — Split-Attention &amp; Sector Sharding Diagnostic Map</title>
  <style>
    :root {
      --bg: #070b14;
      --panel: #0d1424;
      --panel-alt: #111b30;
      --border: rgba(148, 163, 184, 0.18);
      --fg: #f1f5f9;
      --muted: #94a3b8;
      --p1: #38bdf8;
      --p2: #f59e0b;
      --mg: #a855f7;
      --ok: #22c55e;
      --bad: #ef4444;
    }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      padding: 14px 18px 20px;
      background: radial-gradient(circle at 20% 0%, #0f1b33 0%, var(--bg) 55%);
      color: var(--fg);
      font-family: system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
      font-size: 13px;
      line-height: 1.4;
      user-select: none;
    }
    .shell { max-width: 1360px; margin: 0 auto; display: flex; flex-direction: column; gap: 12px; }
    .topbar {
      display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px;
      background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 10px 14px;
    }
    .brand { display: flex; align-items: center; gap: 10px; }
    .brand h1 { margin: 0; font-size: 15px; font-weight: 700; letter-spacing: 0.02em; }
    .subtag {
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 11px; color: var(--muted); padding: 2px 7px; border-radius: 999px;
      background: rgba(148, 163, 184, 0.10); border: 1px solid var(--border);
    }
    .controls { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
    .btn-group { display: inline-flex; border: 1px solid var(--border); border-radius: 6px; overflow: hidden; }
    button {
      background: var(--panel-alt); color: var(--muted); border: none; padding: 5px 10px;
      font-size: 12px; font-weight: 600; cursor: pointer; transition: background 0.15s, color 0.15s;
    }
    button:hover { color: var(--fg); background: rgba(56, 189, 248, 0.14); }
    button.active { background: rgba(56, 189, 248, 0.22); color: var(--fg); }
    button.primary { background: #0284c7; color: #fff; border-radius: 6px; }
    button.primary:hover { background: #0369a1; }
    .slider-wrap { display: inline-flex; align-items: center; gap: 7px; color: var(--muted); font-size: 12px; }
    input[type="range"] { width: 92px; accent-color: var(--p1); cursor: pointer; }
    .mono { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-variant-numeric: tabular-nums; }
    .pill {
      padding: 4px 10px; border-radius: 6px; font-size: 12px; font-weight: 700; border: 1px solid var(--border);
      background: rgba(56, 189, 248, 0.12); color: var(--p1);
    }
    .main-grid { display: grid; grid-template-columns: 1.55fr 1fr; gap: 12px; align-items: stretch; }
    @media (max-width: 980px) { .main-grid { grid-template-columns: 1fr; } }
    .card {
      background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 12px 14px;
      display: flex; flex-direction: column; gap: 10px; min-width: 0;
    }
    .card-head {
      display: flex; align-items: center; justify-content: space-between; gap: 8px;
      border-bottom: 1px solid var(--border); padding-bottom: 7px;
    }
    .card-title { font-size: 12px; font-weight: 700; letter-spacing: 0.05em; text-transform: uppercase; color: var(--muted); }
    #mapCanvas { width: 100%; height: 420px; display: block; border-radius: 8px; }
    .legend {
      display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px;
      padding-top: 6px; border-top: 1px solid var(--border); font-size: 12px; color: var(--muted);
    }
    .legend-items { display: flex; flex-wrap: wrap; gap: 12px; }
    .dot { display: inline-block; width: 9px; height: 9px; border-radius: 50%; margin-right: 5px; vertical-align: middle; }
    .kpi-grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
    .kpi {
      background: var(--panel-alt); border: 1px solid var(--border); border-radius: 8px; padding: 8px 10px;
    }
    .kpi-label { font-size: 11px; color: var(--muted); }
    .kpi-val { font-size: 18px; font-weight: 700; margin-top: 2px; }
    .kpi-sub { font-size: 11px; color: var(--muted); margin-top: 2px; }
    .spark { width: 100%; height: 76px; display: block; background: rgba(7, 11, 20, 0.55); border-radius: 6px; border: 1px solid var(--border); }
    .bottom-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
    @media (max-width: 980px) { .bottom-grid { grid-template-columns: 1fr; } }
    .bar-list { display: flex; flex-direction: column; gap: 6px; }
    .bar-row { display: grid; grid-template-columns: 96px 1fr 64px; align-items: center; gap: 8px; font-size: 12px; }
    .bar-track { height: 10px; border-radius: 999px; background: rgba(148, 163, 184, 0.14); overflow: hidden; }
    .bar-fill { height: 100%; border-radius: 999px; transition: width 0.25s ease; }
    .kv-grid { display: grid; grid-template-columns: repeat(2, 1fr); gap: 6px 12px; font-size: 12px; }
    .kv-row { display: flex; justify-content: space-between; gap: 6px; padding: 4px 0; border-bottom: 1px dashed rgba(148, 163, 184, 0.12); }
    .kv-row span:first-child { color: var(--muted); }
    .scrubber {
      display: none; align-items: center; gap: 10px; padding: 8px 12px;
      background: var(--panel-alt); border: 1px solid var(--border); border-radius: 8px; font-size: 12px;
    }
    .scrubber.show { display: flex; }
    .scrubber input[type="range"] { flex: 1; width: auto; }
  </style>
</head>
<body>
  <div class="shell">
    <div class="topbar">
      <div class="brand">
        <h1>Split-Attention &amp; Sector Sharding Map</h1>
        <span id="runBadge" class="subtag">DEMO MODE</span>
        <span id="sseBadge" class="subtag">SSE: connecting...</span>
      </div>
      <div class="controls">
        <div class="btn-group">
          <button id="srcLive" type="button">Live / Replay</button>
          <button id="srcDemo" type="button" class="active">Interactive Demo</button>
        </div>
        <button id="btnPlay" type="button" class="primary">Pause</button>
        <div class="btn-group" id="demoModes">
          <button id="modeMerge" type="button" class="active">Opposite Loop</button>
          <button id="modeSpaced" type="button">Evenly Spaced</button>
        </div>
        <label class="slider-wrap">
          <span>CPU Split</span>
          <input id="cpuSlider" type="range" min="20" max="80" step="5" value="50" />
          <span id="cpuReadout" class="mono">50/50</span>
        </label>
        <div id="statePill" class="pill mono">2 BUBBLES · SPLIT</div>
      </div>
    </div>

    <div id="replayScrubber" class="scrubber">
      <span class="mono" style="color:var(--p1);font-weight:700">REPLAY</span>
      <input id="tickSlider" type="range" min="0" max="0" value="0" />
      <span id="tickReadout" class="mono">Live Tip</span>
    </div>

    <div class="main-grid">
      <div class="card">
        <div class="card-head">
          <span class="card-title">X4 Superhighway Ring · High-Attention Bubbles &amp; OOS Ownership</span>
          <span id="mapSub" class="mono" style="color:var(--muted);font-size:11px">16 sectors · LPT CPU-weighted</span>
        </div>
        <canvas id="mapCanvas"></canvas>
        <div class="legend">
          <div class="legend-items">
            <span><span class="dot" style="background:var(--p1)"></span>P1 Bubble / Sectors</span>
            <span><span class="dot" style="background:var(--p2)"></span>P2 Bubble / Sectors</span>
            <span><span class="dot" style="background:var(--mg)"></span>Merged Lockstep Bubble</span>
          </div>
          <div id="statsLine" class="mono">P1: 8 sec · P2: 8 sec · Merges: 0 · Splits: 0</div>
        </div>
      </div>

      <div class="card">
        <div class="card-head">
          <span class="card-title">Live Tick Rate &amp; Per-PC Step Budget</span>
          <span id="planLine" class="mono" style="color:var(--muted);font-size:11px">k=— · lag=— · rtt=—</span>
        </div>
        <div class="kpi-grid">
          <div class="kpi">
            <div class="kpi-label">Dynamic Rate</div>
            <div id="kpiHz" class="kpi-val mono" style="color:var(--ok)">60 Hz</div>
            <div id="kpiHzSub" class="kpi-sub mono">meas — · room —</div>
          </div>
          <div class="kpi">
            <div class="kpi-label">P1 sim / outside</div>
            <div id="kpiC1" class="kpi-val mono" style="color:var(--p1)">—</div>
            <div id="kpiC1Sub" class="kpi-sub mono">p50 — · p95 —</div>
          </div>
          <div class="kpi">
            <div class="kpi-label">P2 sim / outside</div>
            <div id="kpiC2" class="kpi-val mono" style="color:var(--p2)">—</div>
            <div id="kpiC2Sub" class="kpi-sub mono">p50 — · p95 —</div>
          </div>
        </div>
        <div>
          <div class="kpi-label" style="margin-bottom:4px">Dynamic Hz &amp; Relay Busy (ms)</div>
          <canvas id="hzSpark" class="spark"></canvas>
        </div>
        <div>
          <div class="kpi-label" style="margin-bottom:4px">Per-PC sim_us (Cyan = P1, Amber = P2)</div>
          <canvas id="simSpark" class="spark"></canvas>
        </div>
      </div>
    </div>

    <div class="bottom-grid">
      <div class="card">
        <div class="card-head">
          <span class="card-title">SPIKE / Step Slot Breakdown</span>
          <span id="spikeMeta" class="mono" style="color:var(--muted);font-size:11px">waiting for telemetry</span>
        </div>
        <div id="spikeBars" class="bar-list"></div>
      </div>

      <div class="card">
        <div class="card-head">
          <span class="card-title">Split-Attention, ViewPoints &amp; OOS Sharding Telemetry</span>
          <span id="liveTickBadge" class="mono" style="color:var(--muted);font-size:11px">tick 0</span>
        </div>
        <div id="telemetryGrid" class="kv-grid mono"></div>
      </div>
    </div>
  </div>

  <script>
    const INITIAL_STATE = __INITIAL_STATE__;
    const RING_SECTORS = __RING_SECTORS__;
    const OUTER_SECTORS = __OUTER_SECTORS__;
    const ALL_SECTORS = [...RING_SECTORS, ...OUTER_SECTORS];

    const canvas = document.getElementById('mapCanvas');
    const ctx = canvas.getContext('2d');
    const hzSpark = document.getElementById('hzSpark');
    const simSpark = document.getElementById('simSpark');
    const btnPlay = document.getElementById('btnPlay');
    const srcLive = document.getElementById('srcLive');
    const srcDemo = document.getElementById('srcDemo');
    const demoModes = document.getElementById('demoModes');
    const modeMerge = document.getElementById('modeMerge');
    const modeSpaced = document.getElementById('modeSpaced');
    const cpuSlider = document.getElementById('cpuSlider');
    const cpuReadout = document.getElementById('cpuReadout');
    const statePill = document.getElementById('statePill');
    const statsLine = document.getElementById('statsLine');
    const runBadge = document.getElementById('runBadge');
    const sseBadge = document.getElementById('sseBadge');
    const replayScrubber = document.getElementById('replayScrubber');
    const tickSlider = document.getElementById('tickSlider');
    const tickReadout = document.getElementById('tickReadout');

    let serverState = INITIAL_STATE;
    let viewSource = INITIAL_STATE.mode === 'run' ? 'live' : 'demo';
    let playing = true;
    let demoMode = 'merge';
    let p1CpuPct = 50;
    let manualSlider = false;
    let p1Pos = 0.0;
    let p2Pos = 5.0;
    let merged = false;
    let merges = 0;
    let splits = 0;
    let eventBanner = '';
    let eventFlash = 0;
    let lastTs = performance.now();
    let scrubIndex = -1; // -1 = live tip

    function palette() {
      return {
        bg: 'rgba(10, 15, 26, 0.85)',
        grid: 'rgba(148, 163, 184, 0.07)',
        hwy: 'rgba(56, 189, 248, 0.36)',
        hwyDash: 'rgba(125, 211, 252, 0.65)',
        gate: 'rgba(148, 163, 184, 0.30)',
        text: '#f1f5f9',
        subtext: '#cbd5e1',
        p1: '#38bdf8',
        p1Fill: 'rgba(56, 189, 248, 0.18)',
        p1HaFill: 'rgba(56, 189, 248, 0.38)',
        p2: '#f59e0b',
        p2Fill: 'rgba(245, 158, 11, 0.18)',
        p2HaFill: 'rgba(245, 158, 11, 0.38)',
        mg: '#a855f7',
        mgFill: 'rgba(168, 85, 247, 0.36)',
      };
    }

    function ringDelta(a, b) {
      const d = Math.abs(a - b) % RING_SECTORS.length;
      return d > RING_SECTORS.length / 2 ? RING_SECTORS.length - d : d;
    }

    function pointOnRing(t, W, H) {
      const n = RING_SECTORS.length;
      const wrapped = ((t % n) + n) % n;
      const i0 = Math.floor(wrapped);
      const i1 = (i0 + 1) % n;
      const f = wrapped - i0;
      const sPrev = RING_SECTORS[(i0 - 1 + n) % n];
      const s0 = RING_SECTORS[i0];
      const s1 = RING_SECTORS[i1];
      const sNext = RING_SECTORS[(i1 + 1) % n];
      const f2 = f * f, f3 = f2 * f;
      const cr = (p0, p1, p2, p3) =>
        0.5 * ((2 * p1) + (-p0 + p2) * f + (2 * p0 - 5 * p1 + 4 * p2 - p3) * f2 + (-p0 + 3 * p1 - 3 * p2 + p3) * f3);
      return {
        x: cr(sPrev.nx, s0.nx, s1.nx, sNext.nx) * W,
        y: cr(sPrev.ny, s0.ny, s1.ny, sNext.ny) * H,
        sectorIdx: Math.round(wrapped) % n,
      };
    }

    function assignSectors(p1Sec, p2Sec, isMerged) {
      const n = RING_SECTORS.length;
      const p1Ha = new Set([p1Sec, (p1Sec + 1) % n, (p1Sec - 1 + n) % n]);
      const p2Ha = new Set([p2Sec, (p2Sec + 1) % n, (p2Sec - 1 + n) % n]);
      const owner = new Array(ALL_SECTORS.length).fill(0);
      const isHa = new Array(ALL_SECTORS.length).fill(false);
      let load1 = 0, load2 = 0;
      const w1 = p1CpuPct, w2 = 100 - p1CpuPct;
      for (let i = 0; i < n; i++) {
        const in1 = p1Ha.has(i), in2 = p2Ha.has(i);
        if (isMerged && (in1 || in2)) {
          owner[i] = 3; isHa[i] = true; load1 += RING_SECTORS[i].load * 0.6; load2 += RING_SECTORS[i].load * 0.6;
        } else if (in1 && !in2) {
          owner[i] = 1; isHa[i] = true; load1 += RING_SECTORS[i].load;
        } else if (in2 && !in1) {
          owner[i] = 2; isHa[i] = true; load2 += RING_SECTORS[i].load;
        } else if (in1 && in2) {
          owner[i] = 3; isHa[i] = true;
        }
      }
      const oos = ALL_SECTORS.filter(s => owner[s.id] === 0).sort((a, b) => b.load - a.load);
      for (const s of oos) {
        if ((load1 + s.load) / w1 <= (load2 + s.load) / w2) {
          owner[s.id] = 1; load1 += s.load;
        } else {
          owner[s.id] = 2; load2 += s.load;
        }
      }
      return { owner, isHa };
    }

    function drawHex(cx, cy, r, fill, stroke, lineWidth) {
      ctx.beginPath();
      for (let k = 0; k < 6; k++) {
        const a = (Math.PI / 3) * k - Math.PI / 6;
        const x = cx + r * Math.cos(a), y = cy + r * Math.sin(a);
        if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.closePath();
      ctx.fillStyle = fill; ctx.fill();
      ctx.strokeStyle = stroke; ctx.lineWidth = lineWidth; ctx.stroke();
    }

    function drawBubbleArc(centerT, span, radiusPx, color, dashOffset, W, H, label) {
      const steps = 40, pts = [];
      for (let i = 0; i <= steps; i++) {
        pts.push(pointOnRing(centerT - span + (2 * span * i) / steps, W, H));
      }
      ctx.save();
      ctx.lineCap = 'round'; ctx.lineJoin = 'round';
      ctx.beginPath();
      pts.forEach((p, idx) => idx === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y));
      ctx.strokeStyle = color; ctx.globalAlpha = 0.14; ctx.lineWidth = radiusPx * 2; ctx.stroke();
      ctx.globalAlpha = 0.92; ctx.lineWidth = 3; ctx.setLineDash([10, 6]); ctx.lineDashOffset = -dashOffset;
      ctx.strokeStyle = color;
      const leftPts = [], rightPts = [];
      for (let i = 0; i < pts.length; i++) {
        const prev = pts[Math.max(0, i - 1)], next = pts[Math.min(pts.length - 1, i + 1)];
        const dx = next.x - prev.x, dy = next.y - prev.y, len = Math.hypot(dx, dy) || 1;
        const nx = -dy / len, ny = dx / len;
        leftPts.push({ x: pts[i].x + nx * radiusPx, y: pts[i].y + ny * radiusPx });
        rightPts.push({ x: pts[i].x - nx * radiusPx, y: pts[i].y - ny * radiusPx });
      }
      const angStart = Math.atan2(pts[1].y - pts[0].y, pts[1].x - pts[0].x);
      const angEnd = Math.atan2(pts[pts.length - 1].y - pts[pts.length - 2].y, pts[pts.length - 1].x - pts[pts.length - 2].x);
      ctx.beginPath();
      leftPts.forEach((p, i) => i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y));
      ctx.arc(pts[pts.length - 1].x, pts[pts.length - 1].y, radiusPx, angEnd + Math.PI / 2, angEnd - Math.PI / 2, true);
      for (let i = rightPts.length - 1; i >= 0; i--) ctx.lineTo(rightPts[i].x, rightPts[i].y);
      ctx.arc(pts[0].x, pts[0].y, radiusPx, angStart - Math.PI / 2, angStart + Math.PI / 2, true);
      ctx.closePath();
      ctx.stroke();
      if (label) {
        const mid = pts[Math.floor(pts.length / 2)];
        ctx.setLineDash([]);
        ctx.font = '600 12px ui-monospace, SFMono-Regular, Menlo, monospace';
        const tw = ctx.measureText(label).width;
        const bx = Math.max(8, Math.min(W - tw - 16, mid.x - tw / 2 - 6));
        const by = Math.max(10, Math.min(H - 26, mid.y - radiusPx - 22));
        ctx.globalAlpha = 0.92; ctx.fillStyle = 'rgba(15,23,42,0.92)';
        ctx.beginPath(); ctx.roundRect(bx, by, tw + 12, 20, 4); ctx.fill();
        ctx.strokeStyle = color; ctx.lineWidth = 1.25; ctx.stroke();
        ctx.fillStyle = color; ctx.textAlign = 'left'; ctx.textBaseline = 'middle';
        ctx.fillText(label, bx + 6, by + 10.5);
      }
      ctx.restore();
    }

    function drawShip(pos, heading, color, tag) {
      ctx.save();
      ctx.translate(pos.x, pos.y); ctx.rotate(heading);
      ctx.beginPath(); ctx.arc(0, 0, 12, 0, Math.PI * 2);
      ctx.fillStyle = color; ctx.globalAlpha = 0.28; ctx.fill();
      ctx.globalAlpha = 1;
      ctx.beginPath();
      ctx.moveTo(10, 0); ctx.lineTo(-7, -6); ctx.lineTo(-3.5, 0); ctx.lineTo(-7, 6);
      ctx.closePath();
      ctx.fillStyle = color; ctx.fill();
      ctx.strokeStyle = '#fff'; ctx.lineWidth = 1.4; ctx.stroke();
      ctx.restore();
      ctx.save();
      ctx.font = '700 12px ui-monospace, SFMono-Regular, Menlo, monospace';
      ctx.textAlign = 'center'; ctx.textBaseline = 'bottom'; ctx.fillStyle = color;
      ctx.fillText(tag, pos.x, pos.y - 12);
      ctx.restore();
    }

    function fmtMs(us) {
      if (us == null || isNaN(us)) return '—';
      return (us / 1000).toFixed(1) + ' ms';
    }

    function drawSpark(el, seriesList, yMin, yMax) {
      const dpr = window.devicePixelRatio || 1;
      const rect = el.getBoundingClientRect();
      const W = Math.max(180, Math.floor(rect.width)), H = Math.max(60, Math.floor(rect.height));
      if (el.width !== W * dpr || el.height !== H * dpr) { el.width = W * dpr; el.height = H * dpr; }
      const c = el.getContext('2d');
      c.setTransform(dpr, 0, 0, dpr, 0, 0);
      c.clearRect(0, 0, W, H);
      c.strokeStyle = 'rgba(148,163,184,0.12)'; c.lineWidth = 1;
      for (let g = 1; g <= 3; g++) {
        const y = (H / 4) * g;
        c.beginPath(); c.moveTo(0, y); c.lineTo(W, y); c.stroke();
      }
      const allVals = seriesList.flatMap(s => s.vals);
      if (!allVals.length) {
        c.fillStyle = '#64748b'; c.font = '11px ui-monospace, monospace';
        c.fillText('No live samples yet (switch to --run / --latest)', 10, H / 2 + 4);
        return;
      }
      const lo = yMin != null ? yMin : Math.min(...allVals);
      const hi = Math.max(lo + 1, yMax != null ? yMax : Math.max(...allVals));
      for (const s of seriesList) {
        if (s.vals.length < 2) continue;
        c.beginPath();
        s.vals.forEach((v, i) => {
          const x = 6 + ((W - 12) * i) / (s.vals.length - 1);
          const norm = Math.max(0, Math.min(1, (v - lo) / (hi - lo)));
          const y = H - 6 - norm * (H - 12);
          if (i === 0) c.moveTo(x, y); else c.lineTo(x, y);
        });
        c.strokeStyle = s.color; c.lineWidth = 2; c.stroke();
      }
      c.fillStyle = '#94a3b8'; c.font = '10px ui-monospace, monospace';
      c.fillText(hi.toFixed(0), 6, 12);
      c.fillText(lo.toFixed(0), 6, H - 4);
    }

    function renderTelemetry(st) {
      const relay = st.relay || {};
      const c1 = (st.clients || {})['1'];
      const c2 = (st.clients || {})['2'];
      const sh = st.sharding || {};

      runBadge.textContent = viewSource === 'live'
        ? `RUN: ${st.run_id || 'none'} (${st.lines_parsed || 0} lines)`
        : 'DEMO MODE';

      if (viewSource === 'live' && !manualSlider && sh.p1_cpu_pct) {
        p1CpuPct = sh.p1_cpu_pct;
        cpuSlider.value = String(p1CpuPct);
        cpuReadout.textContent = `${p1CpuPct}/${100 - p1CpuPct}`;
      }

      // Replay scrubber visibility
      const tl = st.timeline || [];
      if (viewSource === 'live' && tl.length > 1) {
        replayScrubber.classList.add('show');
        tickSlider.max = String(tl.length - 1);
        if (scrubIndex < 0 || scrubIndex >= tl.length) {
          tickSlider.value = String(tl.length - 1);
          tickReadout.textContent = `Live Tip (tick ${tl[tl.length - 1].tick})`;
        } else {
          const pt = tl[scrubIndex];
          tickReadout.textContent = `Replay tick ${pt.tick} · ${pt.hz} Hz`;
        }
      } else {
        replayScrubber.classList.remove('show');
      }

      const plan = relay.plan || {};
      document.getElementById('planLine').textContent =
        plan.k ? `k=${plan.k} · lag=${plan.lag} · pilot=${plan.pilot_delay} · rtt90=${plan.rtt_p90_ms}ms`
               : 'k=— · lag=— · rtt=—';
      document.getElementById('kpiHz').textContent = `${relay.current_hz || 60} Hz`;
      document.getElementById('kpiHzSub').textContent =
        `meas ${(relay.measured_hz || 0).toFixed(1)} · busy ${(relay.busy_ms || 0).toFixed(1)}ms (P${relay.busy_slot || '—'})`;

      if (c1) {
        document.getElementById('kpiC1').textContent = `${fmtMs(c1.sim_us)} / ${fmtMs(c1.outside_us)}`;
        document.getElementById('kpiC1Sub').textContent = `p50 ${fmtMs(c1.sim_p50_us)} · p95 ${fmtMs(c1.sim_p95_us)}`;
      }
      if (c2) {
        document.getElementById('kpiC2').textContent = `${fmtMs(c2.sim_us)} / ${fmtMs(c2.outside_us)}`;
        document.getElementById('kpiC2Sub').textContent = `p50 ${fmtMs(c2.sim_p50_us)} · p95 ${fmtMs(c2.sim_p95_us)}`;
      }

      const hzVals = (relay.hz_history || []).map(h => h.hz);
      const measVals = (relay.hz_history || []).map(h => h.measured_hz);
      drawSpark(hzSpark, [
        { color: '#22c55e', vals: hzVals },
        { color: '#38bdf8', vals: measVals },
      ], 0, Math.max(60, ...(hzVals.length ? hzVals : [60])));

      const s1Vals = (c1 && c1.history ? c1.history : []).map(h => Math.min(80, h.sim_us / 1000));
      const s2Vals = (c2 && c2.history ? c2.history : []).map(h => Math.min(80, h.sim_us / 1000));
      drawSpark(simSpark, [
        { color: '#38bdf8', vals: s1Vals },
        { color: '#f59e0b', vals: s2Vals },
      ], 0, null);

      // SPIKE / step breakdown bars
      const srcClient = c1 || c2;
      const barHost = document.getElementById('spikeBars');
      const spikeMeta = document.getElementById('spikeMeta');
      barHost.innerHTML = '';
      if (srcClient && srcClient.spike_slots) {
        const entries = Object.entries(srcClient.spike_slots).sort((a, b) => b[1] - a[1]);
        const maxV = Math.max(1, ...entries.map(e => e[1]));
        const colors = ['#a855f7', '#38bdf8', '#f59e0b', '#22c55e', '#ec4899', '#eab308', '#14b8a6', '#94a3b8'];
        spikeMeta.textContent = srcClient.spike_source === 'spike'
          ? `SPIKE tick ${srcClient.spike_tick} · ${fmtMs(srcClient.spike_total_us)} (${srcClient.spike_count} spikes)`
          : `FRAME_TIMING tick ${srcClient.spike_tick} · ${fmtMs(srcClient.spike_total_us)}`;
        entries.forEach(([name, us], idx) => {
          const row = document.createElement('div');
          row.className = 'bar-row mono';
          const pct = Math.max(2, Math.round((us / maxV) * 100));
          row.innerHTML = `
            <span style="color:var(--muted)">${name}</span>
            <div class="bar-track"><div class="bar-fill" style="width:${pct}%;background:${colors[idx % colors.length]}"></div></div>
            <span style="text-align:right">${fmtMs(us)}</span>`;
          barHost.appendChild(row);
        });
      } else {
        spikeMeta.textContent = 'Demo mode (use --run / --latest for live slot breakdown)';
        const demoSlots = [
          ['s1_ev', 1100], ['s2_ai', 2800], ['s3_move', 4200],
          ['s4_phys', 1950], ['s5_nav', 2400], ['s9_other', 1350],
        ];
        demoSlots.forEach(([name, us], idx) => {
          const row = document.createElement('div');
          row.className = 'bar-row mono';
          const pct = Math.round((us / 4200) * 100);
          row.innerHTML = `
            <span style="color:var(--muted)">${name}</span>
            <div class="bar-track"><div class="bar-fill" style="width:${pct}%;background:${idx % 2 ? '#38bdf8' : '#a855f7'}"></div></div>
            <span style="text-align:right">${fmtMs(us)}</span>`;
          barHost.appendChild(row);
        });
      }

      // Split-attention, ViewPoints, OOS sharding KV grid
      const vp = (c1 && c1.view_points) || {};
      const satt = (c1 && c1.satt) || {};
      const osd = (c1 && c1.oos_stride) || {};
      const osh = (c1 && c1.oos_shard) || {};
      document.getElementById('liveTickBadge').textContent =
        `tick ${Math.max(c1 ? c1.latest_tick : 0, c2 ? c2.latest_tick : 0)}`;
      const rows = [
        ['P1 Sector', (c1 && c1.sector) ? `${c1.sector} (${c1.activity || '—'})` : 'Demo Ring'],
        ['P2 Sector', (c2 && c2.sector) ? `${c2.sector} (${c2.activity || '—'})` : 'Demo Ring'],
        ['ViewPoints', vp.viewpoints ? `${vp.viewpoints} (${(vp.ids || []).join(',')})` : '—'],
        ['VP Differ / Moves', vp.viewpoints ? `${vp.total_differ || 0} / ${vp.sector_moves || 0}` : '—'],
        ['SATT Mode / Bubbles', `${satt.mode || 0} / ${sh.bubbles || 2}`],
        ['SATT Merges / Splits', `${satt.merges || 0} / ${satt.splits || 0}`],
        ['OOS Stride Skips', `${osd.s_skip || 0} / ${osd.s_seen || 0}`],
        ['OOS Shard Own/Rem', `${osh.own || 0} / ${osh.rem || 0} (${osh.offpm || 0}‰)`],
        ['Relay Stalls / Desyncs', `${relay.stalls || 0} / ${relay.desyncs || 0}`],
        ['CPU Headroom Split', `P1 ${p1CpuPct}% · P2 ${100 - p1CpuPct}%`],
      ];
      document.getElementById('telemetryGrid').innerHTML = rows
        .map(([k, v]) => `<div class="kv-row"><span>${k}</span><span>${v}</span></div>`).join('');
    }

    function drawMap(now) {
      const dt = Math.min(0.05, (now - lastTs) / 1000);
      lastTs = now;
      const dpr = window.devicePixelRatio || 1;
      const rect = canvas.getBoundingClientRect();
      const W = Math.max(320, Math.floor(rect.width));
      const H = Math.max(300, Math.floor(rect.height));
      if (canvas.width !== Math.floor(W * dpr) || canvas.height !== Math.floor(H * dpr)) {
        canvas.width = Math.floor(W * dpr); canvas.height = Math.floor(H * dpr);
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

      if (viewSource === 'demo') {
        if (playing) {
          if (demoMode === 'spaced') {
            p1Pos = (p1Pos + dt * 0.62) % RING_SECTORS.length;
            p2Pos = (p1Pos + RING_SECTORS.length / 2) % RING_SECTORS.length;
          } else {
            p1Pos = (p1Pos + dt * 0.62) % RING_SECTORS.length;
            p2Pos = (p2Pos - dt * 0.62 + RING_SECTORS.length) % RING_SECTORS.length;
          }
        }
        const gap = ringDelta(p1Pos, p2Pos);
        if (!merged && gap <= 1.85) {
          merged = true; merges++;
          eventBanner = 'BUBBLES MERGED → 1 UNIFIED LOCKSTEP BUBBLE (X4SA HEAL)'; eventFlash = 1.0;
        } else if (merged && gap >= 2.25) {
          merged = false; splits++;
          eventBanner = 'BUBBLES DIVERGED → 2 INDEPENDENT ATTENTION BUBBLES'; eventFlash = 1.0;
        }
      } else {
        const sh = serverState.sharding || {};
        const target1 = (sh.p1_sector_idx || 0) % RING_SECTORS.length;
        const target2 = (sh.p2_sector_idx != null ? sh.p2_sector_idx : 5) % RING_SECTORS.length;
        p1Pos += (target1 - p1Pos) * Math.min(1, dt * 6);
        p2Pos += (target2 - p2Pos) * Math.min(1, dt * 6);
        const liveMerged = Boolean(sh.merged);
        if (liveMerged !== merged) {
          merged = liveMerged;
          eventBanner = merged ? 'LIVE BUBBLES MERGED (SHARED SECTOR)' : 'LIVE BUBBLES SPLIT';
          eventFlash = 1.0;
        }
        merges = sh.merges || merges;
        splits = sh.splits || splits;
      }
      if (eventFlash > 0) eventFlash = Math.max(0, eventFlash - dt * 0.55);

      const pal = palette();
      ctx.clearRect(0, 0, W, H);
      ctx.fillStyle = pal.bg;
      ctx.beginPath(); ctx.roundRect(0, 0, W, H, 8); ctx.fill();

      ctx.strokeStyle = pal.grid; ctx.lineWidth = 1;
      for (let x = 32; x < W; x += 32) { ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, H); ctx.stroke(); }
      for (let y = 32; y < H; y += 32) { ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(W, y); ctx.stroke(); }

      const p1Pt = pointOnRing(p1Pos, W, H);
      const p2Pt = pointOnRing(p2Pos, W, H);
      const p1Next = pointOnRing(p1Pos + 0.05, W, H);
      const p2Dir = (viewSource === 'demo' && demoMode === 'merge') ? -0.05 : 0.05;
      const p2Next = pointOnRing(p2Pos + p2Dir, W, H);
      const { owner, isHa } = assignSectors(p1Pt.sectorIdx, p2Pt.sectorIdx, merged);

      // OOS jump gates
      ctx.save(); ctx.strokeStyle = pal.gate; ctx.lineWidth = 1.5; ctx.setLineDash([4, 4]);
      for (const s of OUTER_SECTORS) {
        const t = RING_SECTORS[s.link];
        ctx.beginPath(); ctx.moveTo(s.nx * W, s.ny * H); ctx.lineTo(t.nx * W, t.ny * H); ctx.stroke();
      }
      ctx.restore();

      // Superhighway ring
      ctx.save(); ctx.beginPath();
      for (let i = 0; i <= 120; i++) {
        const pt = pointOnRing((i / 120) * RING_SECTORS.length, W, H);
        if (i === 0) ctx.moveTo(pt.x, pt.y); else ctx.lineTo(pt.x, pt.y);
      }
      ctx.closePath();
      ctx.strokeStyle = pal.hwy; ctx.lineWidth = 7; ctx.stroke();
      ctx.strokeStyle = pal.hwyDash; ctx.lineWidth = 2; ctx.setLineDash([8, 8]);
      ctx.lineDashOffset = -(now * 0.03); ctx.stroke();
      ctx.restore();

      // Sector hexes
      const hexR = Math.max(21, Math.min(28, Math.min(W, H) * 0.075));
      let c1Count = 0, c2Count = 0, cmCount = 0;
      for (const s of ALL_SECTORS) {
        const x = s.nx * W, y = s.ny * H, own = owner[s.id], ha = isHa[s.id];
        let fill, stroke;
        if (own === 3) { fill = pal.mgFill; stroke = pal.mg; cmCount++; }
        else if (own === 1) { fill = ha ? pal.p1HaFill : pal.p1Fill; stroke = pal.p1; c1Count++; }
        else { fill = ha ? pal.p2HaFill : pal.p2Fill; stroke = pal.p2; c2Count++; }
        drawHex(x, y, hexR, fill, stroke, ha ? 2.4 : 1.4);
        ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
        ctx.font = '700 12px system-ui, sans-serif'; ctx.fillStyle = pal.text;
        ctx.fillText(s.code, x, y - 4);
        ctx.font = '600 11px ui-monospace, monospace';
        ctx.fillStyle = own === 3 ? pal.mg : (own === 1 ? pal.p1 : pal.p2);
        ctx.fillText(own === 3 ? 'BOTH' : (own === 1 ? 'P1' : 'P2'), x, y + 9);
      }

      // Dynamic Attention Bubble Contours (2 colors -> 1 violet unified hull -> 2 colors)
      const dashOff = now * 0.028, bubbleRad = hexR + 10;
      if (!merged) {
        drawBubbleArc(p1Pos, 1.05, bubbleRad, pal.p1, dashOff, W, H, 'P1 BUBBLE');
        drawBubbleArc(p2Pos, 1.05, bubbleRad, pal.p2, dashOff, W, H, 'P2 BUBBLE');
      } else {
        const n = RING_SECTORS.length;
        const diff = ((p2Pos - p1Pos + n * 1.5) % n) - n / 2;
        const mid = (p1Pos + diff / 2 + n) % n;
        const span = Math.abs(diff) / 2 + 1.05;
        drawBubbleArc(mid, span, bubbleRad + 3, pal.mg, dashOff * 1.3, W, H, 'MERGED BUBBLE (P1 + P2)');
      }

      const h1 = Math.atan2(p1Next.y - p1Pt.y, p1Next.x - p1Pt.x);
      const h2 = Math.atan2(p2Next.y - p2Pt.y, p2Next.x - p2Pt.x);
      const laneOff = (viewSource === 'demo' && demoMode === 'merge') ? 5 : 0;
      drawShip({ x: p1Pt.x - Math.sin(h1) * laneOff, y: p1Pt.y + Math.cos(h1) * laneOff }, h1, merged ? pal.mg : pal.p1, 'P1');
      drawShip({ x: p2Pt.x - Math.sin(h2) * laneOff, y: p2Pt.y + Math.cos(h2) * laneOff }, h2, merged ? pal.mg : pal.p2, 'P2');

      // Center HUD readout
      const gap = ringDelta(p1Pos, p2Pos);
      ctx.save();
      ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
      ctx.font = '700 13px ui-monospace, monospace'; ctx.fillStyle = merged ? pal.mg : pal.text;
      ctx.fillText(merged ? '1 MERGED BUBBLE' : '2 SPLIT BUBBLES', W * 0.49, H * 0.48 - 9);
      ctx.font = '500 12px ui-monospace, monospace'; ctx.fillStyle = pal.subtext;
      ctx.fillText(viewSource === 'demo' ? `Gap: ${gap.toFixed(1)} sec · Ring Hwy` : `Live Run · ${serverState.relay?.current_hz || 60} Hz`, W * 0.49, H * 0.48 + 9);
      if (eventFlash > 0.02 && eventBanner) {
        ctx.globalAlpha = Math.min(1, eventFlash * 1.5);
        ctx.font = '600 12px ui-monospace, monospace';
        const bw = ctx.measureText(eventBanner).width + 18, bx = (W - bw) / 2, by = 10;
        ctx.fillStyle = merged ? 'rgba(168,85,247,0.22)' : 'rgba(56,189,248,0.20)';
        ctx.beginPath(); ctx.roundRect(bx, by, bw, 22, 5); ctx.fill();
        ctx.strokeStyle = merged ? pal.mg : pal.p1; ctx.lineWidth = 1.2; ctx.stroke();
        ctx.fillStyle = merged ? pal.mg : pal.p1; ctx.fillText(eventBanner, W / 2, by + 11.5);
      }
      ctx.restore();

      if (merged) {
        statePill.textContent = '1 BUBBLE · MERGED';
        statePill.style.color = '#a855f7'; statePill.style.borderColor = 'rgba(168,85,247,0.55)'; statePill.style.background = 'rgba(168,85,247,0.12)';
      } else {
        statePill.textContent = '2 BUBBLES · SPLIT';
        statePill.style.color = '#38bdf8'; statePill.style.borderColor = 'rgba(56,189,248,0.45)'; statePill.style.background = 'rgba(56,189,248,0.10)';
      }
      statsLine.textContent = cmCount > 0
        ? `Merged: ${cmCount} · P1 OOS: ${c1Count} · P2 OOS: ${c2Count} · Merges: ${merges} · Splits: ${splits}`
        : `P1: ${c1Count} sec · P2: ${c2Count} sec · Merges: ${merges} · Splits: ${splits}`;

      requestAnimationFrame(drawMap);
    }

    function setViewSource(src) {
      viewSource = src;
      srcLive.classList.toggle('active', src === 'live');
      srcDemo.classList.toggle('active', src === 'demo');
      demoModes.style.display = src === 'demo' ? 'inline-flex' : 'none';
      btnPlay.style.display = src === 'demo' ? 'inline-block' : 'none';
      renderTelemetry(serverState);
    }
    srcLive.addEventListener('click', () => setViewSource('live'));
    srcDemo.addEventListener('click', () => setViewSource('demo'));
    btnPlay.addEventListener('click', () => { playing = !playing; btnPlay.textContent = playing ? 'Pause' : 'Play'; });
    modeMerge.addEventListener('click', () => { demoMode = 'merge'; modeMerge.classList.add('active'); modeSpaced.classList.remove('active'); });
    modeSpaced.addEventListener('click', () => {
      demoMode = 'spaced'; modeSpaced.classList.add('active'); modeMerge.classList.remove('active');
      p2Pos = (p1Pos + RING_SECTORS.length / 2) % RING_SECTORS.length;
    });
    cpuSlider.addEventListener('input', () => {
      manualSlider = true;
      p1CpuPct = parseInt(cpuSlider.value, 10);
      cpuReadout.textContent = `${p1CpuPct}/${100 - p1CpuPct}`;
      renderTelemetry(serverState);
    });
    tickSlider.addEventListener('input', () => {
      const idx = parseInt(tickSlider.value, 10);
      const tl = serverState.timeline || [];
      scrubIndex = idx >= tl.length - 1 ? -1 : idx;
      renderTelemetry(serverState);
    });

    function connectSSE() {
      const es = new EventSource('/events');
      es.onopen = () => { sseBadge.textContent = 'SSE: live'; sseBadge.style.color = '#22c55e'; };
      es.onmessage = (ev) => {
        try {
          serverState = JSON.parse(ev.data);
          renderTelemetry(serverState);
        } catch (_) {}
      };
      es.onerror = () => { sseBadge.textContent = 'SSE: reconnecting...'; sseBadge.style.color = '#f59e0b'; };
    }

    setViewSource(viewSource);
    renderTelemetry(serverState);
    connectSSE();
    requestAnimationFrame(drawMap);
  </script>
</body>
</html>
"""


def build_html(initial_state):
    """Render the self-contained HTML dashboard with initial state JSON embedded."""
    return (
        HTML_PAGE
        .replace('__INITIAL_STATE__', json.dumps(initial_state))
        .replace('__RING_SECTORS__', json.dumps(RING_SECTORS))
        .replace('__OUTER_SECTORS__', json.dumps(OUTER_SECTORS))
    )


def make_handler(monitor, poll_interval_s=0.5):
    """Create a ThreadingHTTPServer request handler bound to `monitor`."""

    class DiagHandler(BaseHTTPRequestHandler):
        def log_message(self, fmt, *args):  # noqa: A002 - quiet console output
            pass

        def handle(self):
            try:
                super().handle()
            except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError, OSError):
                pass

        def _send_bytes(self, code, content_type, body):
            self.send_response(code)
            self.send_header('Content-Type', content_type)
            self.send_header('Content-Length', str(len(body)))
            self.send_header('Cache-Control', 'no-cache')
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            path = self.path.split('?', 1)[0]
            if path in ('/', '/index.html'):
                monitor.poll()
                html = build_html(monitor.snapshot()).encode('utf-8')
                self._send_bytes(200, 'text/html; charset=utf-8', html)
                return
            if path == '/api/state':
                monitor.poll()
                body = json.dumps(monitor.snapshot()).encode('utf-8')
                self._send_bytes(200, 'application/json; charset=utf-8', body)
                return
            if path == '/events':
                self.send_response(200)
                self.send_header('Content-Type', 'text/event-stream; charset=utf-8')
                self.send_header('Cache-Control', 'no-cache')
                self.send_header('Connection', 'keep-alive')
                self.end_headers()
                try:
                    last_payload = None
                    last_keepalive = time.monotonic()
                    while True:
                        monitor.poll()
                        payload = json.dumps(monitor.snapshot(), separators=(',', ':'))
                        now = time.monotonic()
                        if payload != last_payload or (now - last_keepalive) >= 2.0:
                            frame = f'data: {payload}\n\n'.encode('utf-8')
                            self.wfile.write(frame)
                            self.wfile.flush()
                            last_payload = payload
                            last_keepalive = now
                        time.sleep(poll_interval_s)
                except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError, OSError):
                    self.close_connection = True
                    return
            self._send_bytes(404, 'text/plain; charset=utf-8', b'Not found\n')

    return DiagHandler


def parse_args(argv=None):
    parser = argparse.ArgumentParser(
        description='Split-Attention & Sector Sharding Diagnostic Map Server (demo + live/replay SSE).'
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--demo', action='store_true', help='Start in interactive Ring Highway simulation mode')
    mode.add_argument('--run', type=Path, help='Run directory to tail live or replay (e.g. .local/runs/<id>)')
    mode.add_argument('--latest', action='store_true', help='Auto-select newest run directory under .local/runs')
    parser.add_argument('--host', default='127.0.0.1', help='Bind host (default: 127.0.0.1)')
    parser.add_argument('--port', type=int, default=8765, help='Bind port (default: 8765)')
    parser.add_argument('--poll', type=float, default=0.5, help='Live tail / SSE poll interval seconds (default: 0.5)')
    parser.add_argument('--open', action='store_true', help='Open the diagnostic map in the default browser')
    parser.add_argument('--dump-json', action='store_true', help='Parse once, print JSON snapshot to stdout, and exit')
    return parser.parse_args(argv)


def main(argv=None):
    args = parse_args(argv)
    run_dir = None
    if args.run:
        run_dir = args.run
        if not run_dir.exists():
            print(f'error: run directory not found: {run_dir}', file=sys.stderr)
            return 2
    elif args.latest:
        run_dir = find_latest_run()
        if run_dir is None:
            print(f'error: no run directories found under {DEFAULT_RUNS_DIR}', file=sys.stderr)
            return 2

    monitor = RunMonitor(run_dir=run_dir)
    if run_dir is not None:
        monitor.poll()

    if args.dump_json:
        print(json.dumps(monitor.snapshot(), indent=2))
        return 0

    handler = make_handler(monitor, poll_interval_s=max(0.1, float(args.poll)))
    server = ThreadingHTTPServer((args.host, args.port), handler)
    url = f'http://{args.host}:{args.port}/'
    label = f'run={run_dir}' if run_dir else 'demo'
    print(f'X4 MP Diagnostic Map ({label}) listening on {url} (Ctrl+C to stop)', flush=True)
    if args.open:
        threading.Timer(0.25, lambda: webbrowser.open(url)).start()
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
