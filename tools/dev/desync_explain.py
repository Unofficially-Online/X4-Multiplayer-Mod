"""Name a live game's first desync from two PCs' logs: the first differing step, its digest part, the objects and the likely cause.

    python tools/dev/desync_explain.py PC1_FOLDER PC2_FOLDER [--x4 X4.exe] [--around 40]

Each folder is one client's run folder or problem report bundle: its engine-output.log (or the first *.log in it) and
the census records beside it (x4lan-census-<k>.txt). What it reads, all written by every PC of a session by default:
  DIGEST_PARTS   each part's hash of the per-step digest (native_gate_desync_record: the last 600 steps, written when the PC
                 heard of the game's first differing step; or native_gate_digest_parts / a trace window).
  RUNTIME_IDS_ROW / RUNTIME_IDS_CALLER   the shared runtime IDs a step made and the stacks and MD cues that made them.
  CHARACTER_PLAY_ROW   every animation a person started (its tick, its body).
  BODY_CLOCK_ROW   the station people's animation answers (native_gate_desync_record: the 150 steps before the split).
  census records   the objects of the first census whose roots differ (tools/dev/census_record_diff.py).
  DESYNC_RENDER  the PC's frame rate and whether its window was in front when it heard of the split.
  MOTION_STEP / MOTION_HASHES / MOTION_SHIP   the motion part's rows (diagnostics/motion_digest.h, native_gate_motion_digest):
                 each ship's row hash per step near the players (every row for the steps around the split) and its raw
                 motion words around the split. A far ship is in one step of 64 only: every row, raw too, of the look
                 before the split and of the two behind it.
  DESYNC_BODIES / BODY_PARTS   what every moving body is made of, at three steps behind the split that are the same on every PC
                 (determinism/physics/body_parts.h): its centre of mass, its mass, its parts' places.
It prints, in order: the first step whose digest differs and the parts that differ there; for a 'motion' part the ship
that parted first (its class, key, space and field) and whether one PC is that ship's state some steps ahead (a timing
split: the other PC reaches the same state later); the bodies whose shape is another on the two PCs; for a 'rid' part the allocations
one PC made and the other did not (or made a step later), and whether the other PC did the same work some steps later
(then rid is only the first per-step witness of a state the digest does not hash, e.g. a ship's motion); the people whose animation plays or body-clock answers part
first; the first census's differing objects with their class; each PC's frame rate and focus; and a 'likely cause' line.
Read only; nothing is written."""
import argparse
from collections import defaultdict
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import census_record_diff  # noqa: E402

PARTS = re.compile(r'DIGEST_PARTS tick=(\d+) (.*?) hash=([0-9a-f]+)')
RID_ROW = re.compile(r'RUNTIME_IDS_ROW index=\d+ tick=(\d+) next=([0-9a-f]+) count=(\d+) .*? keys=(\S*)')
CALLER = re.compile(r'RUNTIME_IDS_CALLER tick=\d+ .*?frames=(\S+)(?: cue=(\S+))? key=([0-9a-f]{8})')
PLAY = re.compile(r'CHARACTER_PLAY_ROW index=\d+ tick=(\d+) .*? result=(\d+) .*?level=(-?\d+) .*?npc=([0-9a-f]{16})')
BODY = re.compile(r'BODY_CLOCK_ROW index=\d+ tick=(\d+) id=([0-9a-f]{16}) ask=(\w+) motion=([0-9a-f]{8}) value=(\S+)(?: bits=([0-9a-f]{16}))?')
RENDER = re.compile(r'DESYNC_RENDER first=(\d+) .*?fps=(\d+) eff_fps=(\d+) .*?focused=(\d+)')
FIRST = re.compile(r'(?:SYNCVIEW_OUT|DESYNC_RECORD) first=(\d+)')
KNOWN_CLASSES = {'02b38a48': 'U::NPC'}   # the census type of a station person (session/join/join_world.h)
MOTION_STEP = re.compile(r'MOTION_STEP tick=(\d+) hash=([0-9a-f]+) near=(\d+) slice=(\d+) spaces=(\d+) rows=(\d+)(?: scope=(\w+))?')
MOTION_HASHES = re.compile(r'MOTION_HASHES tick=(\d+) i=\d+((?: [0-9a-f]+:[0-9a-f]+:[0-9a-f]{16}:[0-9a-f]+)*)')
MOTION_SHIP = re.compile(r'MOTION_SHIP tick=(\d+) key=([0-9a-f]{16}) space=([0-9a-f]{16}) type=([0-9a-f]+) ctl=([0-9a-f]+) '
                         r'flags=([0-9a-f]+) count=(\d+) hash=([0-9a-f]{16}) w=([0-9a-f]{144})(?: aux=([0-9a-f]{16}))?')
