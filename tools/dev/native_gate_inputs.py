"""Protocol 3 input container: Python reference of the blob multiplexing and hit claim payload.

Independent implementation of input_mux_decode/encode and hit_payload_decode/encode in
src/native/engine/determinism/physics/hit_claims.h; tests cross-check it against the Lua mirror
(tools/dev/native_gate_inputs_core.lua) and, opt-in, against the C functions themselves.
Report: reports/LOCKSTEP-INPUT-MUX-20261029.txt. The chat section (kind 0x43, native_gate_chat_core.lua) is presentation
only (PRESENTATION): never in the multiplexer's receipt. The save section (kind 0x56 'V', 9 bytes: version 1, the periodic
save's tick u32 LE, this client's X4 save call in ms u32 LE; tools/dev/native_gate_probe.lua) feeds the periodic saves'
interval (native_gate_save_adapt).

    python tools/dev/native_gate_inputs.py decode 4d0101...
    python tools/dev/native_gate_inputs.py encode --pilot 01... --orders 50...
"""
import argparse
import json
import re
import sys

TAG, VERSION = 0x4d, 1
MAX_BYTES = 240
PILOT_BYTES, PILOT_VERSION = 28, 1
HITS_MAX, HIT_WINDOW = 14, 24
LOT_VERSION, LOT_HEAD, LOT_TARGET, LOT_CLAIM, LOT_SPREAD = 2, 4, 8, 16, 31
HIT_BYTES, HIT_VERSION, HITS_OLD_MAX = 26, 1, 8               # the first form of a claim: read only (recorded games)
NAMES_VERSION, NAMES_HEAD, NAMED_MAX, NAMES_PLACES, NAMES_WORDS = 3, 4, 32, 128, 4096   # hits named by their shot's touch (hit_native/names.h)
INCOMING, OUTGOING = 1, 2
KIND = {'pilot': 0x01, 'chat': 0x43, 'hits': 0x48, 'join': 0x4a, 'navmesh': 0x4e, 'octree': 0x4f, 'orders': 0x50, 'stock': 0x53,
        'ui': 0x55, 'save': 0x56, 'ffi': 0x58, 'hybrid': 0x59, 'mapview': 0x5a, 'ids': 0x49}
SECTIONS = ('pilot', 'chat', 'hits', 'ids', 'join', 'navmesh', 'octree', 'orders', 'stock', 'ui', 'save', 'ffi', 'hybrid', 'mapview')     # wire order
# Default local packing order: hot join records first (rare, small, and a join waits for them), then stock, the UI events
# and the relayed UI calls; a chat part after every input of the simulation; navmesh, octree and hybrid wait.
PRIORITY = ('join', 'save', 'stock', 'ui', 'ffi', 'pilot', 'orders', 'hits', 'chat', 'navmesh', 'octree', 'mapview', 'ids', 'hybrid')
# Presentation-only sections: never in the multiplexer's receipt (the digest data); skipped by a client that has not
# registered them (every other unregistered section refuses the slot's blob).
PRESENTATION = frozenset(('chat',))
NO_LEGACY = frozenset(('hits', 'navmesh', 'octree', 'stock', 'ui', 'ffi', 'hybrid', 'join', 'chat', 'save', 'mapview', 'ids'))   # sections without a legacy form
FFI_VERSION = 1                                               # presentation/ui/replay/ui_exports.h relayed FFI calls
STOCK_VERSION = 5                                             # players/input/pilot_stock.h record version byte
UI_VERSION = 1                                                # presentation/ui/replay/ui_replay.h section version byte
HYBRID_VERSION = 1                                            # determinism/attention/hybrid.h record version byte
JOIN_VERSION = 1                                              # hot join record version byte (native_gate_join.py)
CHAT_VERSION = 1                                              # chat part version byte (native_gate_chat_core.lua)
SAVE_VERSION, SAVE_BYTES = 1, 9                               # periodic save report (native_gate_probe.lua, native_gate_save_adapt)
MAPVIEW_VERSION, MAPVIEW_OP, MAPVIEW_MAX = 1, 6, 25            # the map's changes (native_gate_map_fresh_core.lua)
OCTREE_BYTES = 20                                     # determinism/navigation/nav_octree.h 'agreed' report
NAVMESH_BYTES = 4                                     # determinism/navigation/nav_mesh.h 'agreed' release report (u32 LE take tick)
HEX = re.compile(r'(?:[0-9a-f]{2})*')
ZERO = '0' * 16


class Refused(ValueError):
    """A strict refusal; str(error) is the reason token shared with the Lua mirror."""


def _bytes(text):
    if not isinstance(text, str) or not HEX.fullmatch(text):
        raise Refused('encoding')
    return bytes.fromhex(text)


