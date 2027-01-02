"""Streaming X4 save (.xml.gz) galaxy extractor and live telemetry sidecar merger.

Parses 40-65 MB gzipped X4 saves in ~1-2 seconds using chunked zlib decompression and
a single-pass compiled byte-regex scanner with bounded lookahead windows (zero DOM allocation).
"""
from __future__ import annotations

from collections import deque
import json
import math
import os
from pathlib import Path
import re
import threading
import time
import zlib

from .galaxy_data import (
    CLUSTER_COORDS,
    FACTIONS,
    PLAYER_SLOT_COLORS,
    cluster_display_name,
    faction_meta,
    player_slot_for_owner,
    prettify_macro,
    sector_display_name,
)

# High-speed byte regex matching ONLY relevant X4 save anchors (~20k hits in a 400 MB XML,
# skipping millions of ware/trade/turret/script/listener lines at C speed).
_ANCHOR_RE = re.compile(
    rb'<component\s+class="(cluster|sector|zone|gate|highwayentrygate|highwayexitgate|highway|station|ship_[a-z]+)"([^>]*)>'
    rb'|<connection\s+connection="entrypoint[^"]*"\s+id="([^"]+)">'
    rb'|buildmodule_([a-z0-9_]+)'
)

_ATTR_MACRO = re.compile(rb'\bmacro="([^"]+)"')
_ATTR_CODE = re.compile(rb'\bcode="([^"]+)"')
_ATTR_ID = re.compile(rb'\bid="([^"]+)"')
_ATTR_OWNER = re.compile(rb'\bowner="([^"]+)"')
_ATTR_NAME = re.compile(rb'\bname="([^"]+)"')
_ATTR_STATE = re.compile(rb'\bstate="([^"]+)"')
_ATTR_CONTESTED = re.compile(rb'\bcontested="([^"]+)"')
_ATTR_CONN = re.compile(rb'\bconnection="([^"]+)"')

_HEADER_SAVE = re.compile(rb'<save\b([^>]*)>')
_HEADER_GAME = re.compile(rb'<game\b([^>]*)>')
_HEADER_PLAYER = re.compile(rb'<player\b([^>]*)>')
_ATTR_DATE = re.compile(rb'\bdate="([^"]+)"')
_ATTR_TIME = re.compile(rb'\btime="([^"]+)"')
_ATTR_VERSION = re.compile(rb'\bversion="([^"]+)"')
_ATTR_START = re.compile(rb'\bstart="([^"]+)"')
_ATTR_MONEY = re.compile(rb'\bmoney="([^"]+)"')

_OFFSET_POS_RE = re.compile(
    rb'<offset>\s*<position\b([^/>]*)/?>',
    re.S,
)
_SOURCE_ENTRY_RE = re.compile(rb'<source\b[^>]*\bentry="([^"]+)"')
_CONN_PAIR_RE = re.compile(
    rb'<connection\s+connection="([^"]+)"\s+id="([^"]+)">\s*<connected\s+connection="([^"]+)"\s*/>',
    re.S,
)
_ATTR_X = re.compile(rb'\bx="([^"]+)"')
_ATTR_Y = re.compile(rb'\by="([^"]+)"')
_ATTR_Z = re.compile(rb'\bz="([^"]+)"')

_SHIP_CLASSES = {
    b'ship_xl': 'xl',
    b'ship_l': 'l',
    b'ship_m': 'm',
    b'ship_s': 's',
    b'ship_xs': 'xs',
}
_GATE_CLASSES = {b'gate', b'highwayentrygate', b'highwayexitgate'}

_HEX_DIRS = (
    (15.0, 8.66),
    (15.0, -8.66),
    (0.0, 17.32),
    (0.0, -17.32),
    (-15.0, 8.66),
    (-15.0, -8.66),
)


def _battr(pat: re.Pattern[bytes], attrs: bytes) -> str:
    m = pat.search(attrs)
    if not m:
        return ''
    return m.group(1).decode('utf-8', errors='replace')


def _fattr(pat: re.Pattern[bytes], attrs: bytes) -> float:
    m = pat.search(attrs)
    if not m:
        return 0.0
    try:
        return float(m.group(1))
    except ValueError:
        return 0.0


def _extract_own_offset(window: bytes, skip_resourceareas: bool = False) -> tuple[float, float, float] | None:
    """Find a component's own <offset><position .../> before its <connections> or child <component>."""
    end = len(window)
    for stop_tok in (b'<connections>', b'<component ', b'</component>'):
        idx = window.find(stop_tok)
        if 0 <= idx < end:
            end = idx
    sub = window[:end]
    if skip_resourceareas:
        ra_start = sub.find(b'<resourceareas>')
        if ra_start >= 0:
            ra_end = sub.find(b'</resourceareas>', ra_start)
            if ra_end >= 0:
                sub = sub[:ra_start] + sub[ra_end + 16 :]
            else:
                # Resource areas block spans beyond lookahead window
                sub = sub[:ra_start]
    # Also ignore <offset> inside <movement> if any
    mv_start = sub.find(b'<movement')
    if mv_start >= 0:
        mv_end = sub.find(b'</movement>', mv_start)
        if mv_end >= 0:
            sub = sub[:mv_start] + sub[mv_end + 11 :]
    if b'<offset default="1"' in sub:
        return None
    m = _OFFSET_POS_RE.search(sub)
    if not m:
        return None
    pos_attrs = m.group(1)
    return (_fattr(_ATTR_X, pos_attrs), _fattr(_ATTR_Y, pos_attrs), _fattr(_ATTR_Z, pos_attrs))


def _classify_station(macro: str, source: str, build_hints: set[str]) -> str:
    m = (macro or '').lower()
    s = (source or '').lower()
    if 'headquarters' in m or '_hq' in m or 'headquarters' in s or s.endswith('_hq'):
        return 'hq'
    if 'shipyard' in m or 'shipyard' in s or 'shipyard' in build_hints:
        return 'shipyard'
    if 'wharf' in m or 'wharf' in s or 'wharf' in build_hints:
        return 'wharf'
    if 'equipmentdock' in m or 'equipmentdock' in s or 'equipment' in s or 'equipmentdock' in build_hints:
        return 'equipmentdock'
    if 'tradestation' in m or 'trading' in m or 'tradestation' in s or 'tradingstation' in s:
        return 'tradingstation'
    if 'piratebase' in m or 'piratestation' in m or 'hidden_depot' in s or 'pirate' in m:
        return 'pirate'
    if 'defence' in m or 'defense' in m or 'weaponplatform' in m or 'turret' in m or 'defence' in s or 'defense' in s:
        return 'defense'
    return 'factory'