# diagnostics/motion_digest.h's ship classes (9.00 vtable RVAs) and the controller kinds whose words it reads
SHIP_CLASSES = {0x2b7d738: 'ship XS', 0x2b7feb8: 'ship S', 0x2b82440: 'ship M', 0x2b9bff8: 'ship L', 0x2b99a88: 'ship XL'}
NAV_CONTROLLER, DOCK_CONTROLLERS = 0x2c51158, (0x2c3fdc0, 0x2c3e568)
MOTION_DOCKED = 64   # a ship in a docking bay of a near space: its space is the bay, aux its platform
MOTION_NEAR, MOTION_FIELDS = 1, (('position', 0, 3), ('rotation', 3, 12), ('velocity', 12, 15), ('angular velocity', 15, 18))
MOTION_LOOKS = (-64, 64, 128)   # a far ship's other looks (native_gate_probe.lua ticklog.MOTION_LOOKS)


BODIES = re.compile(r'DESYNC_BODIES first=\d+ tick=(\d+)')
BODY_PARTS = re.compile(r'BODY_PARTS key=([0-9a-f]{16}) id=([0-9a-f]+)/\d+ rec=(\d) scene=(\S) m=(\d) at=[0-9a-f]{24} rot=[0-9a-f]{32} '
                        r'mass=([0-9a-f]{8}) shape=(\S+)(?: com=([0-9a-f]{24}) parts=(\d+) sum=([0-9a-f]{16})(?: ([0-9a-f,]+))?)?')
# a ship nobody steers (steady, accelerating): its row's aux is its start time
FORMULA_CONTROLLERS = (0x2c3f7c0, 0x2c3eb28)


def log_of(folder):
    folder = Path(folder)
    if folder.is_file():
        return folder
    for name in ('engine-output.log', 'client.log'):
        if (folder / name).exists():
            return folder / name
    logs = sorted(folder.glob('*.log'))
    if not logs:
        raise SystemExit(f'{folder}: no log')
    return logs[0]


def read(folder):
    """The rows this tool reads from one PC's log."""
    out = {'parts': {}, 'rid': {}, 'callers': {}, 'plays': defaultdict(list), 'body': defaultdict(list), 'render': None, 'first': None,
           'motion': {}, 'motion_raw': {}, 'bodies': {}}
    bodies = {}   # of the step the last DESYNC_BODIES row names
    with open(log_of(folder), encoding='utf-8', errors='replace') as lines:
        for line in lines:
            if 'DIGEST_PARTS' in line:
                m = PARTS.search(line)
                if m:
                    out['parts'][int(m.group(1))] = (dict(kv.split('=', 1) for kv in m.group(2).split()), m.group(3))
            elif 'RUNTIME_IDS_ROW' in line:
                m = RID_ROW.search(line)
                if m:
                    keys = {}
                    for kv in m.group(4).split(','):
                        if ':' in kv:
                            k, n = kv.split(':', 1)
                            keys[k] = int(n)
                    out['rid'][int(m.group(1))] = (m.group(2), keys)
            elif 'RUNTIME_IDS_CALLER' in line:
                m = CALLER.search(line)
                if m:
                    out['callers'][m.group(3)] = m.group(2) or m.group(1)
            elif 'CHARACTER_PLAY_ROW' in line:
                m = PLAY.search(line)
                if m:
                    out['plays'][m.group(4)].append((int(m.group(1)), int(m.group(2)), int(m.group(3))))
            elif 'BODY_CLOCK_ROW' in line:
                m = BODY.search(line)
                if m:
                    # the motion key's top byte is this process's own (an asset handle's): left out
                    out['body'][m.group(2)].append((int(m.group(1)), m.group(3), m.group(4)[2:], m.group(5), m.group(6)))
            elif 'BODY_PARTS ' in line:
                m = BODY_PARTS.search(line)
                if m:
                    key, own, record = int(m.group(1), 16), int(m.group(2), 16), int(m.group(3))
                    bodies.setdefault((key, 0 if key else own, record), dict(zip(
                        ('scene', 'motion', 'mass', 'shape', 'com', 'parts', 'sum', 'raw'), m.group(4, 5, 6, 7, 8, 9, 10, 11))))
            elif 'DESYNC_BODIES' in line:
                m = BODIES.search(line)
                if m:
                    bodies = out['bodies'].setdefault(int(m.group(1)), {})
            elif 'MOTION_' in line:
                read_motion(out, line)
            elif 'DESYNC_RENDER' in line:
                m = RENDER.search(line)
                if m:
                    out['render'] = {'fps': int(m.group(2)), 'eff_fps': int(m.group(3)), 'focused': m.group(4) == '1'}
            elif out['first'] is None and ('SYNCVIEW_OUT' in line or 'DESYNC_RECORD' in line):
                m = FIRST.search(line)
                if m:
                    out['first'] = int(m.group(1))
    return out