def _mapview_ok(b):
    return MAPVIEW_OP < len(b) <= MAPVIEW_MAX and (len(b) - 1) % MAPVIEW_OP == 0 and b[0] == MAPVIEW_VERSION


# Runtime ID recycling cells (kind 0x49 'I', determinism/creation/runtime_ids.h rrc_report_text, native_gate_runtime_ids_recycle): version 1,
# round u32 LE, first cell u16 LE, cell count u8, then 14 bytes a cell (count u16, key and check 48 bits each, LE).
IDS_VERSION, IDS_HEAD, IDS_CELL = 1, 8, 14


def _ids_ok(b):
    return len(b) >= IDS_HEAD + IDS_CELL and (len(b) - IDS_HEAD) % IDS_CELL == 0 and b[0] == IDS_VERSION and b[7] == (len(b) - IDS_HEAD) // IDS_CELL


def decode(text):
    """Blob hex -> {section: payload hex} (absent sections omitted)."""
    b = _bytes(text)
    n = len(b)
    if n > MAX_BYTES:
        raise Refused('too_long')
    if n == 0:
        return {}
    if b[0] == KIND['pilot']:
        if n != PILOT_BYTES:
            raise Refused('pilot_length')
        return {'pilot': text}
    if b[0] == KIND['orders']:
        return {'orders': text}
    if b[0] != TAG:
        raise Refused('channel')
    if n < 2 or b[1] != VERSION:
        raise Refused('version')
    out, last, at = {}, 0, 2
    while at < n:
        if n - at < 2:
            raise Refused('truncated')
        kind, length = b[at], b[at + 1]
        at += 2
        if kind <= last:
            raise Refused('order')
        if not length or length > n - at:
            raise Refused('section_length')
        payload = b[at:at + length]
        if kind == KIND['pilot']:
            if length != PILOT_BYTES or payload[0] != PILOT_VERSION:
                raise Refused('pilot_length')
            out['pilot'] = payload.hex()
        elif kind == KIND['hits']:
            out['hits'] = payload.hex()
        elif kind == KIND['join']:
            if payload[0] != JOIN_VERSION:
                raise Refused('join_version')
            out['join'] = payload.hex()
        elif kind == KIND['navmesh']:
            if length != NAVMESH_BYTES:
                raise Refused('navmesh_length')
            out['navmesh'] = payload.hex()
        elif kind == KIND['octree']:
            if length != OCTREE_BYTES:
                raise Refused('octree_length')
            out['octree'] = payload.hex()
        elif kind == KIND['orders']:
            if payload[0] != KIND['orders']:
                raise Refused('orders_channel')
            out['orders'] = payload.hex()
        elif kind == KIND['stock']:
            if payload[0] != STOCK_VERSION:
                raise Refused('stock_version')
            out['stock'] = payload.hex()
        elif kind == KIND['ui']:
            if payload[0] != UI_VERSION:
                raise Refused('ui_version')
            out['ui'] = payload.hex()
        elif kind == KIND['ffi']:
            if payload[0] != FFI_VERSION:
                raise Refused('ffi_version')
            out['ffi'] = payload.hex()
        elif kind == KIND['hybrid']:
            if payload[0] != HYBRID_VERSION:
                raise Refused('hybrid_version')
            out['hybrid'] = payload.hex()
        elif kind == KIND['chat']:
            if payload[0] != CHAT_VERSION:
                raise Refused('chat_version')
            out['chat'] = payload.hex()
        elif kind == KIND['save']:
            if length != SAVE_BYTES or payload[0] != SAVE_VERSION:
                raise Refused('save_length')
            out['save'] = payload.hex()
        elif kind == KIND['mapview']:
            if not _mapview_ok(payload):
                raise Refused('mapview_length')
            out['mapview'] = payload.hex()
        elif kind == KIND['ids']:
            if not _ids_ok(payload):
                raise Refused('ids_length')
            out['ids'] = payload.hex()
        else:
            raise Refused('kind')
        last = kind
        at += length
    if not out or (len(out) == 1 and not set(out) & NO_LEGACY):
        raise Refused('noncanonical')
    return out