def _place_unknown_clusters(clusters: dict[str, dict], links: list[dict], sectors: dict[str, dict]) -> None:
    """Assign clean non-overlapping hex positions to any clusters without known coordinates."""
    occupied: set[tuple[int, int]] = set()
    for c in clusters.values():
        if c['gx'] is not None and c['gz'] is not None:
            occupied.add((round(c['gx']), round(c['gz'])))

    adj: dict[str, set[str]] = {cid: set() for cid in clusters}
    for lk in links:
        sa = sectors.get(lk['from_sector'])
        sb = sectors.get(lk['to_sector'])
        if sa and sb and sa['cluster_id'] != sb['cluster_id']:
            ca, cb = sa['cluster_id'], sb['cluster_id']
            if ca in adj and cb in adj:
                adj[ca].add(cb)
                adj[cb].add(ca)

    unplaced = [cid for cid, c in clusters.items() if c['gx'] is None or c['gz'] is None]
    if not unplaced:
        return

    if not occupied:
        first = clusters[unplaced.pop(0)]
        first['gx'], first['gz'] = 0.0, 0.0
        occupied.add((0, 0))

    q = deque(cid for cid, c in clusters.items() if c['gx'] is not None)
    unplaced_set = set(unplaced)
    while q and unplaced_set:
        cur_id = q.popleft()
        cur = clusters[cur_id]
        for nb_id in sorted(adj.get(cur_id, ())):
            if nb_id not in unplaced_set:
                continue
            placed = False
            for radius in range(1, 12):
                for dx, dz in _HEX_DIRS:
                    nx = round(cur['gx'] + dx * radius, 2)
                    nz = round(cur['gz'] + dz * radius, 2)
                    key = (round(nx), round(nz))
                    if key not in occupied:
                        clusters[nb_id]['gx'] = nx
                        clusters[nb_id]['gz'] = nz
                        occupied.add(key)
                        unplaced_set.discard(nb_id)
                        q.append(nb_id)
                        placed = True
                        break
                if placed:
                    break

    ring = 1
    while unplaced_set:
        for cid in sorted(list(unplaced_set)):
            placed = False
            while not placed:
                for dx, dz in _HEX_DIRS:
                    nx = round(dx * ring, 2)
                    nz = round(dz * ring, 2)
                    key = (round(nx), round(nz))
                    if key not in occupied:
                        clusters[cid]['gx'] = nx
                        clusters[cid]['gz'] = nz
                        occupied.add(key)
                        unplaced_set.discard(cid)
                        placed = True
                        break
                if not placed:
                    ring += 1


def _layout_sectors_in_clusters(clusters: dict[str, dict], sectors: dict[str, dict]) -> None:
    """Compute final galaxy-space (gx, gz) and hex scale for every sector."""
    by_cluster: dict[str, list[dict]] = {}
    for sec in sectors.values():
        by_cluster.setdefault(sec['cluster_id'], []).append(sec)

    for cid, sec_list in by_cluster.items():
        cl = clusters.get(cid)
        cgx = float(cl['gx']) if cl and cl['gx'] is not None else 0.0
        cgz = float(cl['gz']) if cl and cl['gz'] is not None else 0.0
        sec_list.sort(key=lambda s: s['macro'])

        if len(sec_list) == 1:
            s = sec_list[0]
            s['gx'] = round(cgx, 2)
            s['gz'] = round(cgz, 2)
            s['hex_scale'] = 1.0
            continue

        n = len(sec_list)
        sub_r = 3.8 if n <= 3 else 3.0
        has_distinct_offsets = len({(round(s['sx'] / 1000.0), round(s['sz'] / 1000.0)) for s in sec_list}) > 1
        if has_distinct_offsets:
            mean_x = sum(s['sx'] for s in sec_list) / n
            mean_z = sum(s['sz'] for s in sec_list) / n
            max_dist = max(math.hypot(s['sx'] - mean_x, s['sz'] - mean_z) for s in sec_list) or 1.0
            for s in sec_list:
                dx = (s['sx'] - mean_x) / max_dist * sub_r
                dz = (s['sz'] - mean_z) / max_dist * sub_r
                s['gx'] = round(cgx + dx, 2)
                s['gz'] = round(cgz + dz, 2)
                s['hex_scale'] = 0.56 if n <= 3 else 0.46
        else:
            for idx, s in enumerate(sec_list):
                angle = (2.0 * math.pi * idx / n) - math.pi / 6.0
                s['gx'] = round(cgx + math.cos(angle) * sub_r, 2)
                s['gz'] = round(cgz + math.sin(angle) * sub_r, 2)
                s['hex_scale'] = 0.56 if n <= 3 else 0.46


def _iter_xml_windows(path: Path, read_bytes: int = 1 << 20, lookahead_bytes: int = 32768):
    """Yield (buffer, process_limit) tuples where buffer[pos:pos+lookahead_bytes] is valid for all pos < process_limit."""
    with open(path, 'rb') as fh:
        head = fh.read(2)
        fh.seek(0)
        is_gzip = head == b'\x1f\x8b'
        buf = b''
        if is_gzip:
            decomp = zlib.decompressobj(16 + zlib.MAX_WBITS)
            while True:
                raw = fh.read(read_bytes)
                if not raw:
                    break
                buf += decomp.decompress(raw)
                if len(buf) > lookahead_bytes + 65536:
                    cut = buf.rfind(b'\n', 0, len(buf) - lookahead_bytes)
                    if cut > 0:
                        yield buf, cut + 1
                        buf = buf[cut + 1 :]
            buf += decomp.flush()
            if buf:
                yield buf, len(buf)
        else:
            while True:
                raw = fh.read(read_bytes)
                if not raw:
                    break
                buf += raw
                if len(buf) > lookahead_bytes + 65536:
                    cut = buf.rfind(b'\n', 0, len(buf) - lookahead_bytes)
                    if cut > 0:
                        yield buf, cut + 1
                        buf = buf[cut + 1 :]
            if buf:
                yield buf, len(buf)