def read_motion(out, line):
    """One motion row into out['motion'] (tick -> {'scope', 'rows': {ship: (space, hash, flags)}}) or out['motion_raw']
    ((tick, key) -> its fields). A marker row (no key: a capped or gone space) is keyed ('space', its space)."""
    m = MOTION_STEP.search(line)
    if m:
        step = out['motion'].setdefault(int(m.group(1)), {'rows': {}})
        step.update(scope=m.group(7) or 'all', hash=m.group(2), near=int(m.group(3)), slice=int(m.group(4)))
        return
    m = MOTION_HASHES.search(line)
    if m:
        rows = out['motion'].setdefault(int(m.group(1)), {'rows': {}, 'scope': 'all'})['rows']
        for item in m.group(2).split():
            key, space, h, flags = item.split(':')
            key, space = int(key, 16), int(space, 16)
            rows[key if key else ('space', space)] = (space, h, int(flags, 16))
        return
    m = MOTION_SHIP.search(line)
    if m:
        w = bytes.fromhex(m.group(9))
        out['motion_raw'][(int(m.group(1)), int(m.group(2), 16))] = {
            'space': int(m.group(3), 16), 'type': int(m.group(4), 16), 'ctl': int(m.group(5), 16), 'flags': int(m.group(6), 16),
            'words': [int(m.group(9)[8 * i:8 * i + 8], 16) for i in range(18)], 'hash': m.group(8), 'raw': w,
            'aux': m.group(10)}


def motion_rows(pc, t, near_only):
    step = pc['motion'].get(t)
    if not step:
        return None
    return {k: v for k, v in step['rows'].items() if not near_only or v[2] & MOTION_NEAR}


def motion_first(a, b, after=0):
    """(step, [ships that differ]) of the first step from `after` whose motion rows differ on the two PCs (the near rows
    only when either PC wrote those alone), or None."""
    for t in sorted(t for t in set(a['motion']) & set(b['motion']) if t >= after):
        near_only = a['motion'][t].get('scope') != 'all' or b['motion'][t].get('scope') != 'all'
        ra, rb = motion_rows(a, t, near_only), motion_rows(b, t, near_only)
        ships = sorted((k for k in set(ra) | set(rb) if (ra.get(k) or (0, None))[1] != (rb.get(k) or (0, None))[1]), key=str)
        if ships:
            return t, ships
    return None


def motion_ahead(x, y, key, t, most=60):
    """d when PC x's state of `key` at step t is PC y's at t+d (and stays d apart on the next steps both logs hold), else None."""
    hx = (x['motion'].get(t, {}).get('rows', {}).get(key) or (0, None))[1]
    if not hx:
        return None
    for d in range(1, most + 1):
        if (y['motion'].get(t + d, {}).get('rows', {}).get(key) or (0, None))[1] != hx:
            continue
        checks = [(t + i, t + i + d) for i in range(1, 4)]
        later = [((x['motion'].get(i, {}).get('rows', {}).get(key) or (0, None))[1],
                  (y['motion'].get(j, {}).get('rows', {}).get(key) or (0, None))[1]) for i, j in checks]
        if all(p == q for p, q in later if p and q):
            return d
    return None


def motion_floats(words):
    import struct
    return [struct.unpack('<f', w.to_bytes(4, 'little'))[0] for w in words]