def check_section(name, text):
    b = _bytes(text)
    if not b or len(b) > 255:
        raise Refused('section_length')
    if name == 'pilot' and (len(b) != PILOT_BYTES or b[0] != PILOT_VERSION):
        raise Refused('pilot_length')
    if name == 'orders' and b[0] != KIND['orders']:
        raise Refused('orders_channel')
    if name == 'hits':
        decode_hits(text)
    if name == 'navmesh' and len(b) != NAVMESH_BYTES:
        raise Refused('navmesh_length')
    if name == 'octree' and len(b) != OCTREE_BYTES:
        raise Refused('octree_length')
    if name == 'stock' and b[0] != STOCK_VERSION:
        raise Refused('stock_version')
    if name == 'ui' and b[0] != UI_VERSION:
        raise Refused('ui_version')
    if name == 'ffi' and b[0] != FFI_VERSION:
        raise Refused('ffi_version')
    if name == 'hybrid' and b[0] != HYBRID_VERSION:
        raise Refused('hybrid_version')
    if name == 'join' and b[0] != JOIN_VERSION:
        raise Refused('join_version')
    if name == 'chat' and b[0] != CHAT_VERSION:
        raise Refused('chat_version')
    if name == 'save' and (len(b) != SAVE_BYTES or b[0] != SAVE_VERSION):
        raise Refused('save_length')
    if name == 'mapview' and not _mapview_ok(b):
        raise Refused('mapview_length')
    if name == 'ids' and not _ids_ok(b):
        raise Refused('ids_length')
    if name not in KIND:
        raise Refused('kind')


def encode(sections):
    """{section: payload hex} -> canonical blob hex ('' when empty)."""
    for name, text in sections.items():
        if name not in KIND:
            raise Refused('kind')
        check_section(name, text)
    if not sections:
        return ''
    if len(sections) == 1 and not set(sections) & NO_LEGACY:
        text = sections.get('pilot') or sections['orders']
        if len(text) > 2 * MAX_BYTES:
            raise Refused('too_long')
        return text
    out = bytearray([TAG, VERSION])
    for name in SECTIONS:
        if name in sections:
            payload = bytes.fromhex(sections[name])
            out += bytes([KIND[name], len(payload)]) + payload
            if len(out) > MAX_BYTES:
                raise Refused('too_long')
    return out.hex()


def _id(value):
    if not isinstance(value, str) or not re.fullmatch(r'[0-9a-f]{16}', value) or value == ZERO:
        raise Refused('identity')
    return int(value, 16)


def encode_hits(claims):
    """[{kind, observe16, projectile, target, point:[x,y,z]}] -> payload hex, a lot: count, version and number of targets,
    the oldest claim's observe16, each target once, then 16 bytes a claim (LE)."""
    if not isinstance(claims, list) or not 1 <= len(claims) <= HITS_MAX:
        raise Refused('count')
    seen, targets, rows = set(), [], []
    first = claims[0].get('observe16') if isinstance(claims[0], dict) else None
    for c in claims:
        if c.get('kind') not in (INCOMING, OUTGOING) or not isinstance(c.get('observe16'), int) or not 0 <= c['observe16'] <= 65535:
            raise Refused('claim')
        projectile, target = _id(c.get('projectile')), _id(c.get('target'))
        if projectile in seen:
            raise Refused('duplicate')
        seen.add(projectile)
        point = c.get('point')
        if not isinstance(point, (list, tuple)) or len(point) != 3 or any(not isinstance(v, int) or not -32767 <= v <= 32767 for v in point):
            raise Refused('point')
        if target not in targets:
            targets.append(target)
        at = (c['observe16'] - first + 0x8000) % 0x10000 - 0x8000
        rows.append((at, targets.index(target), c['kind'], projectile, point))
    oldest = min(row[0] for row in rows)
    if max(row[0] for row in rows) - oldest > LOT_SPREAD or LOT_HEAD + LOT_TARGET * len(targets) + LOT_CLAIM * len(rows) > MAX_BYTES - 4:
        raise Refused('room')
    out = bytearray([len(rows), LOT_VERSION << 4 | len(targets)]) + ((first + oldest) & 0xffff).to_bytes(2, 'little')
    for target in targets:
        out += target.to_bytes(8, 'little')
    for at, which, kind, projectile, point in rows:
        out += (at - oldest | which << 5 | (kind == OUTGOING) << 9).to_bytes(2, 'little') + projectile.to_bytes(8, 'little')
        for v in point:
            out += (v & 0xffff).to_bytes(2, 'little')
    return out.hex()


def _point(b):
    point = []
    for k in range(3):
        v = int.from_bytes(b[2 * k:2 * k + 2], 'little')
        if v == 0x8000:
            raise Refused('point')
        point.append(v - 0x10000 if v >= 0x8000 else v)
    return point