def extract_save(path: Path | str, max_npc_ships: int = 8000, *, pilot_feed=None) -> dict:
    """Parse an X4 .xml.gz (or .xml) save into a compact JSON-serializable galaxy map payload."""
    t0 = time.perf_counter()
    save_path = Path(path)

    save_info: dict = {
        'file': save_path.name,
        'save_name': '',
        'date': 0,
        'game_version': '',
        'game_time': 0.0,
        'start': '',
        'player_name': '',
        'player_money': 0,
    }

    clusters: dict[str, dict] = {}
    sectors: dict[str, dict] = {}
    gates: list[dict] = []
    stations: list[dict] = []
    player_ships: list[dict] = []
    npc_ships: list[dict] = []
    npc_ship_counts: dict[str, int] = {}

    # Gate/highway link tables
    gate_conns: dict[str, dict] = {}
    raw_gate_edges: list[tuple[str, str]] = []
    superhighways: list[dict[str, str]] = []

    cur_cluster_id: str | None = None
    cur_sector_id: str | None = None
    cur_zone_pos: tuple[float, float, float] = (0.0, 0.0, 0.0)
    cur_station: dict | None = None
    parsed_header = False

    for buf, limit in _iter_xml_windows(save_path):
        if not parsed_header:
            parsed_header = True
            hdr = buf[: min(len(buf), 8192)]
            ms = _HEADER_SAVE.search(hdr)
            if ms:
                save_info['save_name'] = _battr(_ATTR_NAME, ms.group(1))
                dt = _battr(_ATTR_DATE, ms.group(1))
                if dt.isdigit():
                    save_info['date'] = int(dt)
            mg = _HEADER_GAME.search(hdr)
            if mg:
                save_info['game_version'] = _battr(_ATTR_VERSION, mg.group(1))
                save_info['game_time'] = round(_fattr(_ATTR_TIME, mg.group(1)), 1)
                save_info['start'] = _battr(_ATTR_START, mg.group(1))
            mp = _HEADER_PLAYER.search(hdr)
            if mp:
                save_info['player_name'] = _battr(_ATTR_NAME, mp.group(1))
                mon = _battr(_ATTR_MONEY, mp.group(1))
                if mon.isdigit():
                    save_info['player_money'] = int(mon)

        for m in _ANCHOR_RE.finditer(buf, 0, limit):
            cls = m.group(1)
            if cls is None:
                ep_id = m.group(3)
                if ep_id is not None:
                    # Zone superhighway entrypoint connection -> maps connection id to cur_sector_id
                    if cur_sector_id:
                        cid = ep_id.decode('utf-8', errors='replace')
                        gate_conns[cid] = {
                            'sector_id': cur_sector_id,
                            'gate': None,
                            'kind': 'superhighway_exit',
                        }
                    continue
                bm = m.group(4)
                if bm is not None and cur_station is not None:
                    bms = bm.decode('ascii', errors='ignore').lower()
                    if 'xl' in bms or 'ships_l' in bms or '_l_' in bms:
                        cur_station['_build_hints'].add('shipyard')
                    elif 'ships_m' in bms or 'ships_s' in bms or '_m_' in bms or '_s_' in bms:
                        cur_station['_build_hints'].add('wharf')
                    elif 'equip' in bms:
                        cur_station['_build_hints'].add('equipmentdock')
                continue

            attrs = m.group(2)
            end_pos = m.end()

            if cls == b'cluster':
                cur_station = None
                cur_sector_id = None
                cur_zone_pos = (0.0, 0.0, 0.0)
                cid = _battr(_ATTR_ID, attrs)
                macro = _battr(_ATTR_MACRO, attrs).lower()
                code = _battr(_ATTR_CODE, attrs)
                known = CLUSTER_COORDS.get(macro)
                gx = known[0] if known else None
                gz = known[1] if known else None
                pos = _extract_own_offset(buf[end_pos : end_pos + 1024])
                if pos is not None and (pos[0] != 0.0 or pos[2] != 0.0):
                    gx = round(pos[0] / 1_000_000.0, 2)
                    gz = round(pos[2] / 1_000_000.0, 2)
                ref = {
                    'id': cid or macro,
                    'macro': macro,
                    'code': code,
                    'name': cluster_display_name(macro, code),
                    'gx': gx,
                    'gz': gz,
                }
                clusters[ref['id']] = ref
                cur_cluster_id = ref['id']

            elif cls == b'sector':
                cur_station = None
                cur_zone_pos = (0.0, 0.0, 0.0)
                cid = _battr(_ATTR_ID, attrs)
                macro = _battr(_ATTR_MACRO, attrs).lower()
                code = _battr(_ATTR_CODE, attrs)
                owner = (_battr(_ATTR_OWNER, attrs) or 'ownerless').lower()
                contested = _battr(_ATTR_CONTESTED, attrs) == '1'
                pos = _extract_own_offset(buf[end_pos : end_pos + 24000], skip_resourceareas=True)
                ref = {
                    'id': cid or macro,
                    'macro': macro,
                    'code': code,
                    'name': sector_display_name(macro, code),
                    'owner': owner,
                    'contested': contested,
                    'cluster_id': cur_cluster_id or '',
                    'sx': pos[0] if pos else 0.0,
                    'sz': pos[2] if pos else 0.0,
                    'gx': 0.0,
                    'gz': 0.0,
                    'hex_scale': 1.0,
                    'station_count': 0,
                    'ship_count': 0,
                }
                sectors[ref['id']] = ref
                cur_sector_id = ref['id']

            elif cls == b'zone':
                cur_station = None
                pos = _extract_own_offset(buf[end_pos : end_pos + 1024])
                cur_zone_pos = pos if pos else (0.0, 0.0, 0.0)

            elif cls in _GATE_CLASSES and cur_sector_id:
                cur_station = None
                cid = _battr(_ATTR_ID, attrs)
                macro = _battr(_ATTR_MACRO, attrs).lower()
                code = _battr(_ATTR_CODE, attrs)
                if cls == b'gate':
                    gkind = 'accelerator' if 'accelerator' in macro else 'gate'
                elif cls == b'highwayentrygate':
                    gkind = 'superhighway_entry'
                else:
                    gkind = 'superhighway_exit'
                win = buf[end_pos : end_pos + 1536]
                pos = _extract_own_offset(win)
                gx = cur_zone_pos[0] + (pos[0] if pos else 0.0)
                gz = cur_zone_pos[2] + (pos[2] if pos else 0.0)
                ref = {
                    'id': cid or code,
                    'class': cls.decode('ascii'),
                    'kind': gkind,
                    'macro': macro,
                    'code': code,
                    'sector_id': cur_sector_id,
                    'x': round(gx),
                    'z': round(gz),
                    'to_sector': '',
                }
                gates.append(ref)
                # Extract gate's <connection ... id="..."><connected connection="..."/> before </component>
                c_end = win.find(b'</component>')
                c_win = win[:c_end] if c_end >= 0 else win
                for cm in _CONN_PAIR_RE.finditer(c_win):
                    gcid = cm.group(2).decode('utf-8', errors='replace')
                    target = cm.group(3).decode('utf-8', errors='replace')
                    gate_conns[gcid] = {'sector_id': cur_sector_id, 'gate': ref, 'kind': gkind}
                    raw_gate_edges.append((gcid, target))

            elif cls == b'highway':
                cur_station = None
                macro = _battr(_ATTR_MACRO, attrs).lower()
                if 'superhighway' in macro or _battr(_ATTR_CONN, attrs) == 'cluster':
                    win = buf[end_pos : end_pos + 2048]
                    c_end = win.find(b'</component>')
                    c_win = win[:c_end] if c_end >= 0 else win
                    hw: dict[str, str] = {}
                    for cm in _CONN_PAIR_RE.finditer(c_win):
                        cname = cm.group(1).decode('utf-8', errors='replace')
                        target = cm.group(3).decode('utf-8', errors='replace')
                        if cname in ('entrygate', 'exitpoint'):
                            hw[cname] = target
                    if 'entrygate' in hw and 'exitpoint' in hw:
                        superhighways.append(hw)

            elif cls == b'station' and cur_sector_id:
                if _battr(_ATTR_STATE, attrs) == 'wreck':
                    cur_station = None
                    continue
                cid = _battr(_ATTR_ID, attrs)
                macro = _battr(_ATTR_MACRO, attrs).lower()
                code = _battr(_ATTR_CODE, attrs)
                owner = (_battr(_ATTR_OWNER, attrs) or 'ownerless').lower()
                name = _battr(_ATTR_NAME, attrs)
                win = buf[end_pos : end_pos + 4096]
                pos = _extract_own_offset(win)
                sx = cur_zone_pos[0] + (pos[0] if pos else 0.0)
                sz = cur_zone_pos[2] + (pos[2] if pos else 0.0)
                sm = _SOURCE_ENTRY_RE.search(win[:2048])
                src_entry = sm.group(1).decode('utf-8', errors='replace') if sm else ''
                ref = {
                    'id': cid or code,
                    'code': code,
                    'macro': macro,
                    'name': name,
                    'owner': owner,
                    'sector_id': cur_sector_id,
                    'x': round(sx),
                    'z': round(sz),
                    'kind': 'factory',
                    '_source': src_entry,
                    '_build_hints': set(),
                }
                stations.append(ref)
                cur_station = ref
                sectors[cur_sector_id]['station_count'] += 1

            elif cls in _SHIP_CLASSES and cur_sector_id:
                if _battr(_ATTR_STATE, attrs) == 'wreck':
                    continue
                owner = (_battr(_ATTR_OWNER, attrs) or 'ownerless').lower()
                slot = player_slot_for_owner(owner)
                cid = _battr(_ATTR_ID, attrs)
                if pilot_feed is not None:
                    slot = pilot_feed.saved_ship(owner, slot, cid)
                    if slot == 0:
                        continue
                scls = _SHIP_CLASSES[cls]
                sectors[cur_sector_id]['ship_count'] += 1
                if slot is None:
                    npc_ship_counts[cur_sector_id] = npc_ship_counts.get(cur_sector_id, 0) + 1
                    if len(npc_ships) >= max_npc_ships and scls not in ('xl', 'l'):
                        continue
                conn_attr = _battr(_ATTR_CONN, attrs)
                docked = bool(conn_attr and conn_attr != 'space')
                macro = _battr(_ATTR_MACRO, attrs).lower()
                code = _battr(_ATTR_CODE, attrs)
                name = _battr(_ATTR_NAME, attrs)

                if docked and cur_station is not None:
                    bx, bz = cur_station['x'], cur_station['z']
                else:
                    win_size = 12288 if slot is not None else 4096
                    pos = _extract_own_offset(buf[end_pos : end_pos + win_size])
                    bx = round(cur_zone_pos[0] + (pos[0] if pos else 0.0))
                    bz = round(cur_zone_pos[2] + (pos[2] if pos else 0.0))

                if slot is not None:
                    player_ships.append({
                        'id': cid or code,
                        'code': code,
                        'macro': macro,
                        'name': name or prettify_macro(macro),
                        'ship_class': scls,
                        'owner': owner,
                        'slot': slot,
                        'is_player': True,
                        'sector_id': cur_sector_id,
                        'x': bx,
                        'z': bz,
                        'docked': docked,
                        'docked_station': cur_station['code'] if (docked and cur_station) else '',
                    })
                else:
                    npc_ships.append([cur_sector_id, bx, bz, owner, scls, code, name])

    # Finalize station classifications and drop internal scratch keys
    for st in stations:
        src_entry = st.pop('_source', '')
        hints = st.pop('_build_hints', set())
        st['kind'] = _classify_station(st['macro'], src_entry, hints)
        if not st['name']:
            st['name'] = prettify_macro(st['macro'])

    # Resolve inter-sector links (gates, accelerators, superhighways)
    links: list[dict] = []
    seen_links: set[tuple[str, str, str]] = set()

    for src_cid, dst_cid in raw_gate_edges:
        src = gate_conns.get(src_cid)
        dst = gate_conns.get(dst_cid)
        if not src or not dst:
            continue
        sa, sb = src['sector_id'], dst['sector_id']
        if sa == sb:
            continue
        if src.get('gate'):
            src['gate']['to_sector'] = sb
        if dst.get('gate'):
            dst['gate']['to_sector'] = sa
        kind = 'accelerator' if (src['kind'] == 'accelerator' or dst['kind'] == 'accelerator') else 'gate'
        pair = (sa, sb, kind) if sa < sb else (sb, sa, kind)
        if pair not in seen_links:
            seen_links.add(pair)
            links.append({'from_sector': sa, 'to_sector': sb, 'kind': kind})

    for hw in superhighways:
        src = gate_conns.get(hw.get('entrygate', ''))
        dst = gate_conns.get(hw.get('exitpoint', ''))
        if not src or not dst:
            continue
        sa, sb = src['sector_id'], dst['sector_id']
        if sa == sb:
            continue
        if src.get('gate'):
            src['gate']['to_sector'] = sb
        if dst.get('gate'):
            dst['gate']['to_sector'] = sa
        pair = (sa, sb, 'superhighway') if sa < sb else (sb, sa, 'superhighway')
        if pair not in seen_links:
            seen_links.add(pair)
            links.append({'from_sector': sa, 'to_sector': sb, 'kind': 'superhighway'})

    _place_unknown_clusters(clusters, links, sectors)
    _layout_sectors_in_clusters(clusters, sectors)

    active_factions: dict[str, dict] = {}
    for fid in (
        {s['owner'] for s in sectors.values()}
        | {st['owner'] for st in stations}
        | {sh['owner'] for sh in player_ships}
    ):
        meta = dict(faction_meta(fid))
        meta['id'] = fid
        meta['sectors'] = 0
        meta['stations'] = 0
        active_factions[fid] = meta
    for s in sectors.values():
        active_factions[s['owner']]['sectors'] += 1
    for st in stations:
        active_factions[st['owner']]['stations'] += 1

    sector_list = [
        {
            'id': s['id'],
            'macro': s['macro'],
            'code': s['code'],
            'name': s['name'],
            'owner': s['owner'],
            'contested': s['contested'],
            'cluster_id': s['cluster_id'],
            'gx': s['gx'],
            'gz': s['gz'],
            'hex_scale': s['hex_scale'],
            'station_count': s['station_count'],
            'ship_count': s['ship_count'],
        }
        for s in sectors.values()
    ]

    parse_s = round(time.perf_counter() - t0, 3)
    return {
        'schema': 'x4mp-webmap-v1',
        'generated_at': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
        'parse_seconds': parse_s,
        'save_info': save_info,
        'stats': {
            'clusters': len(clusters),
            'sectors': len(sector_list),
            'links': len(links),
            'gates': len(gates),
            'stations': len(stations),
            'player_ships': len(player_ships),
            'npc_ships': sum(npc_ship_counts.values()),
            'npc_ships_rendered': len(npc_ships),
        },
        'factions': active_factions,
        'faction_palette': FACTIONS,
        'clusters': list(clusters.values()),
        'sectors': sector_list,
        'links': links,
        'gates': gates,
        'stations': stations,
        'player_ships': player_ships,
        'npc_ships': npc_ships,
    }