def motion_ship(a, b, t, key):
    """The lines that name one differing ship of step t: class, space, field, values and who is ahead."""
    ra = (a['motion'].get(t, {}).get('rows', {})).get(key)
    rb = (b['motion'].get(t, {}).get('rows', {})).get(key)
    if isinstance(key, tuple):
        return [f'  space {key[1]:x}: its marker row (too many children or ships, or gone) differs'], None
    raw_a, raw_b = a['motion_raw'].get((t, key)), b['motion_raw'].get((t, key))
    raw = raw_a or raw_b
    cls = SHIP_CLASSES.get(raw['type'], 'class %x' % raw['type']) if raw else 'ship'
    space = (ra or rb)[0]
    docked = bool(((ra or rb)[2] if (ra or rb) else 0) & MOTION_DOCKED)
    head = f'  {cls} {key:016x} ' + (f'docked in bay {space:x}' if docked else f'in space {space:x}')
    if not ra or not rb:
        return [head + f': in the rows of PC {1 if ra else 2} only'], (cls, key, space, None, None, 'presence')
    field = None
    detail = ''
    if raw_a and raw_b:
        if raw_a['ctl'] != raw_b['ctl']:
            field = 'controller (%x on PC 1, %x on PC 2)' % (raw_a['ctl'], raw_b['ctl'])
        elif raw_a['ctl'] in DOCK_CONTROLLERS:
            field = 'dock controller state' + (" and its bay's platform" if raw_a.get('aux') != raw_b.get('aux') else '')
        else:
            names = [n for n, i, j in MOTION_FIELDS if raw_a['words'][i:j] != raw_b['words'][i:j]]
            if raw_a.get('aux') != raw_b.get('aux'):
                names.append('start time or acceleration' if raw_a['ctl'] in FORMULA_CONTROLLERS else "its bay's platform")
            field = ', '.join(names) or 'flags or class'
            pa, pb = motion_floats(raw_a['words'][0:3]), motion_floats(raw_b['words'][0:3])
            dist = sum((p - q) ** 2 for p, q in zip(pa, pb)) ** 0.5
            fmt = lambda v: '(' + ', '.join('%.6g' % f for f in v) + ')'
            detail = (f'; position PC 1 {fmt(pa)} PC 2 {fmt(pb)}, {dist:.6g} m apart; velocity PC 1 '
                      f'{fmt(motion_floats(raw_a["words"][12:15]))} PC 2 {fmt(motion_floats(raw_b["words"][12:15]))}')
    ahead = motion_ahead(a, b, key, t)
    late, early = (2, 1) if ahead else (1, 2)
    if not ahead:
        ahead = motion_ahead(b, a, key, t)
    text = head + f': {field or "its row"} differs' + detail
    if ahead:
        text += f'; ahead by {ahead} step{"s" if ahead > 1 else ""} on PC {early} (PC {late} reaches the same state {ahead} step{"s" if ahead > 1 else ""} later)'
    return [text], (cls, key, space, ahead, early if ahead else None, field)


def bodies_story(a, b):
    """The moving bodies whose shape is another on the two PCs at the first step both wrote, and {key: the distance of the
    two centres of mass in metres, None when a shape has none}. Where a body lies is not compared: that follows from the split."""
    both = sorted(set(a['bodies']) & set(b['bodies']))
    if not both:
        return (['moving bodies: no step both PCs wrote'] if a['bodies'] or b['bodies'] else []), {}
    t = both[0]
    ra, rb = a['bodies'][t], b['bodies'][t]
    apart, lines = {}, []
    for body in sorted(set(ra) & set(rb)):
        x, y = ra[body], rb[body]
        what = [name for name, field in (('motion type', 'motion'), ('shape', 'shape'), ('mass', 'mass'), ('centre of mass', 'com'),
                                         ('number of parts', 'parts'), ("parts' places", 'sum')) if x[field] != y[field]]
        if not what:
            continue
        far = None
        if x['com'] and y['com']:
            p, q = (motion_floats([int(r['com'][8 * i:8 * i + 8], 16) for i in range(3)]) for r in (x, y))
            far = sum((i - j) ** 2 for i, j in zip(p, q)) ** 0.5
        apart[body[0]] = max(far or 0.0, apart.get(body[0]) or 0.0) if far is not None else apart.get(body[0])
        named = [i for i, (p, q) in enumerate(zip((x['raw'] or '').split(','), (y['raw'] or '').split(','))) if p != q]
        lines.append(f'  {body[0]:016x} body {body[2]} (scene {x["scene"]}): {", ".join(what)}'
                     + (f'; centres of mass {far:.6g} m apart' if far else '') + (f'; part {", ".join(map(str, named))}' if named else ''))
    alone = [len(set(p) - set(q)) for p, q in ((ra, rb), (rb, ra))]
    return ([f'moving bodies at step {t}: {len(set(ra) & set(rb))} on both PCs, {alone[0]} on PC 1 only, {alone[1]} on PC 2 only; '
             f'{len(lines)} of another shape:'] + lines[:8]), apart