def _decode_lot(b):
    count, named = b[0], b[1] & 15
    if len(b) < LOT_HEAD or count > HITS_MAX or not 1 <= named <= count or len(b) != LOT_HEAD + LOT_TARGET * named + LOT_CLAIM * count:
        raise Refused('length')
    first = int.from_bytes(b[2:4], 'little')
    targets = [int.from_bytes(b[LOT_HEAD + LOT_TARGET * k:LOT_HEAD + LOT_TARGET * (k + 1)], 'little') for k in range(named)]
    if 0 in targets:
        raise Refused('identity')
    if len(set(targets)) != named:
        raise Refused('claim')
    claims, seen, names, ticks = [], set(), 0, []
    for i in range(count):
        c = b[LOT_HEAD + LOT_TARGET * named + LOT_CLAIM * i:][:LOT_CLAIM]
        word = int.from_bytes(c[:2], 'little')
        after, which = word & 31, word >> 5 & 15
        if word >> 10 or which > names or which >= named:
            raise Refused('claim')
        names += which == names
        ticks.append(after)
        point, projectile = _point(c[10:]), int.from_bytes(c[2:10], 'little')
        if not projectile:
            raise Refused('identity')
        if projectile in seen:
            raise Refused('duplicate')
        seen.add(projectile)
        claims.append({'kind': OUTGOING if word >> 9 else INCOMING, 'observe16': (first + after) & 0xffff,
                       'projectile': f'{projectile:016x}', 'target': f'{targets[which]:016x}', 'point': point})
    if names < named or min(ticks):
        raise Refused('claim')
    return claims


def _decode_names(b):
    """Hits named by their shot's touch: the step and the place in that step's list; a lot of the others may follow."""
    count, more, used = b[0], b[1] & 15, NAMES_HEAD + 2 * b[0]
    if count > NAMED_MAX or more > 1 or (len(b) < used + 2 if more else len(b) != used):
        raise Refused('length')
    first, claims, last = int.from_bytes(b[2:4], 'little'), [], -1
    for i in range(count):
        word = int.from_bytes(b[NAMES_HEAD + 2 * i:][:2], 'little')
        if word >= NAMES_WORDS or word <= last:
            raise Refused('claim')
        last = word
        claims.append({'kind': INCOMING, 'observe16': (first + word // NAMES_PLACES) & 0xffff, 'place': word % NAMES_PLACES})
    if more:
        if b[used + 1] >> 4 != LOT_VERSION:
            raise Refused('length')
        claims += _decode_lot(b[used:])
    return claims


def decode_hits(text):
    b = _bytes(text)
    if len(b) < 2 or not b[0]:
        raise Refused('length')
    if b[1] >> 4 == LOT_VERSION:
        return _decode_lot(b)
    if b[1] >> 4 == NAMES_VERSION:
        return _decode_names(b)
    if b[0] > HITS_OLD_MAX or len(b) != 1 + b[0] * HIT_BYTES:
        raise Refused('length')
    claims, seen = [], set()
    for i in range(b[0]):
        c = b[1 + i * HIT_BYTES:1 + (i + 1) * HIT_BYTES]
        if c[0] >> 4 != HIT_VERSION or c[0] & 15 not in (INCOMING, OUTGOING) or c[1]:
            raise Refused('claim')
        point = _point(c[20:])
        projectile, target = int.from_bytes(c[4:12], 'little'), int.from_bytes(c[12:20], 'little')
        if not projectile or not target:
            raise Refused('identity')
        if projectile in seen:
            raise Refused('duplicate')
        seen.add(projectile)
        claims.append({'kind': c[0] & 15, 'observe16': int.from_bytes(c[2:4], 'little'), 'projectile': f'{projectile:016x}',
                       'target': f'{target:016x}', 'point': point})
    return claims


def hit_observe(observe16, r):
    """Observe tick for a blob admitted at r (hit_stage), or Refused('far')."""
    if r < 2:
        raise Refused('far')   # hit_stage admits from tick 2
    back = ((r - 1) - observe16) % 65536
    if back > HIT_WINDOW or back > r - 1:
        raise Refused('far')
    return r - 1 - back


def pack(proposals, priority=PRIORITY):
    """The local proposal rule: sections in priority order, each within the bytes left after the
    container header and earlier sections (2 bytes per section header). Returns (blob, refused names)."""
    chosen, refused, used = {}, [], 2
    for name in priority:
        text = proposals.get(name)
        if not text:
            continue
        check_section(name, text)
        if len(text) // 2 > MAX_BYTES - used - 2:
            refused.append(name)
            continue
        chosen[name] = text
        used += 2 + len(text) // 2
    return encode(chosen), refused


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest='command', required=True)
    d = sub.add_parser('decode', help='decode one admitted blob')
    d.add_argument('hex')
    e = sub.add_parser('encode', help='encode sections (payload hex) into the canonical blob')
    for name in SECTIONS:
        e.add_argument('--' + name)
    args = parser.parse_args(argv)
    try:
        if args.command == 'decode':
            sections = decode(args.hex)
            if 'hits' in sections:
                sections['hit_claims'] = decode_hits(sections['hits'])
            print(json.dumps(sections, indent=1, sort_keys=True))
        else:
            print(encode({name: getattr(args, name) for name in SECTIONS if getattr(args, name)}))
    except Refused as error:
        print('refused', error)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