# ---------------------------------------------------------------------------
# Sidecar parsers: chat.log, desync-status.json, summary.json, session.json
# ---------------------------------------------------------------------------

_CHAT_LINE_RE = re.compile(
    r'^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})\s+(?:tick\s+(\d+)\s+)?(.*)$'
)
_CHAT_SAY_RE = re.compile(r'^(.+?)\s+\(player\s+(\d+)\):\s*(.*)$')
_CHAT_JOIN_RE = re.compile(r'^(.+?)\s+\(player\s+(\d+)\)\s+(joined the game\.|respawned\.|is now called .+)$')
_CHAT_ME_RE = re.compile(r'^\*\s+(.+?)\s+\(player\s+(\d+)\)\s+(.*)$')


def parse_chat_log(path: Path | str, limit: int = 50) -> list[dict]:
    """Read and parse the last `limit` multiplayer chat rows from a chat.log file."""
    p = Path(path)
    if not p.is_file():
        return []
    try:
        raw_lines = p.read_text(encoding='utf-8', errors='replace').splitlines()
    except OSError:
        return []
    out: list[dict] = []
    for ln in raw_lines[-limit:]:
        ln = ln.strip()
        if not ln:
            continue
        ts, tick, body = '', None, ln
        m = _CHAT_LINE_RE.match(ln)
        if m:
            ts = m.group(1)
            tick = int(m.group(2)) if m.group(2) else None
            body = m.group(3).strip()
        row = {'timestamp': ts, 'tick': tick, 'slot': None, 'name': '', 'text': body, 'kind': 'system'}
        ms = _CHAT_SAY_RE.match(body)
        if ms:
            row.update({'name': ms.group(1), 'slot': int(ms.group(2)), 'text': ms.group(3), 'kind': 'say'})
        else:
            mm = _CHAT_ME_RE.match(body)
            if mm:
                row.update({'name': mm.group(1), 'slot': int(mm.group(2)), 'text': mm.group(3), 'kind': 'me'})
            else:
                mj = _CHAT_JOIN_RE.match(body)
                if mj:
                    row.update({'name': mj.group(1), 'slot': int(mj.group(2)), 'text': mj.group(3), 'kind': 'event'})
        out.append(row)
    return out