def motion_looks(a, b, t, key):
    """The lines of a far ship's looks: 64 steps before `t`, where it stood alike, at `t`, and 64 and 128 behind it. How far
    PC 2's ship is from PC 1's along its flight (below 0: behind it), in seconds of it, too, and across it: the same way flown
    earlier or later lies along it, another way across. (How long a step is, is not the same in every game.)"""
    out = []
    for look in sorted((0, *MOTION_LOOKS)):
        one, two = a['motion_raw'].get((t + look, key)), b['motion_raw'].get((t + look, key))
        if not one and not two:
            continue
        head = f'    {look:+d} steps: '
        if not one or not two:
            out.append(head + f'in the raw rows of PC {1 if one else 2} only')
            continue
        place, other = motion_floats(one['words'][0:3]), motion_floats(two['words'][0:3])
        flown = motion_floats(one['words'][12:15])
        speed = sum(v * v for v in flown) ** 0.5
        apart = sum((p - q) ** 2 for p, q in zip(place, other)) ** 0.5
        if one['hash'] == two['hash']:
            text = 'alike'
        elif speed > 0:
            along = sum((q - p) * v for p, q, v in zip(place, other, flown)) / speed
            across = max(apart * apart - along * along, 0.0) ** 0.5
            text = f'{apart:.6g} m apart: PC 2 {along:+.4g} m along its flight ({along / speed:+.3g} s), {across:.4g} m across'
        else:
            text = f'{apart:.6g} m apart'
        where = f'space {one["space"]:x}' if one['space'] == two['space'] else f'space {one["space"]:x} on PC 1, {two["space"]:x} on PC 2'
        control = f'{one["ctl"]:x}' if one['ctl'] == two['ctl'] else f'{one["ctl"]:x} on PC 1, {two["ctl"]:x} on PC 2'
        out.append(head + text + '; PC 1 at (' + ', '.join('%.6g' % v for v in place) + f'), {speed:.6g} m/s, {where}, controller {control}')
    return out


def motion_story(a, b, tick, around):
    """The motion part's lines and its cause (or None)."""
    first = motion_first(a, b, tick - around)
    if not first:
        return ['motion rows: none that differ (the PCs wrote no MOTION_HASHES rows of these steps)'], None
    t, ships = first
    out = [f'motion: first step with a differing ship: {t}; {len(ships)} ship(s) or space(s) differ:']
    named = None
    for key in ships[:6]:
        lines, info = motion_ship(a, b, t, key)
        out += lines
        if not isinstance(key, tuple):
            out += motion_looks(a, b, t, key)
        named = named or info
    if not named:
        return out, None
    cls, key, space, ahead, early, field = named
    row = a['motion'][t]['rows'].get(key) or b['motion'][t]['rows'].get(key)
    if ahead:
        cause = (f'{cls} {key:016x} (space {space:x}) is {ahead} step(s) ahead on PC {early} from step {t}: the same motion, '
                 'started earlier on one PC (its orders, undock or pilot ran sooner): a timing split; look at per-PC state at '
                 'that step (frame pacing, focus) and at what starts that ship')
    elif not row[2] & MOTION_NEAR:
        cause = (f'{cls} {key:016x} (space {space:x}), far from the players, parted in {field or "its motion"} at step {t} or up to '
                 '63 steps before it: such a ship is looked at in one step of 64 only, so these rows cannot say whether one PC is '
                 'only some steps ahead; its looks are above')
    else:
        cause = (f'{cls} {key:016x} (space {space:x}) parted in {field or "its motion"} at step {t} and is not the other PC\'s '
                 'state some steps later: its motion itself differs (an input to its flight)')
    return out, cause


def first_parts(a, b):
    """(tick, [parts that differ]) of the first step both PCs wrote parts for whose hash differs, or None."""
    for tick in sorted(set(a['parts']) & set(b['parts'])):
        (pa, ha), (pb, hb) = a['parts'][tick], b['parts'][tick]
        if ha != hb:
            return tick, [k for k in pa if pa.get(k) != pb.get(k)]
    return None


def first_part_step(a, b, after):
    """(tick, [parts that differ]) of the first step from `after` on whose digest parts differ, or None: when the first
    differing step differs in the hash alone (data outside every part, e.g. a forced test desync's tag), the parts part
    a step or more later."""
    for tick in sorted(t for t in set(a['parts']) & set(b['parts']) if t >= after):
        (pa, _), (pb, _) = a['parts'][tick], b['parts'][tick]
        which = [k for k in pa if pa.get(k) != pb.get(k)]
        if which:
            return tick, which
    return None


def rid_story(a, b, tick, around):
    """The allocations around the step: a key one PC made at a tick and the other at another (or never)."""
    lines = []
    ticks = [t for t in sorted(set(a['rid']) | set(b['rid'])) if tick - around <= t <= tick]
    for t in ticks:
        ka, kb = a['rid'].get(t, (None, {}))[1], b['rid'].get(t, (None, {}))[1]
        if ka == kb:
            continue
        only_a = {k: n - kb.get(k, 0) for k, n in ka.items() if n > kb.get(k, 0)}
        only_b = {k: n - ka.get(k, 0) for k, n in kb.items() if n > ka.get(k, 0)}
        name = lambda keys: ', '.join(f'{a["callers"].get(k) or b["callers"].get(k) or k} x{n}' for k, n in sorted(keys.items()))
        lines.append(f'  step {t}: only PC 1 made {name(only_a) or "-"}; only PC 2 made {name(only_b) or "-"}')
        if len(lines) >= 4:
            break
    return lines


def rid_only(a, b, t):
    """The allocations PC 1 made at step t beyond PC 2's, and PC 2's beyond PC 1's ({key: count} each)."""
    ka, kb = a['rid'].get(t, (None, {}))[1], b['rid'].get(t, (None, {}))[1]
    return ({k: n - kb.get(k, 0) for k, n in ka.items() if n > kb.get(k, 0)},
            {k: n - ka.get(k, 0) for k, n in kb.items() if n > ka.get(k, 0)})


def rid_shift(a, b, tick, ahead=60):
    """Whether the first differing step's one-sided allocations are the same work the other PC did a few steps later
    (d7b of 9 Dec: an NPC ship's default orders and its pilot's state machine, two steps later on PC 1; the rid part
    equal again 29 steps on). Returns (late PC, {steps later: [keys]}, keys without a twin, step of rid equal again) or
    None when the step has no one-sided allocation."""
    only_a, only_b = rid_only(a, b, tick)
    if not only_a and not only_b:
        return None
    early, late = (only_b, 1) if only_b and not only_a else (only_a, 2) if only_a and not only_b else (None, None)
    if early is None:
        return None
    later = [rid_only(a, b, t)[late - 1] for t in range(tick + 1, tick + ahead + 1)]
    shifts, missing = defaultdict(list), []
    for key in sorted(early):
        d = next((i + 1 for i, keys in enumerate(later) if keys.get(key, 0) >= early[key]), None)
        if d is None:
            missing.append(key)
        else:
            shifts[d].append(key)
    equal_again = next((t for t in sorted(set(a['parts']) & set(b['parts'])) if t > tick and
                        a['parts'][t][0].get('rid') == b['parts'][t][0].get('rid')), None)
    return late, dict(shifts), missing, equal_again


def play_story(a, b, tick, around):
    """People whose animation plays fall on other steps on the two PCs, first by step."""
    out = []
    for npc in sorted(set(a['plays']) | set(b['plays'])):
        pa = [p for p in a['plays'].get(npc, []) if tick - around * 10 <= p[0] <= tick + around]
        pb = [p for p in b['plays'].get(npc, []) if tick - around * 10 <= p[0] <= tick + around]
        if npc == '0' * 16 or [p[:2] for p in pa] == [p[:2] for p in pb]:
            continue
        for x, y in zip(pa + [None] * len(pb), pb + [None] * len(pa)):
            if x is None or y is None or x[:2] != y[:2]:
                at = min(p[0] for p in (x, y) if p)
                out.append((at, npc, x, y))
                break
    return sorted(out)[:5]