def _read_json_safe(path: Path | None) -> dict | None:
    if not path or not path.is_file():
        return None
    try:
        data = json.loads(path.read_text(encoding='utf-8', errors='replace'))
        return data if isinstance(data, dict) else None
    except (OSError, ValueError, RecursionError):
        return None


def _colour(value) -> str | None:
    return value if isinstance(value, str) and re.fullmatch(r'#[0-9a-f]{6}', value) else None


def _finite_number(value) -> float | None:
    if isinstance(value, bool):
        return None
    try:
        number = float(value)
    except (TypeError, ValueError, OverflowError):
        return None
    return number if math.isfinite(number) else None


def _fresh_report(path: Path) -> dict | None:
    """Read the contents and age from the same file, even across a Lua rename."""
    try:
        with path.open('rb') as stream:
            age = time.time() - os.fstat(stream.fileno()).st_mtime
            if 0 <= age <= 15:
                data = json.load(stream)
                if isinstance(data, dict):
                    return data
    except (OSError, ValueError):
        pass
    return None


def _pilot_report(report: dict) -> dict | None:
    slot = report.get('source_slot')
    tick = report.get('tick')
    rows = report.get('players')
    if (type(slot) is not int or slot < 1 or type(tick) is not int or tick < 1
            or not isinstance(rows, list)):
        return None
    matches = [r for r in rows if isinstance(r, dict) and type(r.get('slot')) is int and r['slot'] == slot]
    if len(matches) != 1 or not matches[0].get('online', True):
        return None
    return matches[0]


_FOOT_LOCATIONS = ('ship_interior', 'station', 'on_foot')


def _pilot_location(row: dict) -> str | None:
    """Old reports have just the walking flag, or no pilot observation at all."""
    location = row.get('pilot_location')
    if location in _FOOT_LOCATIONS:
        return location
    if row.get('on_foot') is True:
        return 'on_foot'
    if location in ('occupied', 'unseated', 'unknown'):
        return location
    return None


def _keep_local_observation(report: dict, *, allow_legacy: bool = False) -> dict | None:
    """Keep foreign ship markers but discard observations only the pilot's client can provide."""
    own = _pilot_report(report)
    rows = report.get('players')
    if not isinstance(rows, list):
        return None
    for row in rows:
        if not isinstance(row, dict) or row is own:
            continue
        if allow_legacy and 'source_slot' not in report and 'pilot_location' not in row:
            continue
        row['speed'] = None
        row.pop('pilot_location', None)
        row.pop('on_foot', None)
    return own


def _merge_pilot_reports(primary: dict, peer: dict, *, prepared=False) -> bool:
    """Match pilot reports, keeping ship coordinates in the primary world's sector frame."""
    own = _pilot_report(primary) if prepared else _keep_local_observation(primary)
    other = _pilot_report(peer)
    # The probe publishes every 60 simulation ticks. Discard older samples and ambiguous identities.
    if (not own or not other or own['slot'] == other['slot']
            or primary.get('sync_state') != 'in_sync' or peer.get('sync_state') != 'in_sync'
            or primary.get('mode') != peer.get('mode') or abs(primary['tick'] - peer['tick']) > 60):
        return False
    code = other.get('ship_code')
    if not isinstance(code, str) or not code.strip() or code == own.get('ship_code'):
        return False
    rows = primary['players']
    targets = [r for r in rows if isinstance(r, dict) and r.get('slot') == other['slot']]
    if not targets:
        # A co-op plan may only list the locally occupied ship.
        if all(_finite_number(other.get(k, 0)) is not None for k in ('x', 'z', 'yaw')):
            rows.append(dict(other))
            return True
    elif (len(targets) == 1 and type(targets[0]['slot']) is int and targets[0].get('ship_code') == code
          and targets[0].get('online', True)):
        targets[0].update(speed=other.get('speed'), pilot_location=_pilot_location(other))
        return True
    return False


def _find_newest_file(roots: list[Path], predicate, max_depth: int = 5) -> Path | None:
    best: tuple[int, Path] | None = None
    for root in roots:
        if not root or not root.exists():
            continue
        if root.is_file():
            if predicate(root):
                try:
                    mt = root.stat().st_mtime_ns
                    if best is None or mt > best[0]:
                        best = (mt, root)
                except OSError:
                    pass
            continue
        root_depth = len(root.parts)
        for dirpath, dirnames, filenames in os.walk(root):
            cur_depth = len(Path(dirpath).parts) - root_depth
            if cur_depth >= max_depth:
                dirnames[:] = []
            dirnames[:] = [d for d in dirnames if d not in ('.git', '__pycache__', 'gamedata', 'steam-menu')]
            for fn in filenames:
                fp = Path(dirpath) / fn
                if predicate(fp):
                    try:
                        mt = fp.stat().st_mtime_ns
                        if best is None or mt > best[0]:
                            best = (mt, fp)
                    except OSError:
                        pass
    return best[1] if best else None