def body_story(a, b, tick):
    """The first answer a person's animation got differently: (step, person, ask, PC 1's, PC 2's, who answered)."""
    found = []
    for npc in set(a['body']) & set(b['body']):
        ra = {(t, ask, m): (v, bits) for t, ask, m, v, bits in a['body'][npc]}
        rb = {(t, ask, m): (v, bits) for t, ask, m, v, bits in b['body'][npc]}
        for key in sorted(set(ra) & set(rb)):
            if ra[key][0] != rb[key][0]:
                found.append((key[0], npc, key[1], key[2], ra[key], rb[key]))
                break
    return sorted(found)[:3]


def source_story(a, b):
    """Per person, the first step whose elapsed answer came from the step clock on one PC and from X4's own control on the
    other: (step, person, motion, PC 1's source, PC 2's source)."""
    found = []
    for npc in set(a['body']) & set(b['body']):
        ra = {(t, m): answered_by(bits) for t, ask, m, v, bits in a['body'][npc] if ask == 'elapsed'}
        rb = {(t, m): answered_by(bits) for t, ask, m, v, bits in b['body'][npc] if ask == 'elapsed'}
        for key in sorted(set(ra) & set(rb)):
            if ra[key] != rb[key]:
                found.append((key[0], npc, key[1], ra[key], rb[key]))
                break
    return sorted(found)[:3]


def answered_by(bits):
    """'X4' for a float of the animation system's own control (its low 29 bits zero), else 'clock'."""
    if not bits:
        return '-'
    return 'X4' if int(bits, 16) & ((1 << 29) - 1) == 0 else 'clock'


def census_story(folder_a, folder_b, x4=None):
    ra, rb = census_record_diff.records(folder_a), census_record_diff.records(folder_b)
    for tick in sorted(set(ra) & set(rb)):
        if ra[tick]['state'] == rb[tick]['state']:
            continue
        rows = census_record_diff.differing(ra[tick], rb[tick])
        names = dict(KNOWN_CLASSES)
        if x4:
            try:
                names.update(census_record_diff.class_names(x4, {r[2] for r in rows}))
            except Exception:   # noqa: BLE001 - a name is a help, not needed
                pass
        # record 2 (12 Dec): a differing raw health value is named with the domains (hull=A|B)
        return tick, [(saved, side, names.get(kind, kind), parent,
                       domains + [f'{field}={p}|{q}' for field, (p, q) in ((raw[0] if raw else None) or {}).items()])
                      for saved, side, kind, parent, domains, *raw in rows]
    return None