class MapStore:
    """Thread-safe background watcher combining extracted X4 save map + live sidecars."""

    def __init__(
        self,
        lanes_dir: Path | str | None = None,
        runs_dir: Path | str | None = None,
        save_path: Path | str | None = None,
        live_file: Path | str | None = None,
        title: str = "Silver's Multiplayer Mod: live map",
        poll_seconds: float = 2.0,
        peer_live_file: Path | str | None = None,
    ) -> None:
        self.lanes_dir = Path(lanes_dir) if lanes_dir else None
        self.runs_dir = Path(runs_dir) if runs_dir else None
        self.explicit_save = Path(save_path) if save_path else None
        self.explicit_live = Path(live_file) if live_file else None
        self.peer_live = Path(peer_live_file) if peer_live_file else None
        if self.peer_live and not self.explicit_live:
            raise ValueError('peer_live_file requires an explicit live_file')
        if self.peer_live and self.explicit_live:
            a, b = self.explicit_live.resolve(), self.peer_live.resolve()
            if a == b or (a.parent != b.parent and
                          (a.parent.parent != b.parent.parent or
                           not all(re.fullmatch(r'client\d+', p.parent.name) for p in (a, b)))):
                raise ValueError('use separate live files in one run directory or its clientN subdirectories')
        self.title = title
        self.poll_seconds = max(0.5, float(poll_seconds))

        self._lock = threading.RLock()
        self._stop = threading.Event()
        self.pilot_feed = None
        self._thread: threading.Thread | None = None

        self._save_sig: tuple[str, int, int] | None = None
        self._map_data: dict | None = None
        self._map_json_bytes: bytes = b''
        self._map_etag: str = '"empty"'
        self._save_error: str = ''
        self._save_file: str = ''
        self._save_mtime: float = 0.0
        self._started_at: float = time.time()

        self._live_data: dict = {
            'timestamp': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
            'server': {'name': title, 'mode': None, 'mode_label': 'Loading', 'tick': None, 'hz': None, 'sync_state': 'waiting'},
            'players': [],
            'player_ships': [],
            'chat': [],
            'save_status': {'loaded': False, 'file': '', 'age_s': None, 'error': ''},
        }

    def _search_roots(self) -> list[Path]:
        roots = []
        if self.lanes_dir:
            roots.append(self.lanes_dir)
        if self.runs_dir:
            roots.append(self.runs_dir)
        return roots

    def _find_save(self) -> Path | None:
        if self.explicit_save:
            return self.explicit_save if self.explicit_save.is_file() else None
        return _find_newest_file(
            self._search_roots(),
            lambda p: p.name.lower().endswith('.xml.gz') and not p.name.lower().endswith('.tmp'),
        )

    def _find_live_file(self) -> Path | None:
        if self.explicit_live:
            return self.explicit_live if self.explicit_live.is_file() else None
        for root in self._search_roots():
            direct = root / 'live-map.json'
            if direct.is_file():
                return direct
        return _find_newest_file(self._search_roots(), lambda p: p.name == 'live-map.json', max_depth=3)

    def refresh_once(self) -> None:
        """Scan for updated save + live telemetry files once (safe to call from tests or daemon)."""
        save_p = self._find_save()
        if save_p is not None:
            try:
                st = save_p.stat()
                sig = (str(save_p.resolve()), st.st_mtime_ns, st.st_size)
                if sig != self._save_sig:
                    parsed = extract_save(save_p, pilot_feed=self.pilot_feed)
                    encoded = json.dumps(parsed, separators=(',', ':'), ensure_ascii=False).encode('utf-8')
                    etag = f'"{st.st_mtime_ns:x}-{st.st_size:x}"'
                    with self._lock:
                        self._save_sig = sig
                        self._map_data = parsed
                        self._map_json_bytes = encoded
                        self._map_etag = etag
                        self._save_file = save_p.name
                        self._save_mtime = st.st_mtime
                        self._save_error = ''
            except Exception as err:
                with self._lock:
                    self._save_error = str(err)

        roots = self._search_roots()
        dual_state = None
        if self.pilot_feed is not None:
            live_p = None
            live_raw = self.pilot_feed.read()
        elif self.peer_live and self.explicit_live:
            live_p = self.explicit_live
            live_raw = _fresh_report(live_p)
            peer = _fresh_report(self.peer_live) or {}
            paired = _merge_pilot_reports(live_raw or {}, peer)
            dual_state = 'pilot_reports' if paired else 'unpaired'
            if any(row.get('sync_state') == 'out_of_sync' for row in (live_raw or {}, peer)):
                dual_state = 'out_of_sync'
        else:
            live_p = self._find_live_file()
            live_raw = _fresh_report(live_p) if live_p else None
            if live_raw:
                _keep_local_observation(live_raw, allow_legacy=True)
        chat_p = _find_newest_file(roots, lambda p: p.name == 'chat.log', max_depth=4)
        desync_p = _find_newest_file(roots, lambda p: p.name == 'desync-status.json', max_depth=4)
        summary_p = _find_newest_file(roots, lambda p: p.name == 'summary.json', max_depth=4)
        session_p = _find_newest_file(roots, lambda p: p.name == 'session.json', max_depth=4)

        chat_rows = parse_chat_log(chat_p, limit=50) if chat_p else []
        desync_info = _read_json_safe(desync_p) or {}
        summary_info = _read_json_safe(summary_p) or {}
        session_info = _read_json_safe(session_p) or {}

        with self._lock:
            map_data = self._map_data
            save_file = self._save_file
            save_mtime = self._save_mtime
            save_err = self._save_error

        sector_by_id: dict[str, dict] = {}
        sector_by_macro: dict[str, dict] = {}
        sector_by_name: dict[str, dict] = {}
        if map_data:
            for s in map_data.get('sectors', ()):
                sector_by_id[s['id']] = s
                sector_by_macro[s['macro'].lower()] = s
                sector_by_name[s['name'].lower()] = s

        def _resolve_sector_id(entry: dict) -> str:
            sid = str(entry.get('sector_id') or '')
            if sid and sid in sector_by_id:
                return sid
            smac = str(entry.get('sector_macro') or '').lower()
            if smac and smac in sector_by_macro:
                return sector_by_macro[smac]['id']
            sname = str(entry.get('sector') or entry.get('sector_name') or '').lower()
            if sname and sname in sector_by_name:
                return sector_by_name[sname]['id']
            return sid

        mode = (
            (live_raw or {}).get('mode')
            or (self.pilot_feed and self.pilot_feed.mode)
            or session_info.get('mode')
            or summary_info.get('mode')
            or ('factions' if map_data and any(s.get('slot', 1) > 1 for s in map_data.get('player_ships', ())) else 'coop')
        )
        server_name = (
            (live_raw or {}).get('server_name')
            or session_info.get('name')
            or summary_info.get('name')
            or self.title
        )
        tick = (
            (live_raw or {}).get('tick')
            if (live_raw and live_raw.get('tick') is not None)
            else desync_info.get('tick', desync_info.get('step', summary_info.get('ticks')))
        )
        hz = (live_raw or {}).get('hz') or summary_info.get('tick_hz')
        sync_state = dual_state or (live_raw or {}).get('sync_state')
        if not sync_state:
            if desync_info:
                # The relay publishes a status with tick -1 while X4 is still loading.
                # A session summary or a map timestamp cannot stand in for its first pair.
                released = desync_info.get('tick', desync_info.get('step'))
                if any(desync_info.get(field) for field in
                       ('diverged', 'diverged_now', 'desync', 'mismatches', 'clock_splits')):
                    sync_state = 'out_of_sync'
                elif (type(released) is int and released >= 0 and desync_info.get('mismatches') == 0
                      and not any(desync_info.get(field) for field in ('stand_in', 'dropped', 'failure'))):
                    sync_state = 'in_sync'
                else:
                    sync_state = 'unconfirmed'
            elif map_data:
                # A local save contains no comparison with the other players' worlds.
                sync_state = 'save_only'
            else:
                sync_state = 'waiting'

        save_ships = list((map_data or {}).get('player_ships', ()))
        players_by_slot: dict[int, dict] = {}

        for idx, slot_row in enumerate(session_info.get('slots') or (), 1):
            if isinstance(slot_row, dict):
                sl = int(slot_row.get('slot') or idx)
                players_by_slot[sl] = {
                    'slot': sl,
                    'name': slot_row.get('name') or f'Player {sl}',
                    'faction': slot_row.get('faction') or ('player' if sl == 1 else f'x4lan_player{sl}'),
                    'color': PLAYER_SLOT_COLORS[(sl - 1) % len(PLAYER_SLOT_COLORS)],
                    'online': False,
                    'sector_id': '',
                    'sector_name': '',
                    'ship_name': '',
                    'ship_code': '',
                    'ship_macro': '',
                    'x': 0,
                    'z': 0,
                    'speed': None,
                    'docked': False,
                    'on_foot': False,
                    'ship_count': 0,
                    'source': 'session',
                }

        ships_per_slot: dict[int, list[dict]] = {}
        for sh in save_ships:
            sl = int(sh.get('slot') or 1)
            ships_per_slot.setdefault(sl, []).append(sh)

        for sl, sl_ships in ships_per_slot.items():
            primary = sl_ships[0]
            sec = sector_by_id.get(primary.get('sector_id', ''))
            p = players_by_slot.get(sl) or {
                'slot': sl,
                'name': (map_data['save_info'].get('player_name') if (sl == 1 and map_data) else '') or f'Company {sl}',
                'faction': primary['owner'],
                'color': PLAYER_SLOT_COLORS[(sl - 1) % len(PLAYER_SLOT_COLORS)],
                'online': False,
                'speed': None,
                'on_foot': False,
            }
            p.update({
                'sector_id': primary['sector_id'],
                'sector_name': sec['name'] if sec else primary['sector_id'],
                'ship_name': primary.get('name') or prettify_macro(primary.get('macro', '')),
                'ship_code': primary.get('code', ''),
                'ship_macro': primary.get('macro', ''),
                'x': primary.get('x', 0),
                'z': primary.get('z', 0),
                'docked': bool(primary.get('docked', False)),
                'ship_count': len(sl_ships),
                'source': 'save',
            })
            players_by_slot[sl] = p

        live_age_s = (live_raw or {}).get('live_age_s') if self.pilot_feed else None
        merged_player_ships = list(save_ships)
        if live_raw:
            try:
                if live_p:
                    live_age_s = round(max(0.0, time.time() - live_p.stat().st_mtime), 1)
            except OSError:
                pass
            for lp in live_raw.get('players') or ():
                if not isinstance(lp, dict):
                    continue
                sl = int(lp.get('slot') or 1)
                location = _pilot_location(lp)
                speed = _finite_number(lp.get('speed')) if location in (None, 'occupied') else None
                sid = _resolve_sector_id(lp)
                sec = sector_by_id.get(sid)
                faction = lp.get('faction') or ('player' if sl == 1 else f'x4lan_player{sl}')
                base = players_by_slot.get(sl) or {
                    'slot': sl,
                    'faction': faction,
                    'color': PLAYER_SLOT_COLORS[(sl - 1) % len(PLAYER_SLOT_COLORS)],
                    'ship_count': len(ships_per_slot.get(sl, ())),
                }
                base.update({
                    'name': lp.get('name') or base.get('name') or f'Player {sl}',
                    'faction': faction,
                    'color': _colour(lp.get('color')) or PLAYER_SLOT_COLORS[(sl - 1) % len(PLAYER_SLOT_COLORS)],
                    'online': bool(lp.get('online', True)),
                    'sector_id': sid or base.get('sector_id', ''),
                    'sector_name': lp.get('sector') or (sec['name'] if sec else base.get('sector_name', '')),
                    'ship_name': lp.get('ship_name') or base.get('ship_name', ''),
                    'ship_code': lp.get('ship_code') or base.get('ship_code', ''),
                    'ship_macro': lp.get('ship_macro') or base.get('ship_macro', ''),
                    'x': round(float(lp.get('x', base.get('x', 0)))),
                    'z': round(float(lp.get('z', base.get('z', 0)))),
                    'yaw': round(float(lp.get('yaw', 0.0)), 1),
                    'speed': round(speed, 1) if speed is not None else None,
                    'docked': bool(lp.get('docked', False)),
                    'on_foot': location in _FOOT_LOCATIONS,
                    'pilot_location': location,
                    'ping_ms': lp.get('ping_ms'),
                    'source': 'live',
                })
                players_by_slot[sl] = base

            # A pilot's own ship also has a saved fleet marker. Move that marker with the
            # pilot so a sector change does not leave a second copy at the old location.
            by_pilot = {p['ship_code']: p for p in players_by_slot.values()
                        if p.get('source') == 'live' and isinstance(p.get('ship_code'), str) and p['ship_code']}
            for i, ship in enumerate(merged_player_ships):
                pilot = by_pilot.get(ship.get('code'))
                if pilot and pilot.get('sector_id') and pilot['slot'] == ship.get('slot'):
                    merged_player_ships[i] = dict(ship, x=pilot['x'], z=pilot['z'],
                                                  sector_id=pilot['sector_id'], docked=pilot['docked'])

            live_fleet = live_raw.get('fleet') or live_raw.get('player_ships')
            if isinstance(live_fleet, list) and live_fleet:
                by_code = {sh.get('code'): dict(sh) for sh in merged_player_ships if sh.get('code')}
                extras = []
                for lf in live_fleet:
                    if not isinstance(lf, dict):
                        continue
                    code = str(lf.get('code') or '')
                    sid = _resolve_sector_id(lf)
                    slot = int(lf.get('slot') or player_slot_for_owner(str(lf.get('owner') or '')) or 1)
                    entry = by_code.get(code) if code else None
                    if entry:
                        if sid:
                            entry['sector_id'] = sid
                        if 'x' in lf:
                            entry['x'] = round(float(lf['x']))
                        if 'z' in lf:
                            entry['z'] = round(float(lf['z']))
                        if 'docked' in lf:
                            entry['docked'] = bool(lf['docked'])
                        by_code[code] = entry
                    else:
                        extras.append({
                            'id': str(lf.get('id') or code),
                            'code': code,
                            'macro': str(lf.get('macro') or ''),
                            'name': str(lf.get('name') or prettify_macro(str(lf.get('macro') or ''))),
                            'ship_class': str(lf.get('ship_class') or 's'),
                            'owner': str(lf.get('owner') or ('player' if slot == 1 else f'x4lan_player{slot}')),
                            'slot': slot,
                            'is_player': True,
                            'sector_id': sid,
                            'x': round(float(lf.get('x', 0))),
                            'z': round(float(lf.get('z', 0))),
                            'docked': bool(lf.get('docked', False)),
                        })
                merged_player_ships = list(by_code.values()) + extras

        for c in reversed(chat_rows):
            sl = c.get('slot')
            nm = c.get('name')
            if sl and nm and sl in players_by_slot:
                cur_nm = players_by_slot[sl].get('name', '')
                if not cur_nm or cur_nm.startswith(('Company ', 'Player ')):
                    players_by_slot[sl]['name'] = nm

        players_list = [players_by_slot[k] for k in sorted(players_by_slot)]
        save_age = round(max(0.0, time.time() - save_mtime), 1) if save_mtime else None

        live_payload = {
            'timestamp': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
            'server': {
                'name': server_name,
                'mode': mode,
                'mode_label': 'Split Companies' if mode == 'factions' else 'Co-op',
                'tick': tick,
                'hz': hz,
                'sync_state': sync_state,
                'online_count': sum(1 for p in players_list if p.get('online')),
                'company_count': len(players_list),
                'live_age_s': live_age_s,
            },
            'players': players_list,
            'player_ships': merged_player_ships,
            'chat': chat_rows,
            'save_status': {
                'loaded': map_data is not None,
                'file': save_file,
                'age_s': save_age,
                'parse_seconds': map_data.get('parse_seconds') if map_data else None,
                'error': save_err,
            },
        }
        with self._lock:
            self._live_data = live_payload

    def start(self) -> None:
        if self._thread is not None and self._thread.is_alive():
            return
        self._stop.clear()
        self.refresh_once()
        if self._stop.is_set():
            return
        self._thread = threading.Thread(target=self._loop, name='x4-webmap-watcher', daemon=True)
        self._thread.start()

    def stop(self) -> None:
        self._stop.set()
        if self._thread is not None and self._thread.is_alive():
            self._thread.join(timeout=3.0)

    def _loop(self) -> None:
        while not self._stop.wait(self.poll_seconds):
            try:
                self.refresh_once()
            except Exception:
                pass

    def get_map_bytes(self) -> tuple[bytes, str]:
        with self._lock:
            if self._map_json_bytes:
                return self._map_json_bytes, self._map_etag
            empty = json.dumps({
                'schema': 'x4mp-webmap-v1',
                'generated_at': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
                'save_info': {'file': ''},
                'stats': {'clusters': 0, 'sectors': 0, 'links': 0, 'gates': 0, 'stations': 0, 'player_ships': 0, 'npc_ships': 0},
                'factions': {},
                'faction_palette': FACTIONS,
                'clusters': [],
                'sectors': [],
                'links': [],
                'gates': [],
                'stations': [],
                'player_ships': [],
                'npc_ships': [],
            }, separators=(',', ':')).encode('utf-8')
            return empty, '"empty"'

    def get_live_dict(self) -> dict:
        with self._lock:
            return dict(self._live_data)

    def get_health(self) -> dict:
        with self._lock:
            has_map = self._map_data is not None
            stats = (self._map_data or {}).get('stats', {})
            return {
                'ok': True,
                'has_map': has_map,
                'sectors': stats.get('sectors', 0),
                'stations': stats.get('stations', 0),
                'links': stats.get('links', 0),
                'players': len(self._live_data.get('players', ())),
                'save': self._save_file,
                'uptime_s': round(time.time() - self._started_at, 1),
            }