def explain(folder_a, folder_b, x4=None, around=40):
    a, b = read(folder_a), read(folder_b)
    out, causes = [], []
    first = a['first'] if a['first'] is not None else b['first']
    out.append(f'the relay\'s first differing step: {first if first is not None else "not in these logs"}')
    parts = first_parts(a, b)
    if parts:
        tick, which = parts
        out.append(f'first step with a differing digest in both logs: {tick}; parts: {", ".join(which) or "(the hash only)"}')
        later = None if which else first_part_step(a, b, tick)
        if later:
            tick, which = later
            out.append(f'first step whose parts differ: {tick}; parts: {", ".join(which)}')
        motion_cause = None
        if 'motion' in which:
            story, motion_cause = motion_story(a, b, tick, around)
            out += story
            if motion_cause:
                causes.append(motion_cause)
            story, apart = bodies_story(a, b)
            out += story
            began = motion_first(a, b, tick - around)
            ship = next((k for k in began[1] if apart.get(k)), None) if began else None
            if ship:
                causes.insert(0, f'the shape of {ship:016x} is another on the two PCs, its centres of mass are {apart[ship]:.6g} m apart: '
                                 'a body flies by its centre of mass; look at what set the places of its parts (animations, the '
                                 "picture's copy)")
        if 'rid' in which:
            story = rid_story(a, b, tick, around)
            out += ['shared runtime IDs:'] + (story or ['  (no RUNTIME_IDS_ROW rows: native_gate_runtime_ids_rows was off)'])
            if any('PerformPath' in s or 'Animation' in s or 'Walk' in s for s in story):
                causes.append('a station person\'s path step (npc_state_machines PerformPath) ran a step apart: its animation or walk ended on another step')
            # the digest's rid part of a step is taken before some of the step's allocations: start at the first row apart
            row_first = next((t for t in sorted(set(a['rid']) | set(b['rid'])) if tick - around <= t <= tick and any(rid_only(a, b, t))), tick)
            shift = rid_shift(a, b, row_first)
            if shift:
                late, shifts, missing, equal_again = shift
                name = lambda k: a['callers'].get(k) or b['callers'].get(k) or k
                for d, keys in sorted(shifts.items()):
                    out.append(f'  the same on PC {late} {d} step{"s" if d > 1 else ""} later: {", ".join(name(k) for k in keys)}')
                if missing:
                    out.append(f'  not on PC {late} within 60 steps: {", ".join(name(k) for k in missing)}')
                if equal_again:
                    out.append(f'  rid part equal again at step {equal_again}')
                if shifts and not missing:
                    has_motion = any('motion' in p for p, _ in list(a['parts'].values()) + list(b['parts'].values()))
                    unseen = ('the motion part was equal: not the motion of a ship near the players or in that step\'s slice; '
                              if has_motion else 'the per-step digest hashed no motion (the world only at its census steps); ')
                    causes.append(f'the same shared work ran on both PCs, on PC {late} {max(shifts)} step(s) later: what these '
                                  'scripts waited on (a ship\'s motion or dock, a person) parted earlier and unseen; ' + unseen +
                                  'rid is the first witness, not the cause: look at the first census that differs and at per-PC '
                                  'state (frame pacing, focus)')
        center = tick
    else:
        out.append('no step with digest parts on both PCs (native_gate_desync_record off, or the logs end before the split)')
        center = first or 0
    plays = play_story(a, b, center, around)
    if plays:
        out.append('people whose animation plays fall on other steps (first per person):')
        for at, npc, x, y in plays:
            out.append(f'  {npc} at {at}: PC 1 {x[:2] if x else "none"} PC 2 {y[:2] if y else "none"}' + (f' (level {(x or y)[2]})' if (x or y) else ''))
    body = body_story(a, b, center)
    if body:
        out.append('first body-clock answer that differs (step, person, question, PC 1, PC 2):')
        for t, npc, ask, m, x, y in body:
            out.append(f'  {t} {npc} {ask} motion {m}: PC 1 {x[0]}, PC 2 {y[0]}')
    sources = source_story(a, b)
    if sources:
        out.append('people whose animation answers came from the step clock on one PC and from X4 on the other (first step):')
        for t, npc, m, x, y in sources:
            out.append(f'  {t} {npc} motion {m}: PC 1 {x}, PC 2 {y}')
        t, npc, m, x, y = sources[0]
        causes.insert(0, f"person {npc}'s animation (motion {m}) was answered by X4's own camera-dependent control on PC "
                         f"{1 if x == 'X4' else 2} from step {t} (a play the body clock did not note, lockstep_move_rng.h): "
                         "its end, and the person's next path step, fell a step apart")
    census = census_story(folder_a, folder_b, x4)
    if census:
        tick, rows = census
        out.append(f'first census that differs: {tick}, {len(rows)} objects:')
        for saved, side, kind, parent, domains in rows[:12]:
            out.append(f'  {saved} {kind} parent={parent} {"/".join(domains)}{"" if side == "both" else " (changed on PC " + ("1" if side == "a" else "2") + " only)"}')
        if rows and all(r[2] == 'U::NPC' for r in rows):
            causes.append('only station people moved differently: their animation timing (body clock, character play)')
    for n, pc in ((1, a), (2, b)):
        r = pc['render']
        out.append(f'PC {n}: ' + (f'{r["fps"]} fps (effective {r["eff_fps"]}), window {"in front" if r["focused"] else "in the background"}' if r else 'no DESYNC_RENDER row'))
    out.append('likely cause: ' + (causes[0] if causes else 'not named by these rows (see the parts and objects above)'))
    return '\n'.join(out)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument('pc1', type=Path)
    p.add_argument('pc2', type=Path)
    p.add_argument('--x4', type=Path, help="an X4.exe of the game's build: the census types' class names (read only)")
    p.add_argument('--around', type=int, default=40, help='steps before the first differing one to read allocations and plays in')
    a = p.parse_args(argv)
    print(explain(a.pc1, a.pc2, a.x4, a.around))
    return 0


if __name__ == '__main__':
    sys.exit(main())
