"""Release check: what must pass before a build goes to the players. Runs the sessions it needs on this PC and prints
PASS/FAIL per check with the rows that decided it.

    python tools/dev/release_check.py perf --candidate DLL --baseline DLL[@COMMIT] [--baseline DLL@COMMIT ...]
        --save SAVE --session SESSION.json --recipe DIR [--solo K | --clients N] [--minutes 6] [--ablate KEY,...]
    python tools/dev/release_check.py missions --gate-dll DLL [--players 2|3] [--save ... | --fresh]
    python tools/dev/release_check.py satellite --gate-dll DLL --players 2|3
    python tools/dev/release_check.py quick --gate-dll DLL --players 2|3
    python tools/dev/release_check.py chat --gate-dll DLL --players 2|3 [--keys]
    python tools/dev/release_check.py colours --gate-dll DLL --players 2|3
    python tools/dev/release_check.py death --gate-dll DLL [--players 2]
    python tools/dev/release_check.py render --gate-dll DLL [--session2 DIR --session3 DIR] [--runs A,B,C]
    python tools/dev/release_check.py all --candidate DLL --baseline DLL@COMMIT --save ... --players 2|3
    python tools/dev/release_check.py perf-logs BASE.log CAND.log [--base-run DIR --cand-run DIR]   (no X4: two logs)
    python tools/dev/release_check.py report KIND RUN [RUN ...]                                      (no X4: the verdicts again)

What each check is (docs/PLAYTEST.md "Release check"):

  perf       the same session and scripted play (the plan PERF_PLAN: throttle, travel drive, turns, the guns on a target)
             with the candidate DLL and each baseline DLL, each from its own release's checkout (the baseline's commit is
             exported once into .local/release-check/repos/<commit>, so its launcher, probe and defaults are its own).
             Rows: FRAME_TIMING (every tick: the simulation thread's frame sim_us, its render part slot10_us, the gate's
             pre_us, the render-only frames rframe_us), PROBE_PROFILE (the probe's sections), RENDER_FRAMES (frames per
             step), the passes' joins, and the relay's released_at stamps for ticks per second at the session's fixed pace
             (30 Hz). FAIL when the candidate is more than 10% slower than a baseline per tick (sim_us + pre_us), per
             render-only frame (rframe_us) or in ticks per second. It names the largest differences: timing fields of every
             status row (FRAME_TIMING, PROBE_PROFILE sections, TRAVEL/PATH/MASS_TRAFFIC/REGION, RENDER_DISPLAY/SHOTS) and
             the per-tick rates of every counter of the status rows (e.g. PILOT_INPUTS eye= poses per tick), so a slower
             build points at the module that does more. --ablate runs the candidate again with each session key off
             (native_gate_KEY=false): the difference is that module's own cost (the presentation modules have no timers).
  missions   each player on its own client, through the UI replay script ops (rc_look, scoped like a person's menu):
             the mission manager opens (MapMenu in its mission mode), the client lists that player's missions and offers
             (and none of another player's: gate.mpp_owner of each listed mission is this slot or nobody), the active
             mission (what the HUD's mission panel shows) is one of that player's, the guidance target (the yellow
             objective) is that mission's objective target; a story offer is accepted (the Terran story's first offer
             from Story_Yaki_P<k>, after the cadet story; else the first generic offer) and becomes that player's mission.
  satellite  a fresh session with every player on the Terran cadet start and its own story copy; each player flies the
             cadet's first chapter by its own inputs (rc_drive: the mission made active as the mission manager does, Shift+A
             through the replayed input to the guidance, a satellite launched by the ship menu's call, the spacesuit, the
             repair laser on the broken satellite); PASS when every slot has `MILESTONE reached
             name=terran_cadet-M1-slot<k>`, its story's speech played on its own client only (MD_MEDIA), and the session
             stayed in sync (no DESYNC, every WORLD_HASH equal).
  quick      tonight's regressions, cheap: Shift+A resumes the saved destination after a continue (the autopilot flies
             at once); the HUD's set speed is steady at a constant simulated speed (OWN_THROTTLE rows); the lead marker
             and the aim dots hide beyond weapon range for players 2..N as for player 1 (PILOT_AIM_PRESENT); the weapon
             panel's state of player 2 equals player 1's (rc_weapons).
  chat       the players' chat (native_gate_chat.lua) on the cadet session: every player says a line in flight, on
             foot (after the get-up key) and in a menu (player 1 the mission manager, player 2 the Multiplayer session
             page), player 1 types one in the open box, /me and /name; PASS when every client applied the same lines at
             the same ticks (CHAT rows), every client drew the box (CHAT_SHOWN, no CHAT_FRAME_ERROR), the run's chat.log
             holds every line once and the session stayed in sync (no DESYNC, every WORLD_HASH equal). --keys: the tool
             also presses the real keys on client 1's window (it takes the focus for a moment, as a person at that
             window): the chat key opens the box, letters with flight and map keys among them are typed, Enter sends,
             then the second chat key ('\\') opens it again and Esc closes it; PASS when the line reached every client, the box
             opened twice by a key and the stock capture recorded no input while the box was open.
             Screenshots of every window at each stage go to .local/release-check/results/chat-<time>/.
  colours    every other player in its own colour (native_gate_player_colours) on the cadet session: the players' ships
             are put facing each other (script op slot_face), each targets another's, then each opens the map (the
             mission manager's, zoomed to its ship); PASS when every client armed the module, the target system took its entries (injected, none
             failed), the HUD's brackets and the radar's and the map's icons answered in the slot colours (rel=, map=),
             each client's set names every other slot and never its own, and the session stayed in sync. Screenshots
             of every window at each stage (flight, target, map) go to .local/release-check/results/colours-<time>/.
  explore    player 1 explores and then player 2 explores the same route on the cadet session (action_tests.py explore:
             by hand through the Asteroid Belt's jump gate into Getsu Fune, then on the autopilot); FAIL on any difference
             between what player 1 got and what player 2 got (explore_diff.py: sector, zone and cluster known, the HUD's
             name, stations known, the legs). Results in .local/release-check/results/explore-<time>/.
  leave      a player leaves from X4's Escape menu while the other plays on (action_tests.py 'leave' on the cadet
             session): player 2 put into another cluster, Escape, the options menu's Exit to main menu; PASS when its X4
             reached the start menu and still runs, wrote no crash line, the HUD's state ended with the module, and player
             1 stayed in sync to the end (every row of the action test's report). 5 Dec: on rc3 the leaver's X4 ended with
             574 after the world's teardown in three runs of three, and no check of this tool saw it. Results in
             .local/release-check/results/leave-<time>/.
  death      the chat's death lines (native_gate_chat.lua M.death_frame) from real deaths on the cadet session: player 2's
             ship is put in Windfall IV with Xenon heavy fighters ahead of it and its hull lowered, then player 1's,
             then player 2's (respawned) in Avarice I as Tides of Avarice's Tide comes (the test op tide at the start);
             PASS when every client applied the same death lines at the same ticks (CHAT_EVENT kind=died) from the same
             facts (CHAT_DEATH: X4's kill method and killer), the lines name the Xenon ships' owner twice and the Tide,
             chat.log holds them, and the session stayed in sync. Screenshots of every window 1.5 s after each line go to
             .local/release-check/results/death-<time>/.
  render     the differential render test (tools/dev/render_parity.py): run A puts player 1's ship at fixed spots and
             poses (open space at a station, inside Sol's asteroid belt, beside a lit carrier, a scripted battle, on foot
             on a pad), run B player 2 at the same spots on the same ticks with player 1 60 km away (the anchor's case),
             run C player 3 (--solo 3 of a three-player session); for each client's own view the screenshots' metrics
             (luminance, contrast, the middle's light and detail), X4's own render statistics per drawn frame (LOD
             picks, draws, field passes, effects tried and culled; gate.render_stats) and the audio level of its
             process; FAIL on every metric of p2-view or p3-view beyond its noise against p1-view. Image pairs go to
             .local/render-parity/results/render-<time>/pairs/.

Every run: windowed clients with disposable profiles (x4ls play), --display/--never-focus/--close-when-over, the
clients below normal priority, lanes and profiles of the caller's lock (--lanes, --first-profile; C:/x4ls-locks rules:
--locks takes them and waits while the user plays). Exit code: 0 every check passed, 1 a check failed, 2 a run did not
work. A scripted run is not a person playing: what a person sees (colours, the cursor) is covered only where a row says
it.
"""
import argparse
import json
import math
import os
import re
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DEV = ROOT / 'tools/dev'
WORK = ROOT / '.local/release-check'
# The sessions this check makes and reuses: one folder per galaxy (X4LS_UNIVERSE, x4ls --universe: a test universe's
# sessions are its own; a save of one galaxy never loads in another, src/lockstep/launcher/universe.py).
SESSIONS = WORK / ('sessions' + (('-' + os.environ['X4LS_UNIVERSE'].strip().lower())
                                 if os.environ.get('X4LS_UNIVERSE', '').strip().lower() not in ('', 'full') else ''))
# Every wait of this tool has a time limit (CI, 30 Nov: a wait for a lock whose owner it could not see hung the Linux job
# for 33 minutes); a wait that runs out stops the run with its reason instead of hanging.
LOCK_WAIT_LIMIT = 12 * 3600        # the PC's slots (C:/x4ls-locks) and another run of the same tree: the queue can be long
CAPTURE_WAIT_LIMIT = 2 * 3600      # another session's capture X4 on the capture profile
RESOURCE_WAIT_LIMIT = 6 * 3600     # free disk space and free memory
RUN_LIMIT = 12 * 3600              # one x4ls play without a timeout of its own
COMMAND_LIMIT = 2 * 3600           # one x4ls command without a timeout of its own (a session made, a clean)
GIT_LIMIT = 600                    # git rev-parse / archive of this checkout
KILL_LIMIT = 60                    # taskkill

# ---------------------------------------------------------------------------------------------------------------------
# Reading client logs. X4 stamps a line with the seconds since its start ("[=ERROR=] 815.93 [X4LAN] ..."); a batch of
# the probe's rows follows its first stamped line unstamped, so a row's time is the last stamp before it.
STAMP = re.compile(r'^\[[^\]]*\]\s+(\d+(?:\.\d+)?)\s')
ROW = re.compile(r'\[X4LAN\] (?:NATIVE_GATE )?([A-Z][A-Z0-9_]+) (.*)$')
FIELD = re.compile(r'([A-Za-z_][\w.]*)=(\S*)')
NUMBER = re.compile(r'^-?\d+(?:\.\d+)?(?:e[-+]?\d+)?$')


def read_lines(path):
    try:
        with open(path, encoding='latin-1') as f:
            for line in f:
                yield line.rstrip('\r\n')
    except OSError:
        return


def rows(path, kinds=None):
    """(stamp seconds, kind, text) of every [X4LAN] row of a client log (kinds: a set to keep)."""
    stamp = None
    for line in read_lines(path):
        m = STAMP.match(line)
        if m:
            stamp = float(m.group(1))
        if '[X4LAN] ' not in line:
            continue
        r = ROW.search(line)
        if r and (kinds is None or r.group(1) in kinds):
            yield stamp, r.group(1), r.group(2)


def fields(text):
    """key=value pairs of a row; a value with slashes also gives key.1, key.2, ... for its numeric parts."""
    out = {}
    for key, value in FIELD.findall(text):
        if key in out:          # the first one counts (a row may repeat a key in a later part)
            continue
        out[key] = value
        if '/' in value:
            for i, part in enumerate(value.split('/')):
                if NUMBER.match(part):
                    out['%s.%d' % (key, i)] = part
    return out


def number(value):
    try:
        return float(value)
    except (TypeError, ValueError):
        return None


# ---------------------------------------------------------------------------------------------------------------------
# Performance. Rows every tick (FRAME_TIMING with native_gate_frame_timing=true), every 60 ticks (PROBE_PROFILE with
# native_gate_probe_profile=true, a mean of 60 ticks) and the status rows every 60 ticks (counters since the start, or
# the last value). Timing fields (name ending in _us) are averaged; counters are turned into a rate per tick.
PERF_SKIP = 600            # ticks after the load that are not measured (boot frames, first loads)
TIMED = ('FRAME_TIMING', 'PROBE_PROFILE')
# Fields that are a value of the moment or a mean already, never a counter (averaged as they are).
LEVEL_FIELDS = re.compile(r'(_us|_ms|_x100|_m|_rad|^per_step|^eff_fps|^fps|^x4_limit|^viewpoints|^workers|^last_gap|^max_gap)$')
# A slower candidate fails the check when it is this much slower than a baseline.
TOLERANCE = 0.10
# The verdict's measures: (name, what it is, higher is slower).
MEASURES = (('tick_us', 'per tick: the simulation thread\'s frame plus the gate\'s pre-step work (FRAME_TIMING sim_us + pre_us)', True),
            ('frame_us', 'per render-only frame: its whole period (FRAME_TIMING rframe_us, RENDER_FRAMES mean period)', True),
            ('shown_us', 'per shown frame: the time between frames on screen, 1 / (ticks per second x frames drawn per tick: the '
                         'step\'s own, the render-only and the midstep frames, RENDER_DISPLAY render_frames)', True),
            ('tps', 'ticks per second at the fixed relay pace (the released_at stamps of the relay)', False),
            ('cpu_us', 'processor time per tick, every thread of the X4 (independent of other programs on the PC)', True))
# The per render-only frame figure decides only when both runs drew at least this many render-only frames in the measured
# window and about as many (within RFRAMES_RATIO): a build that draws a midstep frame in every step (native_gate_render_midstep)
# has few left (27 Nov: 15 to 50 on client 2 and 1,200 on client 1 in a run, against 2,100 and 4,600), and those are the
# ones of the steps that leave room, another sample than the baseline's; the per shown frame figure measures what it shows.
RFRAMES_MIN = 500
RFRAMES_RATIO = 2.0


def perf_profile(log, run_dir=None, skip=PERF_SKIP, end=None):
    """One client's numbers over ticks skip..end: {'ticks', 'tps', 'tick_us', 'frame_us', 'timing': {name: mean},
    'rates': {name: per tick}}. A status field whose values never fall is a counter (its rate per tick; for a time in
    microseconds that is microseconds per tick); any other is a level (its mean). FRAME_TIMING and PROBE_PROFILE
    fields are levels (their sum_ fields counters). X4's own line stamps are game time (paced: 30 per tick second), so
    ticks per second come from the relay's record only."""
    series, ticks_seen = {}, set()
    sim, pre, rframe = [], [], []
    for _, kind, text in rows(log):
        if not text.startswith('tick='):
            continue
        f = fields(text)
        tick = number(f.get('tick'))
        if tick is None or tick < skip or (end is not None and tick > end):
            continue
        ticks_seen.add(tick)
        if kind == 'FRAME_TIMING':
            s, p, r = number(f.get('sim_us')), number(f.get('pre_us')), number(f.get('rframe_us'))
            if s and s > 0:
                sim.append(s)
                pre.append(p or 0)
            if r and r > 0 and number(f.get('rframes')):
                rframe.append(r)
        for key, value in f.items():
            v = number(value)
            if v is not None and key != 'tick':
                series.setdefault((kind, key), []).append((tick, v))
    timing, rates = {}, {}
    for (kind, key), values in series.items():
        name = '%s.%s' % (kind, key)
        level = (kind in TIMED and not key.startswith('sum_')) or LEVEL_FIELDS.search(key) and not key.startswith(('total_', 'sum_'))
        rising = len(values) >= 3 and all(b[1] >= a[1] for a, b in zip(values, values[1:])) and values[-1][1] > values[0][1]
        if rising and not (kind in TIMED and not key.startswith('sum_')):
            (t0, v0), (t1, v1) = values[0], values[-1]
            if t1 > t0:
                rates[name] = (v1 - v0) / (t1 - t0)
        elif level or not rising:
            timing[name] = statistics.fmean(v for _, v in values)
    out = {'log': str(log), 'timing': timing, 'rates': rates, 'samples': len(sim)}
    ticks = sorted(ticks_seen)
    out['ticks'] = (int(ticks[0]), int(ticks[-1])) if ticks else None
    out['tps'] = relay_tps(run_dir, skip, end) if run_dir else None
    out['tick_hz'] = run_tick_hz(run_dir) if run_dir else None
    out['cpu_us'] = cpu_per_tick(run_dir, skip, end) if run_dir else None
    out['other_x4'] = other_x4_seen(run_dir, skip, end) if run_dir else None
    out['tick_us'] = statistics.fmean(sim) + statistics.fmean(pre) if sim else None
    if sim:
        out['sim_p90_us'] = sorted(sim)[int(0.9 * (len(sim) - 1))]
    out['frame_us'] = statistics.fmean(rframe) if rframe else timing.get('RENDER_FRAMES.mean_period_us')
    return shown_figures(out)


def shown_figures(profile):
    """The frames a profile's build shows (also for a profile kept from before these figures): every frame drawn per tick
    (the step's own and RENDER_DISPLAY's render-only and midstep frames), the render-only ones in the measured window, and
    the time between shown frames at the measured tick rate (None where the rows are missing)."""
    rates, ticks, tps = profile.get('rates') or {}, profile.get('ticks'), profile.get('tps')
    shown = rates.get('RENDER_DISPLAY.render_frames')
    if shown is None and 'RENDER_DISPLAY.render_frames' in (profile.get('timing') or {}):
        # the counter never rose in the window (perf_profile then keeps it as a level): no frame besides the step's own
        # (28 Nov, the laptop solo at 24 ticks/s: the midstep skipped as behind in every step, shown 1 frame per tick)
        shown = 0.0
    profile['frames_per_tick'] = 1 + shown if shown is not None else None
    span = (ticks[1] - ticks[0]) if isinstance(ticks, (list, tuple)) and len(ticks) == 2 else 0
    profile['rframes_n'] = rates['RENDER_FRAMES.rframes'] * span if 'RENDER_FRAMES.rframes' in rates and span else None
    profile['shown_us'] = 1e6 / (tps * profile['frames_per_tick']) if tps and profile['frames_per_tick'] else None
    return profile


def run_tick_hz(run_dir):
    """A run's simulation steps per second: its overlay's native_gate_tick_hz with the session defaults applied (30), the
    overlay named by the summary.json x4ls writes; None when unknown."""
    try:
        overlay = json.loads((Path(run_dir) / 'summary.json').read_text(encoding='utf-8')).get('overlay')
        if not overlay:
            return None
        sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import session as launcher_session
        return launcher_session.play_settings(overlay, 1)[1]
    except (OSError, ValueError, KeyError, ImportError):
        return None


def relay_tps(run_dir, skip=PERF_SKIP, end=None):
    """Ticks per second from the relay's record of released permits (native-inputs.jsonl released_at)."""
    path = Path(run_dir) / 'native-inputs.jsonl'
    first = last = None
    try:
        with open(path, encoding='utf-8') as f:
            for line in f:
                m = re.match(r'\{"tick":(\d+),"released_at":([\d.]+)', line)
                if not m:
                    continue
                tick, at = int(m.group(1)), float(m.group(2))
                if tick < skip or (end is not None and tick > end):
                    continue
                if first is None:
                    first = (tick, at)
                last = (tick, at)
    except OSError:
        return None
    if not first or last[0] <= first[0] or last[1] <= first[1]:
        return None
    return (last[0] - first[0]) / (last[1] - first[1])


def slower(base, cand, higher_is_slower=True):
    """How much slower the candidate is (0.12 = 12% slower), None when a value is missing."""
    if not base or not cand:
        return None
    return (cand - base) / base if higher_is_slower else (base - cand) / cand


def differences(base, cand, top=12, floor_us=20.0):
    """The largest differences between two profiles, (times, activity):
    times: microseconds per tick or per frame, from the means of the timing fields (levels) and the rates of the
    cumulative microsecond counters (total_wait_us, load_us, ...), at least floor_us apart, largest first;
    activity: the per-tick rates of the other counters, at least 25% and 0.1 per tick apart, largest change first.
    Each entry: (name, unit, base, cand)."""
    times, activity = [], []
    for name in set(base['timing']) | set(cand['timing']):
        if not name.endswith('_us') or '.max' in name or 'max_' in name:
            continue
        b, c = base['timing'].get(name), cand['timing'].get(name)
        if b is not None and c is not None and abs(c - b) >= floor_us:
            times.append((abs(c - b), name, 'us', b, c))
    for name in set(base['rates']) | set(cand['rates']):
        b, c = base['rates'].get(name, 0.0), cand['rates'].get(name, 0.0)
        if name.endswith('_us') or re.search(r'_us\.\d+$', name):
            if abs(c - b) >= floor_us and 'max' not in name:
                times.append((abs(c - b), name, 'us/tick', b, c))
        elif max(b, c) >= 0.1 and abs(c - b) >= 0.25 * max(b, c):
            activity.append((abs(c - b) / max(b, c), name, '/tick', b, c))
    times.sort(key=lambda e: -e[0])
    activity.sort(key=lambda e: (-e[0], e[1]))
    return [e[1:] for e in times[:top]], [e[1:] for e in activity[:top]]


def perf_verdict(name, base, cand, tolerance=TOLERANCE, judged=None, held=None):
    """Lines and failures of one candidate/baseline pair; judged: the measures this baseline decides (None: all; the others
    are reported as info); held: {measure: why} of the ones a rule's pace condition does not let this baseline decide."""
    lines, failed = [], 0
    for key, what, higher in MEASURES:
        b, c = base.get(key), cand.get(key)
        d = slower(b, c, higher)
        if d is None:
            lines.append('  %-9s n/a   %s: baseline %s, candidate %s' % (key, what, fmt(b), fmt(c)))
            continue
        if held and key in held:
            lines.append('  %-9s info  %s: baseline %s, candidate %s (%+.1f%% slower; %s)' % (key, what, fmt(b), fmt(c), 100 * d, held[key]))
            continue
        if judged is not None and key not in judged:
            lines.append('  %-9s info  %s: baseline %s, candidate %s (%+.1f%% slower; judged against another baseline)' %
                         (key, what, fmt(b), fmt(c), 100 * d))
            continue
        if key == 'frame_us' and not rframes_comparable(base.get('rframes_n'), cand.get('rframes_n')):
            lines.append('  %-9s n/a   %s: baseline %s, candidate %s (%+.1f%%): not comparable, %s and %s render-only frames in the '
                         'window (both at least %d and within %gx needed); the per shown frame figure decides' % (key, what, fmt(b),
                         fmt(c), 100 * d, fmt(base.get('rframes_n')), fmt(cand.get('rframes_n')), RFRAMES_MIN, RFRAMES_RATIO))
            continue
        bad = d > tolerance
        failed += bad
        lines.append('  %-9s %-5s %s: baseline %s, candidate %s (%+.1f%% slower)' % (key, 'FAIL' if bad else 'ok', what, fmt(b), fmt(c), 100 * d))
    times, activity = differences(base, cand)
    lines.append('  where the time differs (baseline -> candidate):')
    for metric, unit, b, c in times:
        lines.append('    %-52s %10s -> %10s %s (%+.0f)' % (metric, fmt(b), fmt(c), unit, c - b))
    lines.append('  what is done more or less often (baseline -> candidate, per tick):')
    for metric, unit, b, c in activity:
        lines.append('    %-52s %10.2f -> %10.2f' % (metric, b, c))
    return lines, failed


def rframes_comparable(base_n, cand_n):
    """Two runs' render-only frame figures measure the same thing: unknown counts (older profiles) count as comparable."""
    if base_n is None or cand_n is None:
        return True
    low, high = min(base_n, cand_n), max(base_n, cand_n)
    return low >= RFRAMES_MIN and high <= RFRAMES_RATIO * low


def frames_fmt(v):
    return '-' if v is None else '%.2f' % v


def fmt(v):
    if v is None:
        return '-'
    return '%.1f' % v if abs(v) < 1000 else '%.0f' % v


def perf_logs(args):
    """perf-logs: two client logs (and their runs), no X4."""
    base = perf_profile(args.base, args.base_run, args.skip, args.end)
    cand = perf_profile(args.cand, args.cand_run, args.skip, args.end)
    print('baseline  %s: ticks %s, %d timed ticks' % (args.base, base['ticks'], base['samples']))
    print('candidate %s: ticks %s, %d timed ticks' % (args.cand, cand['ticks'], cand['samples']))
    lines, failed = perf_verdict('logs', base, cand, args.tolerance)
    print('\n'.join(lines))
    print('perf: %s' % ('FAIL' if failed else 'PASS'))
    return 1 if failed else 0


# ---------------------------------------------------------------------------------------------------------------------
# The slots of this PC (C:/x4ls-locks/PROFILES.txt, as of 25 Nov 17:10): four, one X4 each. x4-a (X4LS_FIRST_PROFILE 4:
# 45855/45856), x4-b (6: 45857/45858), x4-c (0: 45850/45851), x4-d (2: 45853/45854). A two-client run takes a whole pair,
# x4-a + x4-b (index 4) or x4-c + x4-d (index 0), whichever is free, and queues in want-both.txt only when neither is; a
# three-client run takes x4-a, x4-b and x4-c (index 4: 45855..45857). While USER-PLAYING.txt exists the user plays: x4-c and
# x4-d are closed (their profiles sit beside the user's), one --solo X4 at a time, no run of several clients.
LOCKS = Path(os.environ.get('X4LS_LOCKS', 'C:/x4ls-locks'))
# profile.ALL_PROFILES (the same ids, the same order); client K uses index FIRST+K-1 (mod its length).
PROFILE_IDS = (45850, 45851, 45853, 45854, 45855, 45856, 45857, 45858, 45859, 45860, 45861, 45862,
               45863, 45864, 45865, 45866, 45867, 45868, 45869, 45870)
LOCK_INDEX = {'x4-a': 4, 'x4-b': 6, 'x4-c': 0, 'x4-d': 2}
PAIRS = ((('x4-a', 'x4-b'), 4), (('x4-c', 'x4-d'), 0))
THREE = (('x4-a', 'x4-b', 'x4-c'), 4)
CLIENTS_FIRST = 4          # two or three clients on 45855.. (x4-a + x4-b [+ x4-c])


def solo_first_profile(lock, slot):
    """X4LS_FIRST_PROFILE for `x4ls play --solo slot` so that client `slot` takes that lock's first profile."""
    return (LOCK_INDEX[lock] - (slot - 1)) % len(PROFILE_IDS)


def profile_of(first, slot):
    """The profile id client `slot` takes with X4LS_FIRST_PROFILE=first."""
    return PROFILE_IDS[(first + slot - 1) % len(PROFILE_IDS)]


def lock_profiles(locks):
    """The profiles the held locks own (each lock its index and the next)."""
    return {PROFILE_IDS[(LOCK_INDEX[l] + i) % len(PROFILE_IDS)] for l in locks for i in (0, 1)}


USER_PRIORITY = 'PRIORITY (user)'              # PROFILES.txt: the user's priority (the coordinator's notes)
PRIORITY_LIFTED = 'showcase PRIORITY lifted'   # ... and the one phrase that ends it
QUOTED = re.compile(r'"[^"]*"|\u201c[^\u201d]*\u201d')


def unquoted(line):
    """A note without its quoted text ("..."): what it quotes is not what it says."""
    return QUOTED.sub('', line)


class Locks:
    """mkdir/owner.txt/rmdir of the slots this run needs; waits its turn. want: 'one', 'two' or 'three'.
    first_profile() is X4LS_FIRST_PROFILE of the clients of what it holds."""

    def __init__(self, name, what, root=None, log=print, poll=3, slots=None, beside_user=False, pause=None, skip_queue=False,
                 during_priority=False):
        self.name, self.what, self.root, self.log, self.poll = name, what, Path(root or LOCKS), log, poll
        self.pause = Path(pause) if pause else None      # the runner's: WORK/PAUSE
        self.skip_queue = skip_queue          # a short solo (a session capture) the coordinator let past the queued pairs
        self.beside_user = beside_user        # one --solo X4 beside the user's game (only when the user allows it)
        self.during_priority = during_priority   # a run the showcase asked for: it may start under the user's PRIORITY
        self.held, self.queued, self.index = [], False, None
        self.slots = set(slots) if slots else set(LOCK_INDEX)        # the slots this run may take
        self.three = THREE                    # the slots of a three-client run and its first profile's index

    def user_playing(self):
        return (self.root / 'USER-PLAYING.txt').exists()

    def showcase_priority(self):
        """The note of PROFILES.txt that holds every start now, else None (the coordinator's rules, 29 Nov):
        - a note with 'PRIORITY (user)' holds until a later one says "showcase PRIORITY lifted", that exact phrase
          (a "NOT lifted", or another rule LIFTED, ends nothing: 01:40's delete rule); a run the showcase asked for
          (--during-priority) may start under it;
        - the latest UPDATE note about the showcase holds while it says PRIORITY and not DONE (its one-turn takes),
          for every run.
        Quoted text counts for neither: a PRIORITY note that quotes the DONE words or the lift phrase ends nothing."""
        try:
            text = (self.root / 'PROFILES.txt').read_text(encoding='utf-8', errors='replace')
        except OSError:
            return None
        lines = [l.strip() for l in text.splitlines() if l.strip()]
        held = None
        for line in lines:
            plain = unquoted(line)
            if PRIORITY_LIFTED in plain:
                held = None
            elif USER_PRIORITY in plain:
                held = line
        if held and not self.during_priority:
            return held
        notes = [l for l in lines if l.startswith('UPDATE') and 'showcase' in unquoted(l).lower() and USER_PRIORITY not in unquoted(l)]
        last = notes[-1] if notes else ''
        plain = unquoted(last)
        return last if 'PRIORITY' in plain and 'DONE' not in plain and PRIORITY_LIFTED not in plain else None

    def queue(self):
        try:
            return [l.strip() for l in (self.root / 'want-both.txt').read_text(encoding='utf-8').splitlines() if l.strip()]
        except OSError:
            return []

    def take(self, lock):
        try:
            (self.root / lock).mkdir()
        except FileExistsError:
            return False
        (self.root / lock / 'owner.txt').write_text('%s (%s) %s%s' % (self.name, self.what, time.strftime('%Y-%m-%d %H:%M:%S'), chr(10)),
                                                     encoding='utf-8')
        self.held.append(lock)
        return True

    def take_all(self, locks):
        if any((self.root / l).exists() for l in locks):
            return False
        if all(self.take(l) for l in locks):
            return True
        self.release()
        return False

    def try_acquire(self, want):
        """One attempt: (locks or None, why not). A PAUSE file in this checkout's .local/release-check holds every new
        run of it (the one in progress goes on): the coordinator gives the slots to another agent's runs for a while."""
        if self.pause and self.pause.exists():
            self.keep_place(want)             # a waiting pair run keeps its line (27 Nov: unqueue lost its place)
            self.step_aside(want)             # while paused it is not its turn: the next line goes first meanwhile
            return None, 'paused (%s exists): no new run until it is removed' % self.pause
        self.back_to_the_head()               # the pause lifted: the place it had when the pause came
        recording = sorted(self.root.glob('*-RECORDING.txt'))
        if recording:                         # a video is being recorded: the PC must stay smooth, no X4 starts
            self.keep_place(want)             # a waiting pair run keeps its place in the queue (it lost it before)
            return None, 'recording (%s): no X4 starts until the file is gone' % recording[0].name
        note = self.showcase_priority()
        if note:                              # PROFILES.txt: the latest showcase note holds every start until it says DONE
            self.keep_place(want)
            return None, 'showcase priority (%s): no X4 starts until a DONE note' % note[:60]
        playing = self.user_playing()
        if playing and (not self.beside_user or want == 'three'):
            self.keep_place(want)
            return None, 'the user is playing (USER-PLAYING.txt): no X4 starts until the file is gone'
        if want == 'one':
            queue = self.queue()
            if queue and queue[0] != self.name and not self.skip_queue:
                return None, 'a two-client run is queued (%s)' % queue[0]
            for lock in ('x4-b', 'x4-a') + (() if playing else ('x4-d', 'x4-c')):
                if lock in self.slots and self.take(lock):
                    self.index = LOCK_INDEX[lock]
                    return list(self.held), ''
            return None, 'every slot is taken'
        # beside the user's game (--beside-user, when the coordinator opens them): x4-a + x4-b only; x4-c and x4-d sit
        # beside the user's profiles
        options = [o for o in (PAIRS if want == 'two' else (self.three,)) if set(o[0]) <= self.slots and
                   not (playing and set(o[0]) & {'x4-c', 'x4-d'})]
        if not options:
            return None, 'no %s-client set within the allowed slots %s' % (want, ','.join(sorted(self.slots)))
        queue = self.queue()
        if not queue or queue[0] == self.name:
            for locks, index in options:
                if self.take_all(locks):
                    self.index = index
                    self.unqueue()            # the line is for waiting (PROFILES.txt): holding the slots, it goes
                    return list(self.held), ''
        if self.name not in queue:
            with open(self.root / 'want-both.txt', 'a', encoding='utf-8') as f:
                f.write(self.name + chr(10))
            self.queued = True
        return None, 'waiting for %s (queue: %s)' % (' or '.join('+'.join(l) for l, _ in options), ', '.join(self.queue()[:3]))

    def keep_place(self, want):
        """While a recording or the user's game holds every start, a pair run that was already waiting keeps its line
        in want-both.txt (its place in the order); a run that was not queued yet is not added (one-slot runs never
        queue)."""
        if want == 'one' or self.skip_queue:
            return
        if self.queued and self.name not in self.queue():
            with open(self.root / 'want-both.txt', 'a', encoding='utf-8') as f:
                f.write(self.name + chr(10))

    def step_aside(self, want):
        """A paused pair run whose line is first in want-both.txt moves it right behind the next line: the slots go to
        the next run meanwhile (what PAUSE is for), and this run's line stays at the head of the rest, so it goes next
        once the pause is lifted (27 Nov: removing the line put the run at the end of the queue)."""
        if want == 'one' or self.skip_queue:
            return
        queue = self.queue()
        if len(queue) > 1 and queue[0] == self.name:
            rest = [l for l in queue[1:] if l != self.name]
            (self.root / 'want-both.txt').write_text(chr(10).join(rest[:1] + [self.name] + rest[1:]) + chr(10), encoding='utf-8')
            self.stepped_aside = True

    def back_to_the_head(self):
        """After a pause in which this run stepped aside: its line first again (the place it had when the pause came)."""
        if not getattr(self, 'stepped_aside', False):
            return
        self.stepped_aside = False
        queue = self.queue()
        if self.name in queue and queue[0] != self.name:
            rest = [l for l in queue if l != self.name]
            (self.root / 'want-both.txt').write_text(chr(10).join([self.name] + rest) + chr(10), encoding='utf-8')

    def acquire(self, want, deadline=None):
        """The locks for `want`, waiting (polling) until they are free and it is this run's turn (at most until `deadline`,
        by default LOCK_WAIT_LIMIT from now: TimeoutError)."""
        said = None
        deadline = deadline or time.time() + LOCK_WAIT_LIMIT
        while True:
            held, why = self.try_acquire(want)
            if held:
                return held
            if time.time() > deadline:
                raise TimeoutError('no slot in time: ' + why)
            if why != said:
                self.log('locks: ' + why)
                said = why
            time.sleep(self.poll)

    def release(self):
        for lock in self.held:
            try:
                (self.root / lock / 'owner.txt').unlink()
            except OSError:
                pass
            try:
                (self.root / lock).rmdir()
            except OSError:
                pass
        self.held = []

    def unqueue(self):
        """This run's line out of want-both.txt (the file removed when it is empty)."""
        if self.queued or self.name in self.queue():
            rest = [l for l in self.queue() if l != self.name]
            path = self.root / 'want-both.txt'
            if rest:
                path.write_text(chr(10).join(rest) + chr(10), encoding='utf-8')
            else:
                path.unlink(missing_ok=True)
        self.queued = False

    def done(self):
        """Every lock back and this run's line out of the queue."""
        self.release()
        self.unqueue()


# ---------------------------------------------------------------------------------------------------------------------
# Checkouts: the candidate runs from this checkout; a baseline DLL@COMMIT from that commit's own tree (git archive into
# .local/release-check/repos/<commit>), so its launcher, overlay builder, probe and defaults are its release's.
def parse_dll(spec):
    """'PATH' or 'PATH@COMMIT' -> (Path, commit or None)."""
    text = str(spec)
    path, sep, commit = text.rpartition('@')
    if sep and re.fullmatch(r'[0-9a-f]{7,40}', commit):
        return Path(path), commit
    return Path(text), None


CORE = 'tools/dev/native_gate_ui_replay_core.lua'
OPS_START = '-- Release check ops (tools/dev/release_check.py'
OPS_HOOK = ("  elseif X4LAN_RELEASE_CHECK and X4LAN_RELEASE_CHECK.SCRIPT_OPS[op] then call=X4LAN_RELEASE_CHECK.script_call(e,tools)"
            "   -- tools/dev/release_check.py's ops")
OLD_TAIL = ("  else error('unknown ui replay script op '..tostring(op)) end\n"
            "  by[at]=by[at] or {};by[at][#by[at]+1]={op=op,call=call,scoped=K.SCOPED[op] or nil,canonical=K.CANONICAL[op] or nil}")
NEW_TAIL = ("  else error('unknown ui replay script op '..tostring(op)) end\n"
            "  by[at]=by[at] or {};by[at][#by[at]+1]={op=op,call=call,scoped=K.SCOPED[op] or (X4LAN_RELEASE_CHECK and "
            "X4LAN_RELEASE_CHECK.SCOPED[op]) or nil,canonical=K.CANONICAL[op] or nil}")


def ops_block(text):
    """The release check ops of a replay core's text (from the dashed line before their comment to the end), or None."""
    lines = text.split('\n')
    for i, line in enumerate(lines):
        if line.startswith(OPS_START):
            return '\n'.join(lines[max(i - 1, 0):])
    return None


def graft_ops(tree, log=print):
    """This checkout's release check ops (rc_look, rc_drive, ...) in another release's replay core: its block replaced
    by this one's, or the dispatch hook and the block added to an older core without them. The rest of that core stays
    the release's own; the ops are the check's harness, so every release is driven by the same one. True when the
    tree's core now holds this checkout's ops."""
    core = Path(tree) / CORE
    if Path(tree).resolve() == ROOT.resolve():
        return True
    if not core.exists():
        return False
    mine = ops_block((ROOT / CORE).read_text(encoding='utf-8').replace('\r\n', '\n'))
    raw = core.read_bytes().decode('utf-8')
    nl = '\r\n' if '\r\n' in raw else '\n'
    text = raw.replace('\r\n', '\n')
    theirs = ops_block(text)
    if mine is None or theirs == mine:
        return mine is not None
    if theirs is not None:
        text = text[:len(text) - len(theirs)] + mine
    elif text.count(OLD_TAIL) == 1:
        text = text.replace(OLD_TAIL, OPS_HOOK + '\n' + NEW_TAIL).rstrip('\n') + '\n' + mine
    else:
        log('%s: no place for the release check ops (left as it is)' % core)
        return False
    part = core.with_name(core.name + '.part')       # whole or not at all (live: a full disk left the core empty)
    part.write_bytes(text.replace('\n', nl).encode('utf-8'))
    os.replace(part, core)
    log('%s: the release check ops of this checkout grafted in' % core)
    return True


def checkout(commit, work=None, log=print):
    """The tree of a commit (ROOT for None), with this checkout's release check ops (graft_ops)."""
    if not commit:
        return ROOT
    full = subprocess.run(['git', '-C', str(ROOT), 'rev-parse', commit], capture_output=True, text=True, check=True,
                          timeout=GIT_LIMIT).stdout.strip()
    out = Path(work or WORK) / 'repos' / full[:12]
    if (out / '.release-check-complete').exists():
        graft_ops(out, log)
        return out
    import io
    import tarfile
    data = subprocess.run(['git', '-C', str(ROOT), 'archive', '--format=tar', full], capture_output=True, check=True,
                          timeout=GIT_LIMIT).stdout
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True, exist_ok=True)
    with tarfile.open(fileobj=io.BytesIO(data)) as tar:
        if hasattr(tarfile, 'data_filter'):
            tar.extractall(out, filter='data')
        else:
            tar.extractall(out)
    (out / '.release-check-complete').write_text(full, encoding='utf-8')
    log('checkout %s: %s' % (full[:12], out))
    graft_ops(out, log)
    return out


# ---------------------------------------------------------------------------------------------------------------------
# Sessions and runs, through the launcher of the checkout under test.
CADET = 'x4ep1_gamestart_terran1'


def launcher(repo, *args):
    """An x4ls command; X4LS_RELCHECK_GAME=<X4 folder> plays on that install instead of Steam's (a pinned build)."""
    game = os.environ.get('X4LS_RELCHECK_GAME')
    extra = ['--game', game] if game and args and args[0] in ('play', 'new-session') else []
    return [sys.executable, str(Path(repo) / 'tools/x4ls.py'), *map(str, args), *extra]


def run_logged(cmd, cwd, log_path, env=None, timeout=None):
    """A command with its output in log_path; its return code (124: over its time, by default COMMAND_LIMIT)."""
    timeout = timeout or COMMAND_LIMIT
    Path(log_path).parent.mkdir(parents=True, exist_ok=True)
    with open(log_path, 'w', encoding='utf-8') as out:
        out.write('$ ' + ' '.join(map(str, cmd)) + '\n')
        out.flush()
        try:
            return subprocess.run(list(map(str, cmd)), cwd=cwd, env=env, stdout=out, stderr=subprocess.STDOUT, timeout=timeout).returncode
        except subprocess.TimeoutExpired:
            return 124


def lua(value):
    """A Lua literal of a plan (lists, numbers, strings)."""
    if isinstance(value, (list, tuple)):
        return '{' + ','.join(lua(v) for v in value) + '}'
    if isinstance(value, bool):
        return 'true' if value else 'false'
    if value is None:
        return 'nil'
    if isinstance(value, str):
        return "'" + value.replace('\\', '\\\\').replace("'", "\\'") + "'"
    return repr(value)


def continue_session(repo, dll, save, out, minutes, sets=(), session=None, recipe=None, env=None):
    """x4ls continue (no X4): a session of `save` with this DLL; (overlay, snapshot). A folder made before is used again."""
    out = Path(out)
    if (out / 'overlay').exists() and (out / 'session-save.xml.gz').exists():
        return out / 'overlay', out / 'session-save.xml.gz'
    if out.exists():
        shutil.rmtree(out)
    cmd = launcher(repo, 'continue', '--save', save, '--gate-dll', dll, '--out', out, '--minutes', minutes, '--save-every', 0)
    if session:
        cmd += ['--session', session]
    if recipe:
        cmd += ['--overlay', recipe]
    for item in sets:
        cmd += ['--set', item]
    code = run_logged(cmd, repo, str(out) + '.log', env)
    if code or not (out / 'overlay').exists():
        raise RuntimeError('x4ls continue failed (%d): %s.log' % (code, out))
    return out / 'overlay', out / 'session-save.xml.gz'


def fresh_session(repo, dll, players, out, minutes, display=None, lanes=None, env=None, base_start=None, mode='coop', omit=(), starts=()):
    """x4ls new-session (one capture X4 on the capture profile): every player on the Terran cadet start with its own
    story copy (players 2..N: --start K=terran1 --omit K=world --story K). Made once per checkout and player count.
    base_start: another session start instead, every slot in its own ship beside slot 1 and no story (as a hosted game's
    session); mode: 'factions' for own companies."""
    out = Path(out)
    if (out / 'session.json').exists():
        return out
    if out.exists():
        shutil.rmtree(out)
    cmd = launcher(repo, 'new-session', '--base-start', base_start or CADET, '--players', players, '--mode', mode, '--gate-dll', dll,
                   '--out', out, '--minutes', minutes, '--no-focus')
    if base_start and mode == 'factions':
        for k in range(2, players + 1):
            cmd += ['--omit', '%d=%s' % (k, ','.join(omit or ()))] if omit else []
    for start in starts or ():             # K=GAMESTART: slot K's own start (x4ls starts: player-start=yes)
        cmd += ['--start', start]
    if not base_start:
        for k in range(2, players + 1):
            cmd += ['--start', '%d=%s' % (k, CADET), '--omit', '%d=world' % k]
        if players > 1:
            cmd += ['--story', ','.join(str(k) for k in range(2, players + 1))]
    if display:
        cmd += ['--display', display]
    if lanes:
        cmd += ['--lanes', lanes]
    # X4LS_BESIDE: other sessions' X4 run on this PC (their own profiles); the capture has its own profile and view. The
    # capture profile is one per PC: wait for any other capture (an X4 started on it), and hold capture-45841 meanwhile.
    gate = LOCKS / ('capture-%d' % CAPTURE_PROFILE)
    take_capture_gate(gate)
    try:
        (gate / 'owner.txt').write_text('%s (x4ls new-session capture) %s%s' % (ROOT.name, time.strftime('%Y-%m-%d %H:%M:%S'), chr(10)), encoding='utf-8')
        code = run_logged(cmd, repo, str(out) + '.log', env or dict(os.environ, X4LS_BESIDE='1'), timeout=1800)
    finally:
        shutil.rmtree(gate, ignore_errors=True)
    if code or not (out / 'session.json').exists():
        raise RuntimeError('x4ls new-session failed (%d): %s.log' % (code, out))
    return out


CAPTURE_PROFILE = 45841       # src/lockstep/launcher/profile.py: every capture of this PC


def hosted_session(folder, players):
    """satellite --hosted: a made session folder (session.json, session-save.xml.gz), e.g. the one a hosted game of the
    cadet start keeps (<kit>/sessions/host-x4ep1_gamestart_terran1-<N>p-coop-<dll>-n). It must be a session of the cadet
    start for these players in which every player 2..N plays the cadet story as its own copy (as fresh_session's)."""
    folder = Path(folder)
    try:
        data = json.loads((folder / 'session.json').read_text(encoding='utf-8'))
    except (OSError, ValueError) as error:
        raise SystemExit('--hosted %s: no session.json (%s)' % (folder, error))
    if data.get('base_start') != CADET or data.get('players') != players:
        raise SystemExit('--hosted %s: a session of %s for %s players, not of %s for %d'
                         % (folder, data.get('base_start'), data.get('players'), CADET, players))
    slots = data.get('slots') or {}
    missing = [k for k in range(2, players + 1) if not (slots.get(str(k)) or {}).get('plots')]
    if missing:
        raise SystemExit('--hosted %s: players %s have no cadet story of their own (a session made before 26 Nov?)'
                         % (folder, ', '.join(map(str, missing))))
    if not (folder / 'session-save.xml.gz').is_file():
        raise SystemExit('--hosted %s: no session-save.xml.gz' % folder)
    return folder


def take_capture_gate(gate, limit=None, poll=10):
    """The capture profile's lock (the folder `gate`), once no other capture X4 runs; waits up to `limit` seconds
    (CAPTURE_WAIT_LIMIT), then refuses (RuntimeError)."""
    limit = CAPTURE_WAIT_LIMIT if limit is None else limit
    started = time.time()
    while True:
        if not captures_running():
            try:
                Path(gate).mkdir()
                return
            except FileExistsError:
                pass
        if time.time() - started >= limit:
            raise RuntimeError('refused: the capture profile stayed busy for %d s (%s)' % (limit, gate))
        time.sleep(poll)


def pid_alive(pid):
    """Whether a process of that pid runs: psutil when it is installed, else the system's own test (a pid that exited
    and was reaped is gone on every system)."""
    try:
        import psutil
    except ImportError:
        psutil = None
    if psutil is not None:
        return psutil.pid_exists(pid)
    if os.name == 'nt':
        import ctypes
        kernel32 = ctypes.WinDLL('kernel32')                  # its own prototypes (a handle is pointer-sized)
        kernel32.OpenProcess.restype = ctypes.c_void_p
        kernel32.GetExitCodeProcess.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_ulong)]
        kernel32.CloseHandle.argtypes = [ctypes.c_void_p]
        handle = kernel32.OpenProcess(0x1000, False, pid)     # PROCESS_QUERY_LIMITED_INFORMATION
        if not handle:
            return False
        code = ctypes.c_ulong()
        try:
            return bool(kernel32.GetExitCodeProcess(handle, ctypes.byref(code))) and code.value == 259   # STILL_ACTIVE
        finally:
            kernel32.CloseHandle(handle)
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def captures_running():
    """The X4 processes started on the capture profile (another session's capture)."""
    try:
        import psutil
    except ImportError:
        return []
    out = []
    for proc in psutil.process_iter(['name', 'cmdline']):
        try:
            if (proc.info['name'] or '').lower() == 'x4.exe' and str(CAPTURE_PROFILE) in ' '.join(proc.info['cmdline'] or []):
                out.append(proc.pid)
        except (psutil.Error, TypeError):
            pass
    return out


def session_overlay(repo, session_dir, dll, out, players, minutes, sets=(), env=None, mode='coop'):
    """A play overlay of a made session with more settings (build_play_overlay.py --session; no X4). Made again each
    time (the builder freezes an overlay with its .base beside it)."""
    out = Path(out)
    for old in (out, Path(str(out) + '.base')):
        if old.exists():
            shutil.rmtree(old)
    cmd = [sys.executable, Path(repo) / 'tools/build_play_overlay.py', '--snapshot', Path(session_dir) / 'session-save.xml.gz',
           '--gate-dll', dll, '--out', out, '--players', players, '--mode', mode, '--minutes', minutes, '--save-every', 0,
           '--session', Path(session_dir) / 'session.json']
    for item in sets:
        cmd += ['--set', item]
    code = run_logged(cmd, repo, str(out) + '.log', env)
    if code or not out.exists():
        raise RuntimeError('build_play_overlay failed (%d): %s.log' % (code, out))
    return out


NORMAL_CLIENTS = False   # --clients-normal: a recorded showcase take's clients keep normal priority (that run only)


def below_normal(pids):
    """Windows: the test clients below normal priority (a person's work on this PC comes first); not for a recorded
    showcase take (--clients-normal: at below normal two X4 drew about 21 pictures a second in its takes)."""
    if os.name != 'nt' or NORMAL_CLIENTS:
        return
    import ctypes
    kernel = ctypes.WinDLL('kernel32')
    kernel.OpenProcess.restype = ctypes.c_void_p
    for pid in pids:
        handle = kernel.OpenProcess(0x0200, False, int(pid))
        if handle:
            kernel.SetPriorityClass(ctypes.c_void_p(handle), 0x4000)
            kernel.CloseHandle(ctypes.c_void_p(handle))


class Lane:
    """Where this run's X4 go: lanes folder, monitor, window size."""

    def __init__(self, lanes=None, display=3, size='960x540'):
        self.lanes, self.display, self.size = lanes, display, size


BUSY = 'X4 is running; close it first'   # x4ls play beside an X4 that is no launcher client (another session's capture)


class TreeLock:
    """One run at a time per checked-out tree: its launcher keeps one session state (.local/x4ls/session.json), and a
    second x4ls play from the same tree stops the first run's session (26 Nov: a perf run's X4 exited with code 15
    when a satellite run of the same tree started). A run of the tree waits for the other's end; a lock whose process is
    gone is taken over."""

    def __init__(self, repo, log=print, poll=10, limit=None):
        self.path = WORK / 'tree-locks' / Path(repo).resolve().name
        self.log, self.poll, self.held = log, poll, False
        self.limit = LOCK_WAIT_LIMIT if limit is None else limit

    def owner_alive(self):
        try:
            pid = int((self.path / 'pid').read_text(encoding='utf-8').strip())
        except (OSError, ValueError):
            return False
        return pid != os.getpid() and pid_alive(pid)

    def __enter__(self):
        said = False
        started = time.time()
        self.path.parent.mkdir(parents=True, exist_ok=True)
        while True:
            try:
                self.path.mkdir()
                (self.path / 'pid').write_text(str(os.getpid()), encoding='utf-8')
                self.held = True
                return self
            except FileExistsError:
                if not self.owner_alive():
                    shutil.rmtree(self.path, ignore_errors=True)
                    continue
            if time.time() - started >= self.limit:
                raise RuntimeError('refused: another run of the tree %s went on for %d s' % (self.path.name, self.limit))
            if not said:
                self.log('%s: another run of this tree is going: this one waits for its end' % self.path.name)
                said = True
            time.sleep(self.poll)

    def __exit__(self, *exc):
        if self.held:
            shutil.rmtree(self.path, ignore_errors=True)
            self.held = False
        return False


def play(repo, overlay, snapshot, lane, name, first_profile, clients=None, solo=None, log=print, timeout=None, allowed=None,
         busy_wait=1800, until=None):
    """x4ls play until the session is over (--close-when-over); the run folder (the checkout's .local/runs/<time>). While
    another X4 that is no launcher client runs (a capture), x4ls refuses to start: it is asked again for up to busy_wait s."""
    with TreeLock(repo, log):
        return play_busy(repo, overlay, snapshot, lane, name, first_profile, clients, solo, log, timeout, allowed, busy_wait, until)


def play_busy(repo, overlay, snapshot, lane, name, first_profile, clients, solo, log, timeout, allowed, busy_wait, until):
    waited = 0
    while True:
        try:
            return play_once(repo, overlay, snapshot, lane, name, first_profile, clients, solo, log, timeout, allowed, until)
        except RuntimeError as error:
            host_log = WORK / 'logs' / (name + '.log')
            text = host_log.read_text(encoding='utf-8', errors='replace') if host_log.exists() else ''
            if BUSY not in text or waited >= busy_wait or 'refused: profiles' in str(error):
                raise
            if not waited:
                log('%s: another X4 that is no launcher client runs (a capture); waiting' % name)
            time.sleep(30)
            waited += 30


def live_logs(first_profile, slots):
    """{slot: the client log X4 writes in its profile while it runs}."""
    sys.path.insert(0, str(ROOT / 'src'))
    from lockstep.launcher import profile as launcher_profile
    return {k: launcher_profile.documents() / str(profile_of(first_profile, k)) / ('x4ls-c%d.log' % k) for k in slots}


def names_folder(text, folder):
    """text (any case, either separator) names folder as a whole path component: the folder followed by a separator, a
    quote, white space or the end (laptop_run.names_folder's rule): C:/x4ls-lanes is never named by C:/x4ls-lanes-x4-a."""
    want = str(folder or '').replace('/', '\\').rstrip('\\').lower()
    text = str(text or '').replace('/', '\\').lower()
    if not want:
        return False
    at = text.find(want)
    while at >= 0:
        end = at + len(want)
        if end == len(text) or text[end] in '\\"\'' or text[end].isspace():
            return True
        at = text.find(want, at + 1)
    return False


def end_own(pid, launcher, tree=True):
    """A client X4 of the launcher this tool started (its pid from the launcher's log) ended, with its own children
    when tree: only while it still descends from that launcher (proctree: never taskkill /T, whose tree also held
    unrelated programs whose dead parent had that PID; a reused pid is another program's, 9 Dec)."""
    if str(ROOT / 'src') not in sys.path:
        sys.path.insert(0, str(ROOT / 'src'))
    from lockstep.launcher import proctree
    table = proctree.snapshot()
    if proctree.owned(table, pid, under=launcher) is not None:
        return []
    if not tree:
        proctree.end(pid)
        return [pid]
    return proctree.kill(pid, under=launcher, table=table)


def clear_stale_state(repo, log=print):
    """A launcher state file a killed run left in that checkout (x4ls play then refuses: 'a previous session is still
    recorded'): removed with its views when none of its processes runs any more; True when the checkout is free."""
    state = Path(repo) / '.local/x4ls/session.json'
    if not state.exists():
        return True
    try:
        import psutil
        data = json.loads(state.read_text(encoding='utf-8'))
    except (ImportError, OSError, ValueError):
        return False
    # A run whose launcher still runs is live, not stale: nothing of it is touched (5 Dec, friendsaves p4a: a test of this
    # tool called play() on the checkout itself while a plain x4ls play of that checkout ran; this function stopped that
    # session's X4, both exited with code 15 at once). The launcher records its pid ('launcher', session.py and the lobbies).
    launcher = data.get('launcher')
    if launcher and psutil.pid_exists(int(launcher)):
        log('%s: its launcher (pid %s) still runs: a live session, left alone' % (state, launcher))
        return False
    # a relay or X4 of that run still going after its launcher was stopped: this checkout's own (its path or the run's
    # views in the command line, each a whole path component), so it is stopped; any other process with a recorded pid
    # (the pid used again since) keeps the state
    live = []
    ours = [str(Path(repo))] + [str(Path(v)) for v in data.get('views') or []]
    for pid in list(data.get('pids') or []) + [data.get('relay_pid')]:
        if pid and psutil.pid_exists(int(pid)):
            try:
                proc = psutil.Process(int(pid))
                text = ' '.join(proc.cmdline()) + ' ' + (proc.exe() or '')
            except (psutil.Error, OSError):
                continue
            if not any(names_folder(text, o) for o in ours):
                return False
            live.append(proc)
    for proc in live:
        log('%s: a process of the stopped run still ran (pid %d): stopped' % (state, proc.pid))
        try:
            proc.kill()
            proc.wait(10)
        except (psutil.Error, OSError):
            return False
    for view in data.get('views') or []:
        view = Path(view)
        if not view.exists():
            continue
        if not any(view.iterdir()):
            view.rmdir()
            continue
        sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import game as launcher_game      # removes a view without entering its junctions
        try:
            launcher_game.remove_view(view)
        except SystemExit as refused:
            log('%s: %s' % (view, refused))
            return False
    state.unlink()
    log('%s: the state of a stopped run was removed' % state)
    return True


def suites_in(repo):
    """The Python test processes that run from that tree (a unittest/pytest command whose working folder or command
    line is the tree): its launcher tests stop the session recorded in the tree's .local/x4ls/session.json, and a live
    session's X4 then all exit with code 15 at once (25 Nov)."""
    try:
        import psutil
    except ImportError:
        return []
    tree = str(Path(repo).resolve()).lower()
    out = []
    mine = {os.getpid()}                  # this process and its parents (a test of this tool runs as a suite itself)
    try:
        mine |= {p.pid for p in psutil.Process().parents()}
    except psutil.Error:
        pass
    for proc in psutil.process_iter(['pid', 'name', 'cmdline']):
        if proc.info['pid'] in mine:
            continue
        try:
            cmd = ' '.join(proc.info.get('cmdline') or [])
            if 'python' not in (proc.info.get('name') or '').lower() or not re.search(r'\bunittest\b|\bpytest\b', cmd):
                continue
            cwd = (proc.cwd() or '').lower()
        except (psutil.Error, OSError):
            continue
        if cwd == tree or cwd.startswith(tree + os.sep) or names_folder(cmd, tree):   # a whole component: not X4-Multiplayer-a2
            out.append(proc.info['pid'])
    return out


def wait_for_suites(repo, log=print, limit=1800, poll=15):
    """No run starts while a test suite runs from its tree; waits for it (up to `limit` seconds, then refuses)."""
    started = time.time()
    said = False
    while True:
        pids = suites_in(repo)
        if not pids:
            return
        if time.time() - started > limit:
            raise RuntimeError('refused: a test suite runs from %s (pid %s); its launcher tests would stop the session' %
                               (repo, ','.join(map(str, pids))))
        if not said:
            log('%s: a test suite runs from this tree (pid %s): the run waits for it' % (repo, ','.join(map(str, pids))))
            said = True
        time.sleep(poll)


def game_args(env=None):
    """x4ls play's --game from X4LS_PLAY_GAME (another 9.00 install: 2 Dec, the pinned C:/x4-900-pinned after Steam's
    update of the installed X4), else none (the launcher finds Steam's)."""
    game = (os.environ if env is None else env).get('X4LS_PLAY_GAME')
    return ['--game', game] if game else []


def play_once(repo, overlay, snapshot, lane, name, first_profile, clients=None, solo=None, log=print, timeout=None, allowed=None,
              until=None):
    """One x4ls play (see play). until(logs) -> True ends the run early (the check has its rows): its X4 are closed, and the
    launcher collects the logs as at the session's end; so does the timeout."""
    repo = Path(repo)
    timeout = timeout or RUN_LIMIT        # a run never waits for ever (its X4 are closed at the limit)
    # a refused run touches nothing: the profiles first, before the tree's state (5 Dec: the test of this refusal ran on the
    # checkout itself and clear_stale_state stopped the live session recorded there)
    used = [profile_of(first_profile, k) for k in ([solo] if solo else range(1, clients + 1))]
    held = set(allowed) if allowed else {45855, 45856, 45857, 45858}
    if any(p not in held for p in used):
        raise RuntimeError('refused: profiles %s, outside the held slots %s' % (used, sorted(held)))
    wait_for_suites(repo, log)            # a suite from this tree would stop the session (code 15)
    clear_stale_state(repo, log)
    runs = repo / '.local/runs'
    before = set(runs.glob('2*')) if runs.exists() else set()
    cmd = launcher(repo, 'play', '--overlay', overlay, '--snapshot', snapshot, '--close-when-over', '--never-focus', '--size', lane.size)
    cmd += ['--solo', solo] if solo else ['--clients', clients]
    if lane.display:
        cmd += ['--display', lane.display]
    if lane.lanes:
        cmd += ['--lanes', lane.lanes]
    cmd += game_args()
    host_log = WORK / 'logs' / (name + '.log')
    host_log.parent.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, X4LS_FIRST_PROFILE=str(first_profile), X4LS_FOCUS_HOLD=str(FOCUS_HOLD))
    FOCUS_HOLD.unlink(missing_ok=True)   # (a hold left by a stopped run)
    if allowed:                       # its slots are held (C:/x4ls-locks): other X4 on other slots are no reason to refuse
        env['X4LS_BESIDE'] = '1'
    log('%s: %s, profiles %s' % (name, 'solo %d' % solo if solo else '%d clients' % clients, ','.join(map(str, used))))
    with open(host_log, 'w', encoding='utf-8') as out:
        out.write('$ ' + ' '.join(map(str, cmd)) + '\n')
        out.flush()
        host = subprocess.Popen(list(map(str, cmd)), cwd=repo, env=env, stdout=out, stderr=subprocess.STDOUT)
        started, lowered, run_dir, cpu, closing = time.time(), set(), None, None, None
        slots = [solo] if solo else list(range(1, clients + 1))
        try:
            while host.poll() is None:
                time.sleep(5)
                pids = set(re.findall(r'client \d+: pid (\d+)', host_log.read_text(encoding='utf-8', errors='replace'))) - lowered
                if pids:
                    below_normal(pids)
                    lowered |= pids
                if run_dir is None and runs.exists():
                    fresh = sorted(set(runs.glob('2*')) - before)
                    run_dir = fresh[-1] if fresh else None
                if run_dir is not None and lowered:
                    cpu = cpu or open(Path(run_dir) / 'release-check-cpu.jsonl', 'a', encoding='utf-8')
                    sample_cpu(cpu, run_dir, lowered)
                if closing is None:
                    why = 'over its time (%d s)' % timeout if timeout and time.time() - started > timeout else None
                    if why is None and until and lowered:
                        try:
                            why = until(live_logs(first_profile, slots), host_log) or None
                        except OSError:
                            why = None
                    if why:
                        log('%s: %s: closing its X4' % (name, why if isinstance(why, str) else 'done'))
                        closing = time.time()
                        for pid in lowered:
                            end_own(pid, host.pid, tree=False)
                elif time.time() - closing > 240:
                    log('%s: the launcher did not end after its X4 were closed: stopping it' % name)
                    break
        finally:
            if cpu:
                cpu.close()
            if host.poll() is None:          # its own clients first (their pids from its log), then the launcher
                for pid in lowered:
                    end_own(pid, host.pid)
                host.kill()
                host.wait(timeout=60)
                # the views and the state file the launcher had recorded for this checkout (its clients only)
                run_logged(launcher(repo, 'clean'), repo, WORK / 'logs' / (name + '-clean.log'))
    fresh = sorted(set(runs.glob('2*')) - before) if runs.exists() else []
    if not fresh:
        raise RuntimeError('%s: no run folder (see %s)' % (name, host_log))
    log('%s: run %s (%d s)' % (name, fresh[-1], time.time() - started))
    return fresh[-1]


def last_relay_tick(run_dir):
    """The relay's last released tick (the end of relay.log)."""
    try:
        with open(Path(run_dir) / 'relay.log', 'rb') as f:
            f.seek(0, 2)
            f.seek(max(0, f.tell() - 4096))
            ticks = re.findall(rb'NATIVE_GATE tick=(\d+) ', f.read())
        return int(ticks[-1]) if ticks else None
    except OSError:
        return None


def sample_cpu(out, run_dir, pids):
    """One line of the clients' processor time (every thread of each X4: user + kernel seconds) at the relay's tick: what a
    tick costs independent of the other programs on the PC (the wall time per tick waits for the processor with them)."""
    try:
        import psutil
    except ImportError:
        return
    tick = last_relay_tick(run_dir)
    if tick is None:
        return
    times = {}
    for pid in pids:
        try:
            t = psutil.Process(int(pid)).cpu_times()
            times[str(pid)] = round(t.user + t.system, 3)
        except (psutil.Error, ValueError):
            pass
    own = {str(p) for p in pids}         # every other X4 on the PC: a perf measurement counts only without them
    others = sorted(pid for pid, _ in other_x4_now() if str(pid) not in own)
    out.write(json.dumps({'t': round(time.time(), 2), 'tick': tick, 'cpu': times, 'others': others}) + chr(10))
    out.flush()


def other_x4_now():
    """[(pid, command line)] of every X4.exe running on this PC."""
    try:
        import psutil
    except ImportError:
        return []
    out = []
    for proc in psutil.process_iter(['pid', 'name']):
        if (proc.info.get('name') or '').lower() != 'x4.exe':
            continue
        try:
            cmd = ' '.join(proc.cmdline())
        except (psutil.Error, OSError):
            cmd = ''
        out.append((proc.info['pid'], cmd))
    return out


class NotAlone(RuntimeError):
    """A perf run refused: another X4 runs on the PC."""


def wait_alone(log=print, limit=600, poll=15):
    """A perf run starts only with no other X4 on the PC (the coordinator, 28 Nov: a perf measurement counts only then):
    waits up to `limit` seconds for them to end, then refuses (NotAlone)."""
    started, said = time.time(), False
    while True:
        others = other_x4_now()
        if not others:
            return
        if time.time() - started >= limit:
            raise NotAlone('refused: %d other X4 on the PC (%s): a perf measurement counts only with none; hold every slot '
                           'the other runs use (e.g. --lock-slots a,b,d) or wait for them' % (len(others), '; '.join(
                               'pid %d %s' % (pid, cmd[:120]) for pid, cmd in others)))
        if not said:
            log('perf: %d other X4 on the PC (pid %s): the run waits for them (up to %d s)' % (
                len(others), ','.join(str(pid) for pid, _ in others), limit))
            said = True
        time.sleep(poll)


def other_x4_seen(run_dir, skip=PERF_SKIP, end=None):
    """The most X4 processes besides the run's own in one sample of the measured window (release-check-cpu.jsonl
    'others'); None without such samples (a run from before them)."""
    most = None
    for line in read_lines(Path(run_dir) / 'release-check-cpu.jsonl'):
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if 'others' not in row or row['tick'] < skip or (end is not None and row['tick'] > end):
            continue
        most = max(most or 0, len(row['others']))
    return most


def cpu_per_tick(run_dir, skip=PERF_SKIP, end=None):
    """Microseconds of processor time per tick, all threads of the run's X4 summed (release-check-cpu.jsonl); None
    without the samples."""
    first = last = None
    for line in read_lines(Path(run_dir) / 'release-check-cpu.jsonl'):
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if row['tick'] < skip or (end is not None and row['tick'] > end) or not row['cpu']:
            continue
        total = sum(row['cpu'].values())
        if first is None:
            first = (row['tick'], total, set(row['cpu']))
        if set(row['cpu']) == first[2]:
            last = (row['tick'], total)
    if not first or not last or last[0] <= first[0]:
        return None
    return (last[1] - first[1]) / (last[0] - first[0]) / max(1, len(first[2])) * 1e6


def client_logs(run_dir):
    """{slot: client log} of a run folder (x4ls collects client K's log as clientK/engine-output.log; a copied log may
    keep its profile name x4ls-cK.log)."""
    out = {}
    for path in sorted(Path(run_dir).glob('client*/*.log')):
        m = re.match(r'client(\d+)$', path.parent.name)
        if m and path.name in ('engine-output.log', 'x4ls-c%s.log' % m.group(1)):
            out.setdefault(int(m.group(1)), path)
    return out


def sync_state(run_dir):
    """(in sync, the first desync line or '') of a run: the relay's notices and its desync status."""
    lines = [l for l in read_lines(Path(run_dir) / 'desyncs.log') if 'DESYNC' in l or 'CLOCK_SPLIT' in l]
    try:
        status = json.loads((Path(run_dir) / 'desync-status.json').read_text(encoding='utf-8'))
    except (OSError, ValueError):
        status = {}
    first = status.get('first_mismatch')
    return not lines and not first, (lines[0].strip() if lines else ('first mismatch at tick %s' % first if first else ''))


def world_hashes(log):
    """{tick: hash} of a client's WORLD_HASH rows (the census)."""
    out = {}
    for _, kind, text in rows(log, {'WORLD_HASH'}):
        f = fields(text)
        value = f.get('hash') or f.get('state') or f.get('root')
        if f.get('tick') and value:
            out[int(f['tick'])] = value
    return out


# ---------------------------------------------------------------------------------------------------------------------
# Plans (native_gate_ui_replay_script: one list per slot, ticks after the pilot window's start).
# YAW_AXIS: the stock yaw range (pilot_stock_inject 'range' 1; native_gate_ship_control.lua M.RANGE.yaw). It was 0xd until
# 29 Nov, which turns nothing: the perf plan's yaw turn never turned a ship (found by release_check hud: a ship yawed by
# 0xd kept its picture and its HUD). The perf runs re-baseline together: every build plays the same plan in one turn.
YAW_AXIS, ACCELERATE, AUTOPILOT_KEY = 1, 13, 0xb3
SCRIPT = re.compile(r'UI_REPLAY_SCRIPT tick=(\d+) op=(\w+) ok=(\w+) result=(.*?)(?: scope=([01]))?$')


def perf_plan(end, start=300, cycle=1800):
    """The same scripted flight for every build (ops the older releases have too): every minute throttle up, the
    travel drive on and off, a yaw turn, the guns fired at a point ahead."""
    plan = []
    for c in range(start, end - cycle + 1, cycle):
        plan += [[c, 'input', 'state', ACCELERATE, 1], [c + 150, 'input', 'state', ACCELERATE, 0],
                 [c + 300, 'travel_key'], [c + 750, 'travel_key'],
                 [c + 900, 'every', 2, c + 1200, [['input', 'range', YAW_AXIS, 0.5]]], [c + 1202, 'input', 'range', YAW_AXIS, 0.0],
                 [c + 1300, 'aim_fire', 1, 0, 0, 1000], [c + 1500, 'aim_fire', 0]]
    return plan


def has_op(repo, name):
    """Whether that checkout's UI replay core knows a script op (an older release's plan must not name a newer op: an
    unknown op refuses the whole plan)."""
    try:
        return ("op=='%s'" % name) in (Path(repo) / 'tools/dev/native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
    except OSError:
        return False


def missions_plan(end, offer='Defenders', weapons=False):
    """A player's mission checks on its own client: the state after the continue, Shift+A (the saved destination; the
    autopilot's state every 3 ticks after the key, rc_state: X4's autopilot ends by itself at once when the objective is
    within its arrival distance, 27 Nov: on, 0.5 s, off at 431 m), the mission manager opened and closed, a
    constant-speed travel (the HUD's speed number), then every 10 s the look and the story offer accepted once it is
    there, and made active."""
    return [[150, 'rc_look'], [160, 'rc_offers', offer], [200, 'input_local', 'action', AUTOPILOT_KEY, 0],
            [202, 'every', 3, 289, [['rc_state']]], [290, 'rc_look'], [330, 'ap_stop'],
            [400, 'rc_mm', 'open'], [460, 'rc_look'], [520, 'rc_mm', 'close'],
            [600, 'input', 'state', ACCELERATE, 1], [750, 'input', 'state', ACCELERATE, 0], [800, 'travel_key'], [1700, 'travel_key'],
            [1800, 'every', 300, end, [['rc_look'], ['rc_offers', offer]]],
            [1800, 'every', 150, end, [['rc_accept', offer]]],
            [1950, 'every', 300, end, [['rc_activate', offer]]]] +         ([[140, 'hud_weapons'], [1300, 'aim_fire', 1, 0, 0, 1000], [1330, 'hud_weapons'], [1360, 'aim_fire', 0]] if weapons else [])


def satellite_through_continues(args, runner, repo, dll, session, end):
    """satellite --continue-at T [--second-continue-at T2]: the cadet's first chapter through a person's save and its
    continue (the user's hand test of 7 Dec: after a continue player 1's active mission was player 2's story and the
    approach of player 1's ship to player 2's satellite counted for nobody; no check went through a continue). Run A: the
    fresh session, every player looks, slot 1 saves at T (mp_save, before any approach: every player's story waits at its
    first satellite). Run B: x4ls continue of that save, every player flies the chapter by its own inputs (rc_drive); with
    T2 slot 1 saves again at T2 of run B and run C continues that save to the end. The verdict is the last run's (M1 of
    every slot, the speech on its client, in sync) and every continue's: CONTINUE_ACTIVE with player 1's active mission
    its own (slot1=own) and every slot 2..N's own one restored, in sync."""
    slots = list(range(1, args.players + 1))
    stem = 'rcsat%d' % int(time.time() % 100000)
    legs, save = [], None
    marks = [args.continue_at] + ([args.second_continue_at] if args.second_continue_at else [])
    for leg, mark in enumerate(marks + [None]):
        name = '%s%s' % (stem, 'abc'[leg])
        if leg == 0:
            plan = lua([[[200, 'rc_look'], [210, 'rc_offers']] + ([[mark, 'mp_save', name]] if k == 1 else []) for k in slots])
        else:
            plan = lua([satellite_plan(end) + ([[mark, 'mp_save', name]] if mark and k == 1 else []) for k in slots])
        sets = ['native_gate_ui_replay_script=' + plan] + census_sets(args.census_every) + list(args.set)
        if leg == 0:
            overlay = session_overlay(repo, session, dll, SESSIONS / ('%s-satc-%s-%dm%s' % (session.name, file_sha(dll)[:8], args.minutes, args.tag)),
                                      args.players, args.minutes, sets)
            snapshot = session / 'session-save.xml.gz'
        else:
            overlay, snapshot = continue_session(repo, dll, save, SESSIONS / ('satc-%s-%s' % (file_sha(dll)[:8], name)), args.minutes, sets)
        until = saved_until(name) if mark else milestones_done(slots, len(slots))
        run = runner.play(repo, overlay, snapshot, '%s-%dp-%s' % (name, args.players, time.strftime('%Y%m%d-%H%M%S')), clients=args.players,
                          timeout=int(args.minutes * 60 * 3 + 900), until=until)
        legs.append(run)
        if mark:
            found = sorted((Path(run) / 'saves/player').glob('%s-t*.xml.gz' % name))
            if not found:
                runner.log('satellite through a continue: run %s wrote no save %s' % (run, name))
                return 2
            save = found[-1]
    report = Report('first mission to the satellite through %d continue(s) (%s)' % (len(marks), ', '.join(map(str, legs))))
    logs = client_logs(legs[-1])
    common_checks(report, logs, legs[-1])
    satellite_verdict(report, logs, args.players, legs[-1])
    for run in legs[1:]:
        continue_verdict(report, client_logs(run), run, args.players)
    print(report.text())
    save_report(legs[-1], report)
    if not args.keep_logs:
        for run in legs:
            prune_run(run, runner.log)
    return 1 if report.failed else 0


CONTINUE_ACTIVE = re.compile(r'NATIVE_GATE CONTINUE_ACTIVE name=\S+ tick=\d+ missions=(\d+) slots=(\S+) restored=(\d+)(?: refused=\S+)?'
                             r'(?: slot1=(\S+) repaired=(\S+))?')


def continue_verdict(report, logs, run_dir, players):
    """A continued run: on every client the continue's CONTINUE_ACTIVE row says player 1's active mission is its own
    (slot1=own: none, its own or nobody's) and names a mission for every slot 2..N; the same row on every client; the run
    in sync."""
    seen = {}
    for k, log in logs.items():
        found = [m.groups() for line in read_lines(log) for m in [CONTINUE_ACTIVE.search(line)] if m]
        seen[k] = found[-1] if found else None
    first = seen.get(min(seen)) if seen else None
    ok = bool(first) and all(v == first for v in seen.values()) and first[3] == 'own'
    report.check('continue %s: player 1 keeps its own active mission' % Path(run_dir).name, ok,
                 'CONTINUE_ACTIVE slot1=%s repaired=%s slots=%s' % ((first[3], first[4], first[1]) if first else ('-', '-', '-')),
                 ['client %d: %s' % (k, v) for k, v in seen.items() if v != first][:3])
    picked = dict(re.findall(r'(\d+):([a-z_>]+)', first[1])) if first else {}
    report.check('continue %s: every player 2..%d has its own story mission again' % (Path(run_dir).name, players),
                 bool(first) and all(picked.get(str(k), '').split('>')[-1] in ('saved', 'own_plot', 'own') for k in range(2, players + 1)),
                 'slots=%s' % (first[1] if first else '-'))
    sync_verdict(report, logs, run_dir)


def saved_until(name, settle=20):
    """until() for a run that ends with a person's save: client 1's PLAYER_SAVE saved row of that name, then `settle`
    seconds (x4ls play collects the file and its sidecar into RUN/saves/player)."""
    state = {'at': None}

    def until(logs, host_log=None):
        if state['at'] is None:
            log = logs.get(1)
            if log and any('PLAYER_SAVE saved name=%s-t' % name in line for line in read_lines(log)):
                state['at'] = time.time()
            return None
        return 'the save %s written' % name if time.time() - state['at'] >= settle else None
    return until


def satellite_plan(end, ship_every=None, repair_not_before=None):
    """A player flying the cadet's first chapter by its own inputs (rc_drive every second), and its look every 10 s;
    with ship_every, the ship it leaves for the spacesuit every that many ticks (rc_ship); with repair_not_before, its
    get-up at the repair objective waits until that tick (a film's players repairing at once; the check never sets it)."""
    drive = ['rc_drive', '', int(repair_not_before)] if repair_not_before else ['rc_drive']
    plan = [[200, 'rc_look'], [210, 'rc_offers'], [300, 'every', 30, end, [drive]], [330, 'every', 300, end, [['rc_look']]]]
    if ship_every:
        plan.append([305, 'every', ship_every, end, [['rc_ship']]])
    return plan


GET_UP_KEY = 0x115


def film2p_plan(end, at, stagger=450, spot=(-45, 10, -12), look=(0, 0, -6)):
    """The two-client film of 29 Nov (the user: one player looks at the other while the other keeps repairing): slot 1
    repairs its satellite with its get-up at `at`; then its suit, held by X4's stop key, is put once beside slot 2's
    satellite (`spot` metres from it, the zone's axes; default from the side, 45 m off) looking at `look` (default
    halfway between that satellite and its repairing suit, 12 m before it), while slot 2 repairs with its get-up at
    at+stagger. Slot 1's rc_drive ends at at+480 (its repair, cease-fire and chapter end done), a cease-fire follows."""
    one = satellite_plan(at + 480, repair_not_before=at) + [
        [at + 495, 'aim_fire', 0],
        [at + 510, 'every', 30, at + 600, [['rc_watch', 2, 2, [spot[0] - look[0], spot[1] - look[1], spot[2] - look[2]], list(look)]]]]
    return [one, satellite_plan(end, repair_not_before=at + stagger)]


def film_plan(players, end, at, watcher=3, pair=(1, 2), offset=(0, 120, -280), watch_until=None):
    """A film of the cadet's satellite repair (the showcase's 3-client take, 29 Nov): the `pair` slots fly the chapter
    with their get-up at the repair objective held until tick `at` (both repairs at once); the `watcher` flies nothing:
    from at-600 its ship is held by X4's stop key and, once both repair targets are known, put once at their midpoint
    plus `offset`, looking at it (rc_watch; placed by `watch_until`, default at-360, at the latest, never again; 29 Nov:
    the 3p capture's second repair objective came after at-360 for at=7500); other slots nothing."""
    out = []
    for k in range(1, players + 1):
        if k in pair:
            out.append(satellite_plan(end, repair_not_before=at))
        elif k == watcher:
            out.append([[at - 600, 'every', 30, watch_until or at - 360, [['rc_watch', pair[0], pair[1], list(offset)]]]])
        else:
            out.append([])
    return out


def suit_plan(at=600):
    """Out in the spacesuit and floating beside the ship, nothing else, with ops every release since 12 Nov has (the
    get-up key through the replayed input, the transporter menu's Use Spacesuit): a split of the empty ship or the suit."""
    return [[at, 'input', 'action', GET_UP_KEY, 0], [at + 100, 'suit_out']]


CENSUS_SETS = ('native_gate_world_hash_spread=false', 'native_gate_world_record=16', 'native_gate_digest_parts={1,400000}')


def census_sets(every):
    """A census every `every` ticks read in one step, the last 16 records kept (the probe's limit), the digest's parts every tick: a split
    named to the capture and the object (tools/dev/census_record_diff.py), and its tick (DIGEST_PARTS)."""
    return ['native_gate_world_hash_stride=%d' % every] + list(CENSUS_SETS) if every else []


def census_diff(run, limit=20):
    """tools/dev/census_record_diff.py on clients 1 and 2 of a run: the lines that name the split's objects."""
    if not (Path(run) / 'client2').exists():
        return []
    x4 = None
    try:
        sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import game as launcher_game
        x4 = Path(os.environ['X4LS_PLAY_GAME']) / 'X4.exe' if os.environ.get('X4LS_PLAY_GAME') else launcher_game.find_install() / 'X4.exe'
    except Exception:
        x4 = None
    cmd = [sys.executable, str(DEV / 'census_record_diff.py'), str(Path(run) / 'client1'), str(Path(run) / 'client2'), '--limit', str(limit)]
    if x4 and Path(x4).exists():
        cmd += ['--x4', str(x4)]
    try:
        out = subprocess.run(cmd, capture_output=True, text=True, timeout=600).stdout
    except subprocess.TimeoutExpired:
        return ['census_record_diff: over its time']
    return [l for l in out.splitlines() if l.strip()][:limit + 10]


PART = re.compile(r'(\w+)=(\w+)')


def first_part_split(logs):
    """The first tick whose DIGEST_PARTS rows differ between clients 1 and 2, and the parts that differ there."""
    if 1 not in logs or 2 not in logs:
        return None
    parts = []
    for k in (1, 2):
        found = {}
        for _, kind, text in rows(logs[k], {'DIGEST_PARTS'}):
            f = dict(PART.findall(text))
            if f.get('tick'):
                found[int(f['tick'])] = f
        parts.append(found)
    for t in sorted(set(parts[0]) & set(parts[1])):
        a, b = parts[0][t], parts[1][t]
        differ = sorted(k for k in set(a) | set(b) if k not in ('tick', 'hash') and a.get(k) != b.get(k))
        if differ:
            return t, differ
    return None


def plans_for(players, own_plan, slots=None):
    """Every slot's plan: `own_plan` (a list, or a function of the slot) for the slots played (all by default), nothing
    for the others."""
    return [(own_plan(k) if callable(own_plan) else own_plan) if (slots is None or k in slots) else [] for k in range(1, players + 1)]


STOP_KEY = 0x7b      # X4's stop (throttle to zero, full stop): an input action of the player's own ship
RANGE_STOP = 450     # ticks before the first placement: every player stops its ship (the ships at rest for the range)


def range_plan(slot, players, at=2300, spacing=300):
    """The lead mark's range, one player after the other: its ship put 1 km, then 10 km from the next player's ship (the
    test placement), that ship its target, and what its HUD reads (aim_look: the aim assist state, in weapon range; and
    rc_state right after it: the distance X4 measures then). Every player first stops its ship (X4's stop key,
    RANGE_STOP ticks before the first placement): the placement keeps a ship's speed, and a ship still slowing from
    the travel drive was 2 to 3 km from its target 2 s after a 1 km placement (27 Nov, three players: out of the
    cadet fighter's 3.2 km range for players 1 and 3, in it for player 2)."""
    if players < 2:
        return []
    other = slot % players + 1
    t = at + (slot - 1) * spacing
    return [[at - RANGE_STOP, 'input', 'action', STOP_KEY, 0],
            [t, 'goto_slot', other, 1000], [t + 30, 'target_slot', other], [t + 60, 'aim_look'], [t + 61, 'rc_state'],
            [t + 90, 'goto_slot', other, 10000], [t + 150, 'aim_look'], [t + 151, 'rc_state'], [t + 180, 'target_none']]


def script_rows(log, ops=None):
    """[(tick, op, ok, result)] of a client's script rows (ops: a set to keep)."""
    out = []
    for _, kind, text in rows(log, {'UI_REPLAY_SCRIPT'}):
        m = SCRIPT.match('UI_REPLAY_SCRIPT ' + text)
        if m and (ops is None or m.group(2) in ops):
            out.append((int(m.group(1)), m.group(2), m.group(3) == 'true', m.group(4)))
    return out


LIST = re.compile(r'(\w+)=(\d+)\[([^\]]*)\]')
OWN = re.compile(r'(?:^| )own=\[([^\]]*)\]')


def parse_look(result):
    """An rc_look answer as a dict: slot, active (id, owner), listed [(id, owner)], all [(id, owner)], own [names],
    guidance, target, distance, ap, step, objective, menus."""
    f = dict(FIELD.findall(result))
    out = {'slot': f.get('slot'), 'guidance': f.get('guidance'), 'target': f.get('target'), 'ap': f.get('ap'),
           'step': f.get('step'), 'objective': f.get('objective', ''), 'menus': f.get('menus', '-'), 'distance': number(f.get('distance'))}
    out['active'] = tuple(((f.get('active') or '?/?').split('/') + ['?'])[:2])
    for name, count, body in LIST.findall(result):
        out[name] = [tuple(x.split('/', 1)) for x in body.split(',') if x and x != '+']
        out[name + '_n'] = int(count)
    for name in ('listed', 'all', 'story'):
        out.setdefault(name, [])
    m = OWN.search(result)
    out['own'] = [n for n in m.group(1).split(',') if n] if m else []
    return out


def parse_offers(result):
    """An rc_offers answer: {'n', 'story': [(owner, name)], 'other'}."""
    f = dict(FIELD.findall(result))
    look = parse_look(result)
    return {'n': int(f.get('n') or 0), 'story': look['story'], 'other': int(f.get('other') or 0)}


# ---------------------------------------------------------------------------------------------------------------------
# Verdicts: each check prints 'PASS|FAIL|n/a  name  detail' lines and the rows that decided them.
class Report:
    def __init__(self, title):
        self.title, self.lines, self.failed, self.passed = title, [], 0, 0

    def check(self, name, ok, detail, evidence=()):
        verdict = 'n/a' if ok is None else 'PASS' if ok else 'FAIL'
        self.failed += ok is False
        self.passed += ok is True
        self.lines.append('%-4s  %-34s %s' % (verdict, name, detail))
        for row in list(evidence)[:6]:
            self.lines.append('        | %s' % str(row)[:300])

    def note(self, text):
        self.lines.append('      %s' % text)

    def text(self):
        head = '== %s: %s (%d passed, %d failed)' % (self.title, 'FAIL' if self.failed else 'PASS', self.passed, self.failed)
        return '\n'.join([head] + self.lines)


def own_owner(slot):
    """The owners a mission listed on slot's client may have: its own slot, or nobody (0)."""
    return {str(slot), '0'}


def missions_verdict(report, logs, offer=None, fresh=False):
    """The mission checks of every client's rc_look / rc_offers rows (logs: {slot: client log})."""
    for k, log in sorted(logs.items()):
        looks = [(t, parse_look(r)) for t, op, ok, r in script_rows(log, {'rc_look'}) if ok]
        offers = [(t, parse_offers(r)) for t, op, ok, r in script_rows(log, {'rc_offers'}) if ok]
        ops = script_rows(log, {'rc_mm', 'rc_accept', 'rc_activate'})
        if not looks:
            report.check('player %d: rows' % k, False, 'no rc_look row on client %d (the plan did not run)' % k)
            continue
        # the mission manager opens
        opened = [t for t, op, ok, r in ops if op == 'rc_mm' and ok and r.startswith('opened')]
        shown = [(t, l['menus']) for t, l in looks if 'MapMenu' in l['menus']]
        if opened or not fresh:
            report.check('player %d: mission manager opens' % k, bool(opened and shown),
                         'opened at tick %s, shown: %s' % (opened[:1] or '-', shown[0] if shown else 'never'), [r for r in ops if r[1] == 'rc_mm'][:2])
        # the list: this player's missions only, and every mission MD gave this player
        foreign = sorted({m for t, l in looks for m in l['listed'] if len(m) == 2 and m[1] not in own_owner(k)})
        report.check('player %d: lists only its own missions' % k, not foreign,
                     '%d look(s); %s' % (len(looks), 'another player\'s mission listed (id/owner): %s' % foreign[:3] if foreign else
                                         'every listed mission is this player\'s or nobody\'s'))
        missing = []
        for t, l in looks:
            if l.get('all_n', 0) > len(l['all']):
                continue                      # a cut list proves nothing missing
            listed = {m[0] for m in l['listed']}
            mine = {m[0] for m in l['all'] if len(m) == 2 and m[1] == str(k)}
            if mine - listed:
                missing.append((t, sorted(mine - listed)))
        last = looks[-1][1]
        report.check('player %d: lists every mission MD gave it' % k, not missing,
                     'last look: listed %d (own: %s), MD (mpp_owner=%d) %d of %d in the world' %
                     (len(last['listed']), ','.join(last['own']) or '-', k, sum(1 for m in last['all'] if len(m) == 2 and m[1] == str(k)),
                      len(last['all'])), ['tick %d: MD gave %s, not listed' % m for m in missing[:3]])
        # the world's mission count as the probe's UI_MISSIONS_STATE row says it (the manager's vector), against the look's
        states = [(int(f['tick']), int(f['missions'])) for _, kind, text in rows(log, {'UI_MISSIONS_STATE'})
                  for f in [fields(text)] if f.get('tick') and f.get('missions')]
        differ = []
        for t, l in looks:
            before = [n for at, n in states if at <= t]
            if before and 'all_n' in l and before[-1] != l['all_n']:
                differ.append((t, l['all_n'], before[-1]))
        if states:
            report.check('player %d: world count = the manager' % k, len(differ) <= len(looks) // 10,
                         '%d look(s), %d with another count than UI_MISSIONS_STATE' % (len(looks), len(differ)),
                         ['tick %d: look %d, manager %d' % d for d in differ[:3]])
        others = [(t, o['other']) for t, o in offers if o['other']]
        if others:
            report.note('player %d: offers of another player in its list (rc_offers other=%d at tick %d)' % (k, others[-1][1], others[-1][0]))
        # the active mission (the HUD's mission panel) is this player's, and the guidance points at its objective
        own_active = [(t, l) for t, l in looks if l['active'][0] not in ('0', '?')]
        wrong = [(t, l['active']) for t, l in own_active if l['active'][1] not in own_owner(k)]
        has_own = any(len(m) == 2 and m[1] == str(k) for t, l in looks for m in l['listed'] + l['all'])
        if own_active or has_own:
            report.check('player %d: active mission is its own' % k, bool(own_active) and not wrong,
                         ('active %s (owner %s) at tick %d' % (own_active[-1][1]['active'] + (own_active[-1][0],)) if own_active else
                          'no active mission while it has its own') + ('; another player\'s: %s' % wrong[:2] if wrong else ''))
        # The yellow objective is the active mission's objective target (the HUD draws the manager's active mission; X4's
        # guidance component is set by a guidance mission, Plot course, and is 'none' otherwise): it must be there for an
        # active mission with an objective, and a guidance that is set must point at it.
        aimed = [(t, l) for t, l in own_active if l['target'] not in ('0', '?', None)]
        off = [(t, l['guidance'], l['target']) for t, l in aimed if l['guidance'] not in ('none', None, l['target'])]
        if own_active:
            report.check('player %d: objective marker = its mission' % k, bool(aimed) and len(off) <= len(aimed) // 5,
                         '%d of %d looks with its active mission had an objective target%s' %
                         (len(aimed), len(own_active), '; %d with the guidance elsewhere' % len(off) if off else ''),
                         ['tick %d guidance=%s target=%s' % o for o in off[:3]])
        if offer:
            accepted = [(t, r) for t, op, ok, r in ops if op == 'rc_accept' and ok and r.startswith('accepted ')]
            took = [t for t, l in looks if any(offer in n for n in l['own'])]
            seen = [(t, s) for t, o in offers for s in o['story'] if len(s) == 2 and offer in s[1]]
            if accepted or seen or k > 1:
                report.check('player %d: story offer "%s" accepted' % (k, offer), bool(accepted and took),
                             ('accepted at tick %d, listed as its own mission from tick %s' % (accepted[0][0], took[0] if took else '- (never)'))
                             if accepted else ('offered (owner %s) but never accepted' % seen[0][1][0] if seen else 'never offered to this player'),
                             [r for r in ops if r[1] == 'rc_accept' and r[3] != 'nil'][:2] + [s for s in seen[:1]])


def shift_a_verdict(report, logs):
    """Shift+A after a continue: the look before and after the key (the plan's first two looks) of every player, and the
    autopilot's state between them (rc_state every 3 ticks). X4's own autopilot (aiscripts/move.autopilot.xml) ends by
    itself as soon as its flight's approach is reached: with the objective within that distance it is on for a moment and
    off again (27 Nov, player 1 = X4's own player, the objective at 431 m: on at the key, off 15 ticks later, 6 m flown).
    So the autopilot flew when it was on at any row from the key to the look after it."""
    for k, log in sorted(logs.items()):
        rows = [(t, r) for t, op, ok, r in script_rows(log, {'rc_look', 'rc_state'}) if ok]
        looks = [(t, parse_look(r)) for t, r in rows if r.startswith('slot=')]
        (t0, before), (t1, after) = (looks[0], looks[1]) if len(looks) > 1 else ((None, None), (None, None))
        if not before or not after:
            report.check('player %d: Shift+A after the continue' % k, None, 'no look before and after the key')
            continue
        if before['active'][0] in ('0', '?') or before['target'] in ('0', '?', None):
            report.check('player %d: Shift+A after the continue' % k, None, 'no saved destination (no active mission with a target)')
            continue
        states = [(t, dict(FIELD.findall(r))) for t, r in rows if t0 < t < t1 and r.startswith('ap=')]
        on = [t for t, f in states if f.get('ap') == '1']
        if after['ap'] == '1':
            how = 'flies'
        elif on:
            off = [(t, f) for t, f in states if t > on[-1] and f.get('ap') == '0']
            how = 'flew (on %d ticks, then X4 ended it%s: its arrival)' % (
                on[-1] - on[0] + 3, ' at %s m' % off[0][1].get('td') if off else '')
        else:
            how = 'is off' + (' (in %d rows after the key)' % len(states) if states else '')
        report.check('player %d: Shift+A after the continue' % k, after['ap'] == '1' or bool(on),
                     'active mission %s, objective target %s at %s m; after Shift+A the autopilot %s' %
                     (before['active'][0], before['target'], fmt(before['distance']), how))


WEAPON = re.compile(r'\b([ps])(\d+)=(\d)/(\d+)/')


def weapons_verdict(report, logs):
    """The HUD weapon panel of every player (script op hud_weapons: GetWeaponDetails3's active flag per weapon, as the
    panel colours it): the weapons of the active group show active, for player 1 and every other player alike."""
    seen = {}
    for k, log in sorted(logs.items()):
        looks = [(t, r) for t, op, ok, r in script_rows(log, {'hud_weapons'}) if ok and 'no_ship' not in r]
        if looks:
            t, r = looks[-1]
            seen[k] = (t, [(kind, int(n), int(active)) for kind, n, active, mode in WEAPON.findall(r)], r)
    if not seen:
        return
    for k, (t, weapons, r) in sorted(seen.items()):
        primary = [w for w in weapons if w[0] == 'p']
        active = sum(w[2] for w in primary)
        if not primary:
            report.check('player %d: weapon panel' % k, None, 'no primary weapon on the ship')
            continue
        report.check('player %d: weapon panel' % k, active > 0,
                     '%d of %d primary weapons shown active at tick %d%s' % (active, len(primary), t,
                     '' if k == 1 or 1 not in seen else ' (player 1: %d of %d)' % (sum(w[2] for w in seen[1][1] if w[0] == 'p'),
                                                                                    sum(1 for w in seen[1][1] if w[0] == 'p'))),
                     [r[:200]] if not active else ())


AIM_LOOK = re.compile(r'assist=(-?\d+) mouse=(\w+) target=(\S+) in_range=(\w+)')


def range_verdict(report, logs):
    """The lead mark's range for every player (aim_look at 1 km and 10 km from the target): in weapon range near, out of
    it far, and the aim assist state as player 1's at the same distances. The distance X4 measured at each look (the
    rc_state row right after it, sd=) is said; a near look that was not near (the ship moved after its placement) is
    named as such."""
    seen = {}
    for k, log in sorted(logs.items()):
        rows = [(t, op, r) for t, op, ok, r in script_rows(log, {'aim_look', 'rc_state'}) if ok]
        looks = []
        for i, (t, op, r) in enumerate(rows):
            m = AIM_LOOK.search(r) if op == 'aim_look' else None
            if m:
                after = [dict(FIELD.findall(r2)) for t2, op2, r2 in rows[i + 1:i + 2] if op2 == 'rc_state' and t2 - t <= 5]
                looks.append(m.groups() + (number(after[0].get('sd')) if after else None,))
        if len(looks) >= 2:
            seen[k] = looks[-2:]
    for k, (near, far) in sorted(seen.items()):
        same = k == 1 or 1 not in seen or [near[0], far[0]] == [seen[1][0][0], seen[1][1][0]]
        at = '' if near[4] is None else ' (measured %s m and %s m)' % (fmt(near[4]), fmt(far[4]))
        moved = ('; the near look was %s m away: the ship moved after its placement' % fmt(near[4])
                 if near[3] != 'true' and near[4] is not None and near[4] > 2000 else '')
        report.check('player %d: lead mark range' % k, near[3] == 'true' and far[3] == 'false' and same,
                     'in weapon range at 1 km: %s, at 10 km: %s%s; aim assist %s/%s%s%s' %
                     (near[3], far[3], at, near[0], far[0], '' if k == 1 or 1 not in seen else
                      ' (player 1: %s/%s)' % (seen[1][0][0], seen[1][1][0]), moved))


THROTTLE = re.compile(r'OWN_THROTTLE tick=(\d+) .*?key=(-?\d+).*? travel=(\d)/(\d).*? mps=([-\d.e+]+)/([-\d.e+]+)')


def throttle_verdict(report, logs, tolerance=0.02, window=10, overshoot=0.10):
    """The HUD's speed number (OWN_THROTTLE rows, native_gate_own_throttle_rows=1: written while the HUD shows what the
    simulation does not yet), with no key held:
    steady  the simulated speed of the rows within `window` ticks stays within 2%: the shown number must stay within 2%;
    settle  the simulated speed changes by less than 1% a tick: the shown number must not be more than 10% from it (the
            display's prediction runs past the speed the ship settles at, and the number jumps back).
    Three or more such rows in a row are a jump of the number, off rows in more than a tenth of the steady ones a blinking
    number (FAIL)."""
    for k, log in sorted(logs.items()):
        samples = {}
        for _, kind, text in rows(log, {'OWN_THROTTLE'}):
            m = THROTTLE.search('OWN_THROTTLE ' + text)
            if m:
                samples[int(m.group(1))] = (int(m.group(2)), float(m.group(5)), float(m.group(6)))
        if not samples:
            report.check('player %d: HUD speed steady' % k, None, 'no OWN_THROTTLE rows (the HUD showed the number of the simulation throughout)')
            continue
        steady, off, run, jumps = 0, [], [], []
        for t in sorted(samples):
            key, sim, shown = samples[t]
            near = [samples[u][1] for u in range(t - window, t + window + 1) if u in samples]
            before = samples.get(t - 1) or samples.get(t - 2)
            flat = len(near) >= 3 and (max(near) - min(near)) <= tolerance * statistics.fmean(near)
            slow = before is not None and abs(sim - before[1]) < 0.01 * sim
            if key or sim < 10 or not (flat or slow):
                run = []
                continue
            steady += flat
            bad = abs(shown - sim) > (tolerance if flat else overshoot) * sim
            if bad:
                off.append((t, sim, shown))
                run.append(t)
                if len(run) == 3:
                    jumps.append(t)
            else:
                run = []
        pulsing = len(off) >= 3 and len(off) > 0.1 * max(steady, 1)      # every other row off: the number blinks
        report.check('player %d: HUD speed steady' % k, not jumps and not pulsing,
                     '%d steady-speed rows; %d row(s) with the shown number off (2%% at a steady speed, 10%% while it settles), %d jump(s)' %
                     (steady, len(off), len(jumps)),
                     ['tick %d: simulated %.1f m/s, shown %.1f' % o for o in off[:4]])


MILESTONE = re.compile(r'MILESTONE reached name=(\S+)')
SPEECH = re.compile(r'SPEECH_START tick=(\d+) speaker=(\S+) owner=(\d+) scope=(\d+) muted=(\d)')


def satellite_verdict(report, logs, players, run_dir, solo=None):
    """M1 for every slot on every client, the story's speech on its owner's client only, the session in sync."""
    reached = {k: {m.group(1) for line in read_lines(log) for m in [MILESTONE.search(line)] if m} for k, log in logs.items()}
    # one X4 (--solo K): the other slots are stood in and sit idle, only slot K plays
    for slot in ([solo] if solo else range(1, players + 1)):
        name = 'terran_cadet-M1-slot%d' % slot
        on = [k for k in sorted(logs) if name in reached[k]]
        drive = [r for t, op, ok, r in script_rows(logs[slot], {'rc_drive'})][-3:] if slot in logs else []
        report.check('player %d: cadet chapter 1 (M1)' % slot, len(on) == len(logs),
                     '%s on client(s) %s of %s' % (name, on or '-', sorted(logs)), drive if len(on) < len(logs) else ())
    speech = {k: [m.groups() for line in read_lines(log) for m in [SPEECH.search(line)] if m] for k, log in logs.items()}
    if len(logs) > 1:
        for slot in range(1, players + 1):
            own = [s for s in speech.get(slot, []) if s[2] == str(slot)]
            heard = [s for s in own if s[4] == '0']
            leaked = [(k, s) for k in logs if k != slot for s in speech[k] if s[2] == str(slot) and s[4] == '0']
            report.check('player %d: its speech on its client only' % slot, bool(heard) and not leaked,
                         '%d line(s) of owner %d played on client %d, %d played on another client' % (len(heard), slot, slot, len(leaked)),
                         ['client %d: %s' % (k, ' '.join(s)) for k, s in leaked[:3]])
    sync_verdict(report, logs, run_dir, solo)


def sync_verdict(report, logs, run_dir, solo=None):
    if solo:
        report.check('in sync', None, 'one X4 (--solo %d): the relay compares that client with itself' % solo)
        return
    ok, first = sync_state(run_dir)
    hashes = {k: world_hashes(log) for k, log in logs.items()}
    common = sorted(set.intersection(*(set(h) for h in hashes.values()))) if hashes else []
    split = [t for t in common if len({hashes[k][t] for k in hashes}) > 1]
    report.check('in sync', ok and not split and bool(common),
                 '%s; census at %d common tick(s), %d differ' % ('no desync' if ok else first[:160], len(common), len(split)),
                 ['tick %d differs' % t for t in split[:3]])


# the session's planned end (launcher session.STOP_OK) and its notice; a mismatch that ended it is the in-sync check's
STOP_END = re.compile(r'NATIVE_GATE STOP .*reason=1 restored=1|NATIVE_GATE STOP_NOTICE reason=1 ')


def stops(logs):
    """Gate stops of a run's clients (a check ran on a stopped client is no check); the session's planned end is none."""
    out = []
    for k, log in logs.items():
        for line in read_lines(log):
            if 'NATIVE_GATE STOP' in line and not STOP_END.search(line):
                out.append('client %d: %s' % (k, line.split('[X4LAN] ')[-1][:200]))
                break
    return out


def crash_notes(logs):
    """The gate's crash notes beside each client log (x4lan-crash.txt: first-chance exceptions it caught, a CRASH row of
    an unhandled one): (client, count, first line)."""
    out = []
    for k, log in sorted(logs.items()):
        lines = [l for l in read_lines(Path(log).parent / 'x4lan-crash.txt') if 'CRASH' in l]
        if lines:
            out.append((k, len(lines), lines[0].split('[X4LAN] ')[-1][:160]))
    return out


def common_checks(report, logs, run_dir=None):
    """What every run reports first: gate stops and the relay's drops (failures), crash notes (named)."""
    for line in stops(logs):
        report.check('running', False, line)
    for line in read_lines(Path(run_dir) / 'desyncs.log') if run_dir else []:
        m = re.search(r'DROP slot=(\d+) tick=(\d+)', line)
        if m:
            report.check('running', False, 'the relay dropped client %s at tick %s (%s)' % (m.group(1), m.group(2), line.strip()[:120]))
    for k, n, first in crash_notes(logs):
        report.note('client %d: %d crash note(s) of the gate, first: %s' % (k, n, first))
    for k, line in config_refusals(logs):
        report.check('session settings taken', False, 'client %d: %s' % (k, line))


def config_refusals(logs):
    """(client, the probe's reason) for each client whose probe refused the session's settings (CONFIG_REFUSED: the
    gate runs without the settings, the run proves nothing)."""
    out = []
    for k, log in sorted(logs.items()):
        for line in read_lines(log):
            if 'CONFIG_REFUSED' in line:
                out.append((k, line.split('CONFIG_REFUSED', 1)[1].strip()[-200:]))
                break
            # an arming step of the probe that failed (live: a Linux-only key on Windows): what it arms after it may
            # be off for the rest of the run
            if 'NATIVE_GATE ERROR [string' in line and 'native_gate_probe.lua' in line:
                out.append((k, line.split('NATIVE_GATE ERROR', 1)[1].strip()[:200]))
                break
    return out


# ---------------------------------------------------------------------------------------------------------------------
# The checks as runs.
PERF_SETS = ('native_gate_probe_profile=true', 'native_gate_frame_timing=true')
# The session keys whose modules came between rk9 and rk15 (native_gate_defaults.lua): the default --ablate list.
NEW_MODULES = ('pilot_present_hud_zone', 'pilot_aim_present', 'own_throttle', 'pilot_present_transit', 'md_fullscreen',
               'pilot_travel', 'turret_assist', 'cover_slots', 'highway_players', 'hud_weapons', 'escort_present')


def default_keys(repo):
    """The session default keys (without native_gate_) of that checkout's native_gate_defaults.lua."""
    try:
        text = (Path(repo) / 'tools/dev/native_gate_defaults.lua').read_text(encoding='utf-8')
    except OSError:
        return set()
    return set(re.findall(r"\{'native_gate_(\w+)',", text))


MIN_FREE_GB = 8          # no run starts below this much free space on the drive (25 Nov: a full C: froze runs)
KEEP_IN_RUN = ('summary.json', 'desyncs.log', 'desync-status.json', 'errors.log', 'release-check-report.txt',
               'release-check-profile.json', 'release-check-cpu.jsonl', 'chat.log')


def disk_free_gb(path):
    try:
        return shutil.disk_usage(str(Path(path).anchor or path)).free / 2 ** 30
    except OSError:
        return None


def wait_for_disk(need_gb, log=print, path=None, poll=60, limit=None):
    """Wait until the drive of `path` (this checkout's) has need_gb free; a line every five minutes meanwhile; up to
    `limit` seconds (RESOURCE_WAIT_LIMIT), then a refusal (RuntimeError)."""
    path = path or ROOT
    limit = RESOURCE_WAIT_LIMIT if limit is None else limit
    said, started = 0.0, time.time()
    while True:
        free = disk_free_gb(path)
        if free is None or free >= need_gb:
            return free
        if time.time() - started >= limit:
            raise RuntimeError('refused: %.1f GB free on %s for %d s, a run needs %d GB' % (free, Path(path).anchor, limit, need_gb))
        if time.time() - said >= 300:
            log('disk: %.1f GB free on %s, a run needs %d GB: waiting' % (free, Path(path).anchor, need_gb))
            said = time.time()
        time.sleep(poll)


FOCUS_HOLD = WORK / 'focus.hold'   # while it exists the launcher's --never-focus leaves a client the focus (keys)
MEMORY_PER_X4_GB = 12   # PROFILES.txt, 27 Nov 02:02: free physical memory of at least 12 GB per X4 a run starts


def memory_free_gb():
    try:
        import psutil
        return psutil.virtual_memory().available / 2 ** 30
    except (ImportError, OSError):
        return None


def wait_for_memory(need_gb, log=print, poll=30, limit=None):
    """Wait until this PC has need_gb of physical memory free (the slots held meanwhile); a line every five minutes; up
    to `limit` seconds (RESOURCE_WAIT_LIMIT), then a refusal (RuntimeError)."""
    limit = RESOURCE_WAIT_LIMIT if limit is None else limit
    said, started = 0.0, time.time()
    while True:
        free = memory_free_gb()
        if free is None or free >= need_gb:
            return free
        if time.time() - started >= limit:
            raise RuntimeError('refused: %.1f GB of memory free for %d s, the run needs %d GB' % (free, limit, need_gb))
        if time.time() - said >= 300:
            log('memory: %.1f GB free, the run needs %d GB (12 per X4): waiting' % (free, need_gb))
            said = time.time()
        time.sleep(poll)


def save_report(run, report):
    """The verdict beside the run (release-check-report.txt), so it outlives the pruned logs."""
    try:
        (Path(run) / 'release-check-report.txt').write_text(report.text() + chr(10), encoding='utf-8')
    except OSError:
        pass


def prune_run(run, log=print):
    """After the verdict: the run's raw X4 logs, saves and relay journals go; the verdict, the census records
    (x4lan-census-*.txt), the crash notes and the relay's summaries stay. The bytes freed."""
    run = Path(run)
    freed = 0
    if not (run / 'release-check-report.txt').exists() and not (run / 'release-check-profile.json').exists():
        return 0                          # no verdict kept: nothing is deleted
    for path in sorted(run.rglob('*'), key=lambda p: -len(p.parts)):
        rel = path.relative_to(run)
        keep = (len(rel.parts) == 1 and rel.name in KEEP_IN_RUN) or rel.name.startswith('x4lan-census-') or \
            rel.name == 'x4lan-crash.txt' or path.is_dir()
        if keep:
            continue
        try:
            freed += path.stat().st_size
            path.unlink()
        except OSError:
            pass
    for path in sorted((p for p in run.rglob('*') if p.is_dir()), key=lambda p: -len(p.parts)):
        try:
            path.rmdir()                  # the emptied folders (saves/milestones, client installed copies)
        except OSError:
            pass
    log('%s: raw logs and saves removed (%.0f MB), the verdict and census records kept' % (run, freed / 2 ** 20))
    return freed


class Runner:
    """Locks, lanes and logging shared by every run of one command."""

    def __init__(self, args):
        self.args = args
        self.lane = Lane(args.lanes, args.display, args.size)
        slots = [x if x.startswith('x4-') else 'x4-' + x for x in args.lock_slots.split(',') if x] if args.lock_slots else None
        self.locks = Locks(args.lock_name, args.lock_what, slots=slots, beside_user=args.beside_user,
                           pause=WORK / 'PAUSE', skip_queue=getattr(args, 'capture_skips_queue', False) or getattr(args, 'skip_queue', False),
                           during_priority=getattr(args, 'during_priority', False)) if args.locks else None
        self.log = lambda text: print(time.strftime('%H:%M:%S ') + text, flush=True)

    def held(self, want, body):
        """body(first lock or None) under the locks `want` asks for (none without --locks); a run or a capture starts
        only with the free space the disk rule asks for."""
        wait_for_disk(getattr(self.args, 'min_free_gb', MIN_FREE_GB), self.log, self.lane.lanes or ROOT)
        if not self.locks:
            return body(None)
        held = self.locks.acquire(want)
        self.log('locks: %s' % ','.join(held))
        try:
            wait_for_memory(MEMORY_PER_X4_GB * {'one': 1, 'two': 2, 'three': 3}.get(want, 1), self.log)
            return body(held[0])
        finally:
            self.locks.done()

    def play(self, repo, overlay, snapshot, name, clients=None, solo=None, timeout=None, until=None, alone=False):
        want = 'one' if solo else 'three' if clients >= 3 else 'two'

        def body(lock):
            if alone:                     # a perf run: no other X4 on the PC (its slots held first)
                wait_alone(self.log)
            allowed = None
            if lock:
                index = self.locks.index
                first = (index - (solo - 1)) % len(PROFILE_IDS) if solo else index
                allowed = lock_profiles(self.locks.held)
            else:
                first = self.args.first_profile
            if first is None:
                raise SystemExit('without --locks give --first-profile (the index of the profiles your slots own)')
            return play(repo, overlay, snapshot, self.lane, name, first, clients=clients, solo=solo, log=self.log, timeout=timeout,
                        allowed=allowed, until=until)
        return self.held(want, body)


def build_list(args):
    """[(tag, dll, repo)] of the candidate and every baseline."""
    out = []
    dll, commit = parse_dll(args.candidate)
    out.append(('candidate', dll, checkout(commit)))
    for i, spec in enumerate(args.baseline or []):
        name, spec = baseline_name(spec)
        dll, commit = parse_dll(spec)
        out.append((name or ('baseline%d' % (i + 1) if len(args.baseline) > 1 else 'baseline'), dll, checkout(commit)))
    return out


def baseline_name(spec):
    """'NAME=DLL@COMMIT' -> (NAME, 'DLL@COMMIT'); a spec without a name -> (None, spec)."""
    m = re.match(r'^([A-Za-z][A-Za-z0-9_.-]{0,30})=(.+)$', str(spec))
    return (m.group(1), m.group(2)) if m else (None, str(spec))


# Which baseline judges which measure (--judge MEASURE,...=NAME, --rule): a measure named there decides only against those
# baselines; against the others it is reported, not judged. A measure named nowhere is judged against every baseline.
# rk22 (the coordinator, 28 Nov): the game's speed against rk20, the last release without the midstep frame; the frames on
# screen against rk21, the first with it; each with the usual limit.
RULES = {'rk22': {'tps': {'rk20'}, 'cpu_us': {'rk20'}, 'tick_us': {'rk20'}, 'shown_us': {'rk21'}}}
# A rule's condition on its judging baseline's own pace ({rule: {measure: percent}}): the measure decides against that
# baseline only where the baseline itself ran at or above that percent of the tick rate; below it, it is reported (info).
# rk22 (the coordinator, 28 Nov): where rk21 is behind (below 95% of the tick rate, the midstep's own limit
# RMID_BEHIND_PCT), its midstep gives its frames up by design, game speed before extra frames: there the speed against
# rk20 decides alone (the rk9 save solo at 27.7 of 30 ticks/s, the Mars battle).
RULE_PACE = {'rk22': {'shown_us': 95}}


def pace_map(args):
    """{measure: percent} of --rule's pace conditions (None: none)."""
    return dict(RULE_PACE.get(getattr(args, 'rule', None) or '', {})) or None


def paced_out(base, pace, name):
    """{measure: why} of the pace conditions a baseline's profile does not meet (its ticks per second below the percent
    of its tick rate); a baseline without both figures is judged as without the condition."""
    out = {}
    tps, hz = base.get('tps'), base.get('tick_hz')
    for measure, pct in (pace or {}).items():
        if tps and hz and tps * 100 < pct * hz:
            out[measure] = ('not judged: %s ran at %.1f ticks/s, below %d%% of the tick rate %d: behind, its midstep '
                            'yields; the speed decides' % (name, tps, pct, hz))
    return out


def judge_map(args):
    """{measure: {baseline names}} of --rule and --judge (None: every measure against every baseline)."""
    out = {}
    rule = getattr(args, 'rule', None)
    if rule:
        out = {m: set(names) for m, names in RULES[rule].items()}
    known = {m for m, _, _ in MEASURES}
    for spec in getattr(args, 'judge', None) or []:
        measures, sep, name = str(spec).rpartition('=')
        if not sep or not name or not measures:
            raise SystemExit('--judge MEASURE[,MEASURE...]=NAME, not %r' % spec)
        for m in measures.split(','):
            if m not in known:
                raise SystemExit('--judge: %r is no measure (%s)' % (m, ', '.join(sorted(known))))
            out.setdefault(m, set()).add(name)
    return out or None


def judging(p):
    p.add_argument('--judge', action='append', default=[], metavar='MEASURE[,MEASURE...]=NAME',
                   help='those measures (%s) decide only against the baseline NAME (--baseline NAME=...; report: NAME=RUN); '
                        'against the others they are reported' % ', '.join(m for m, _, _ in MEASURES))
    p.add_argument('--rule', choices=sorted(RULES), help='a release\'s judging: rk22 = %s; %s' % ('; '.join(
        '%s against %s' % (m, ','.join(sorted(n))) for m, n in sorted(RULES['rk22'].items())), '; '.join(
        '%s only where that baseline ran at %d%%%% of the tick rate or more' % kv for kv in sorted(RULE_PACE['rk22'].items()))))


def save_result(name, data):
    path = WORK / 'results' / (name + '.json')
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=1, default=str) + '\n', encoding='utf-8')
    return path


def cmd_perf(args):
    runner = Runner(args)
    builds = build_list(args)
    players = json.loads(Path(args.session).read_text(encoding='utf-8')).get('players', 2) if args.session else 2
    slots = [args.solo] if args.solo else list(range(1, players + 1))
    end = int(args.minutes * 60 * 30)
    # --plan-lua FILE: every slot's op list as a Lua table instead of the perf flight (a busy scene: hostiles around the
    # players, contrib/ferrite-parallel); the same plan for every build of the run.
    plan = Path(args.plan_lua).read_text(encoding='utf-8').strip() if getattr(args, 'plan_lua', None) else \
        lua(plans_for(players, perf_plan(end), slots))
    sets = list(PERF_SETS) + (['native_gate_sample_profile=%d' % args.sample_ms] if args.sample_ms else []) + \
        ['native_gate_ui_replay_script=' + plan] + list(args.set)
    variants = [(tag, dll, repo, ()) for tag, dll, repo in builds]
    ablate = [k for k in (args.ablate.split(',') if args.ablate else []) if k]
    if args.ablate == 'new':
        ablate = list(NEW_MODULES)
    known = default_keys(builds[0][2])
    skipped = [k for k in ablate if known and k not in known]
    if skipped:
        runner.log('ablate: not session keys of the candidate tree, left out: %s' % ','.join(skipped))
    for key in [k for k in ablate if not known or k in known]:
        variants.append(('without-%s' % key, builds[0][1], builds[0][2], ('native_gate_%s=false' % key,)))
    for key in [k for k in (getattr(args, 'with_keys', '') or '').split(',') if k]:
        variants.append(('with-%s' % key, builds[0][1], builds[0][2], ('native_gate_%s=true' % key,)))
    stamp = time.strftime('%Y%m%d-%H%M%S')
    sessions = {}
    for tag, dll, repo, extra in variants:
        sha = file_sha(dll)[:8]
        sessions[tag] = continue_session(repo, dll, args.save, SESSIONS / ('perf-%s-%s-%s-%dm%s' % (tag, sha, Path(args.save).stem.split('.')[0],
                                         args.minutes, ('-s%d' % args.solo if args.solo else '') + args.tag)), args.minutes, sets + list(extra),
                                         session=args.session, recipe=args.recipe)
    profiles = {}
    for r in range(args.repeat):
        for tag, dll, repo, extra in variants:
            if tag.startswith('without-') and r >= args.ablate_repeat:
                continue                  # a module's cost: its runs in the first --ablate-repeat rounds only
            overlay, snapshot = sessions[tag]
            try:
                run = runner.play(repo, overlay, snapshot, 'perf-%s-%s-r%d' % (stamp, tag, r + 1), clients=None if args.solo else players,
                                  solo=args.solo, timeout=int(args.minutes * 60 * 3 + 900), alone=not args.beside_other_x4)
            except NotAlone as error:
                runner.log('%s: %s' % (tag, error))
                return 2
            logs = client_logs(run)
            got = 0
            kept = {}
            for k in slots:
                if k in logs:
                    profile = perf_profile(logs[k], run)
                    if profile['samples']:
                        profiles.setdefault((tag, k), []).append(profile)
                        kept[k] = profile
                        got += 1
            if kept:
                (Path(run) / 'release-check-profile.json').write_text(json.dumps({str(k): v for k, v in kept.items()}), encoding='utf-8')
                if not args.keep_logs:
                    prune_run(run, runner.log)
            if not got:
                runner.log('%s: the run gave no timing rows (its X4 did not get to the session: %s); the series stops' % (tag, run))
                return perf_summary(profiles, variants, slots, args.tolerance, judge_map(args), pace_map(args), args.beside_other_x4) or 2
            save_result('perf-%s-%s-r%d' % (stamp, tag, r + 1), {'run': str(run), 'dll': str(dll), 'repo': str(repo), 'extra': extra})
    return perf_summary(profiles, variants, slots, args.tolerance, judge_map(args), pace_map(args), args.beside_other_x4)


def merge_profiles(items):
    """The mean of several runs' profiles of one build (the timing means and rates averaged, tps averaged)."""
    if len(items) == 1:
        return items[0]
    out = {'log': ' + '.join(p['log'] for p in items), 'samples': sum(p['samples'] for p in items), 'ticks': items[0]['ticks']}
    for key in ('tps', 'tick_us', 'frame_us', 'sim_p90_us', 'cpu_us', 'shown_us', 'frames_per_tick', 'rframes_n', 'tick_hz'):
        values = [p.get(key) for p in items if p.get(key) is not None]
        out[key] = statistics.fmean(values) if values else None
    seen = [p['other_x4'] for p in items if p.get('other_x4') is not None]
    out['other_x4'] = max(seen) if seen else None
    for part in ('timing', 'rates'):
        names = set().union(*(p[part] for p in items))
        out[part] = {n: statistics.fmean(p[part][n] for p in items if n in p[part]) for n in names}
    return out


def run_noise(profiles, k):
    """(runs, tick spread, frame spread) over the repeated runs of one build for client k: the largest max-min of
    tick_us and frame_us among the builds with two or more runs (None without repeats). On a PC other programs load,
    that is what a module's cost must exceed to mean anything."""
    best = None
    for (tag, slot), items in profiles.items():
        if slot != k or tag.startswith('without-') or len(items) < 2:
            continue
        ticks = [p['tick_us'] for p in items if p.get('tick_us') is not None]
        frames = [p['frame_us'] for p in items if p.get('frame_us') is not None]
        if len(ticks) < 2:
            continue
        spread = (len(items), max(ticks) - min(ticks), (max(frames) - min(frames)) if len(frames) > 1 else 0.0)
        best = spread if best is None else (max(best[0], spread[0]), max(best[1], spread[1]), max(best[2], spread[2]))
    return best


def noise_text(noise):
    if not noise:
        return 'run-to-run noise unknown: no build ran twice'
    return 'run-to-run spread of one build: %.0f us per tick, %.0f us per frame' % (noise[1], noise[2])


def perf_summary(profiles, variants, slots, tolerance=TOLERANCE, judge=None, pace=None, beside=False):
    """The verdicts (exit code 0/1); 2 when another X4 ran beside a measured window (a perf measurement counts only on a
    PC without other X4; beside: reported only)."""
    report = Report('performance')
    if judge:
        missing = sorted({n for names in judge.values() for n in names} - {v[0] for v in variants})
        if missing:
            report.check('the judging baselines', False, 'no run of %s (name the baselines: --baseline NAME=DLL@COMMIT)' % ', '.join(missing))
        report.note('judged: ' + '; '.join('%s against %s' % (m, ','.join(sorted(n))) for m, n in sorted(judge.items())) +
                    '; every other measure against every baseline')
    if pace:
        report.note('paced: ' + '; '.join('%s only where its baseline ran at %d%% of the tick rate or more' % kv for kv in sorted(pace.items())))
    crowded = sorted((tag, k, max(p.get('other_x4') or 0 for p in items)) for (tag, k), items in profiles.items()
                     if any(p.get('other_x4') for p in items))
    if crowded:
        report.check('a PC without other X4', None if beside else False, 'other X4 ran beside the measured window (%s): %s' % (
            ', '.join('%s client %d: up to %d' % c for c in crowded),
            'reported only (--beside-other-x4)' if beside else 'the measurement does not count (exit 2)'))
    for k in slots:
        cand = profiles.get(('candidate', k))
        if not cand:
            report.check('client %d: candidate' % k, False, 'no candidate run')
            continue
        cand = merge_profiles(cand)
        for tag, dll, repo, extra in variants:
            if tag == 'candidate' or tag.startswith(('without-', 'with-')) or (tag, k) not in profiles:
                continue
            base = merge_profiles(profiles[(tag, k)])
            judged = None if not judge else {m for m, _, _ in MEASURES if m not in judge or tag in judge[m]}
            held = {m: why for m, why in paced_out(base, pace, tag).items() if judged is None or m in judged}
            lines, failed = perf_verdict(tag, base, cand, tolerance, judged, held)
            report.check('client %d: candidate vs %s' % (k, tag), not failed,
                         'per tick %s -> %s us, per frame %s -> %s us, per shown frame %s -> %s us (%s -> %s frames per tick), '
                         '%s -> %s ticks/s (%s)' %
                         (fmt(base.get('tick_us')), fmt(cand.get('tick_us')), fmt(base.get('frame_us')), fmt(cand.get('frame_us')),
                          fmt(base.get('shown_us')), fmt(cand.get('shown_us')), frames_fmt(base.get('frames_per_tick')),
                          frames_fmt(cand.get('frames_per_tick')), fmt(base.get('tps')), fmt(cand.get('tps')), Path(str(dll)).parent.name or dll))
            report.lines += ['      ' + l for l in lines]
        costs = []
        for tag, dll, repo, extra in variants:
            if tag.startswith('without-') and (tag, k) in profiles:
                off = merge_profiles(profiles[(tag, k)])
                costs.append((tag[len('without-'):], (cand.get('tick_us') or 0) - (off.get('tick_us') or 0),
                              (cand.get('frame_us') or 0) - (off.get('frame_us') or 0)))
        for tag, dll, repo, extra in variants:
            if tag.startswith('with-') and (tag, k) in profiles:
                on = merge_profiles(profiles[(tag, k)])
                report.note('client %d: %s (candidate with it minus the candidate): per tick %+.0f us, per frame %+.0f us, %s -> %s ticks/s'
                            % (k, tag[len('with-'):], (on.get('tick_us') or 0) - (cand.get('tick_us') or 0),
                               (on.get('frame_us') or 0) - (cand.get('frame_us') or 0), fmt(cand.get('tps')), fmt(on.get('tps'))))
        if costs:
            noise = run_noise(profiles, k)
            report.note('client %d: each module\'s own cost (candidate minus the candidate without it; %s):' % (k, noise_text(noise)))
            for key, tick, frame in sorted(costs, key=lambda c: -(c[1] + c[2])):
                inside = noise and abs(tick) <= noise[1] and abs(frame) <= noise[2]
                report.note('  %-28s per tick %+7.0f us, per frame %+7.0f us%s' % (key, tick, frame, ' (within the noise)' if inside else ''))
    print(report.text())
    if crowded and not beside:
        return 2
    return 1 if report.failed else 0


def file_sha(path):
    import hashlib
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


def cmd_missions(args):
    """The mission manager per player on the continue of a save (the Terran story's offer by its ten-minute timer),
    with the quick checks Shift+A after the continue and the HUD's speed number."""
    runner = Runner(args)
    dll, commit = parse_dll(args.gate_dll)
    repo = checkout(commit)
    players = json.loads(Path(args.session).read_text(encoding='utf-8')).get('players', 2) if args.session else args.players
    end = int(args.minutes * 60 * 30)
    slots = [args.solo] if args.solo else None
    own = missions_plan(end, args.offer, weapons=has_op(repo, 'hud_weapons'))
    aim = has_op(repo, 'aim_look')
    plan = lua(plans_for(players, lambda k: own + (range_plan(k, players) if aim and not args.solo else []), slots))
    sets = ['native_gate_ui_replay_script=' + plan, 'native_gate_own_throttle_rows=1'] + list(args.set)
    overlay, snapshot = continue_session(repo, dll, args.save, SESSIONS / ('missions-%s-%s-%dm%s' % (
        file_sha(dll)[:8], Path(args.save).stem.split('.')[0], args.minutes, ('-s%d' % args.solo if args.solo else '') + args.tag)),
        args.minutes, sets, session=args.session, recipe=args.recipe)
    run = runner.play(repo, overlay, snapshot, 'missions-%s' % time.strftime('%Y%m%d-%H%M%S'), clients=None if args.solo else players,
                      solo=args.solo, timeout=int(args.minutes * 60 * 3 + 900))
    code = missions_report(run, args.offer, players, args.solo)
    if not args.keep_logs:
        prune_run(run, runner.log)
    return code


def missions_report(run, offer, players, solo=None):
    logs = client_logs(run)
    report = Report('missions (%s)' % run)
    common_checks(report, logs, run)
    missions_verdict(report, logs, offer)
    shift_a_verdict(report, logs)
    throttle_verdict(report, logs)
    weapons_verdict(report, logs)
    range_verdict(report, logs)
    sync_verdict(report, logs, run, solo)
    print(report.text())
    save_report(run, report)
    return 1 if report.failed else 0


def cmd_satellite(args):
    """Every player on the Terran cadet start flies its first chapter (M1), in one session."""
    runner = Runner(args)
    dll, commit = parse_dll(args.gate_dll)
    repo = checkout(commit)
    end = int(args.minutes * 60 * 30)
    if getattr(args, 'hosted', None):   # a session made elsewhere: a hosted game's (the Host form's Start, x4ls host)
        session = hosted_session(args.hosted, args.players)
    else:
        session = SESSIONS / ('cadet-%dp-%s' % (args.players, (commit or 'here')[:8]))
    if not (session / 'session.json').exists():
        runner.held('one', lambda lock: fresh_session(repo, dll, args.players, session, args.minutes, display=args.display,
                                                       lanes=args.lanes))
    slots = [args.solo] if args.solo else None
    if args.continue_at and args.plan == 'satellite' and not args.solo:
        return satellite_through_continues(args, runner, repo, dll, session, end)
    if args.plan == 'suit':           # the spacesuit alone (any release's ops): slot --suit-slot gets out and floats
        plan = lua([suit_plan() if k == args.suit_slot else [] for k in range(1, args.players + 1)])
    elif args.plan == 'film2p':       # a showcase take: slot 1 repairs, then looks at slot 2 repairing (no verdict)
        if args.players != 2:
            raise SystemExit('--plan film2p needs --players 2')
        spot = tuple(float(v) for v in args.film_spot.split(',')) if args.film_spot else (-45, 10, -12)
        if len(spot) != 3:
            raise SystemExit('--film-spot X,Y,Z (metres from slot 2\'s satellite)')
        plan = lua(film2p_plan(end, args.film_at, spot=spot))
    elif args.plan == 'film':         # a showcase take: two repairs at once, slot 3 watching (no verdict)
        if args.players != 3:
            raise SystemExit('--plan film needs --players 3')
        plan = lua(film_plan(args.players, end, args.film_at, watch_until=args.film_watch_until))
    else:
        plan = lua(plans_for(args.players, satellite_plan(end, 10 if args.census_every and has_op(repo, 'rc_ship') else None), slots))
    sets = ['native_gate_ui_replay_script=' + plan] + census_sets(args.census_every) + list(args.set)
    overlay = session_overlay(repo, session, dll, SESSIONS / ('%s-%s-%s-%dm%s' % (session.name, args.plan, file_sha(dll)[:8], args.minutes,
                              ('-s%d' % args.solo if args.solo else '') + args.tag)), args.players, args.minutes, sets)
    slots = [args.solo] if args.solo else list(range(1, args.players + 1))
    run = runner.play(repo, overlay, session / 'session-save.xml.gz', '%s-%dp-%s' % (args.plan, args.players, time.strftime('%Y%m%d-%H%M%S')),
                      clients=None if args.solo else args.players, solo=args.solo, timeout=int(args.minutes * 60 * 3 + 900),
                      until=milestones_done(slots, len(slots)) if args.plan == 'satellite' else None)
    if args.plan == 'suit':
        code = suit_report(run, args.solo)
    elif args.plan in ('film', 'film2p'):
        runner.log('film: run %s (a showcase take: no verdict)' % run)
        code = 0
    else:
        code = satellite_report(run, args.players, args.solo)
    if not args.keep_logs:
        prune_run(run, runner.log)
    return code


# ---------------------------------------------------------------------------------------------------------------------
# The Terran story as a person plays it (the user, 1 Dec, after 0.24: "an automated test that gets as far as I did for
# the Terran story line"): one player of a cadet session plays the cadet mission to its end, flies to a Terran sector,
# takes the Terran story's first offer and plays its first chapter; the other players sit in their ships and look.
# Stock X4 (ego_dlc_terran story_yaki.xml): the cadet mission's end activates Story_Yaki; its offer "Defenders of Sol"
# comes when the player enters a Terran sector it may enter, or ten minutes later if it is in one already.
STORY_OFFER = 'Defenders'                      # {30225,1001} "Defenders of Sol"
STORY_SECTOR = 'cluster_102_sector001_macro'   # a Terran sector beside Mars (outercore_access): the flight there
STORY_STEPS = ('cadet M1', 'cadet M2', 'travel', 'sector known', 'offer shown', 'offer for its player only', 'accepted',
               'comm', 'objective', 'Terran story M3', 'in sync')
COMM_START = re.compile(r'UI_CONVERSATION_MD_START name=default actor=(\S+) param=(\S+) player=(\S+)')
STORY_LEDGER = WORK / 'story-ledger.json'


def story_chain(to_sector=STORY_SECTOR, ch1=24000, ch2=18000, travel=18000, offer=21000, accept=9000, story=36000):
    """The chain of the player under test (core K.chain: each step begun when the one before it ended): the cadet's
    first chapter by its own inputs (rc_drive), the rest of the cadet mission by the mission bot (its fight), the flight
    to a Terran sector (op 'go': the map's course and the autopilot, travel mode), the story's offer awaited in its own
    lists and accepted as the menus accept one, Comm on the escorted transport (the interact menu's Comm: its pilot
    answers; the 0.24 report 'the comms menu on other ships appears broken') and closed after 10 s, then the bot on the
    story's first chapter."""
    return [['cadet_ch1', 'poll', 'did=chapter_done', 30, ch1, 'rc_drive'],
            ['cadet_ch2', 'until', 'MT_BOT ended', 'bot', ch2],
            ['travel', 'poll', '^arrived', 60, travel, 'go', 'sector:' + to_sector, 0, 0, 'travel'],
            ['offer', 'poll', STORY_OFFER, 150, offer, 'rc_offers', STORY_OFFER],
            ['accept', 'poll', '^accepted', 150, accept, 'rc_accept', STORY_OFFER],
            ['comm', 'try', '^comm ', 150, 3000, 'rc_comm'], ['comm_wait', 'wait', 300], ['comm_end', 'op', 'rc_comm_end'],
            ['story_ch1', 'op', 'bot', story]]


STORY_AFTER_CADET = 2   # the chain's steps from the flight on: a continue of a save after the cadet mission (M2)


def story_plans(players, slot, end, to_sector=STORY_SECTOR, after_cadet=False):
    """Every client's plan: god for every slot (the cheat leaves the story as it is: the player only survives the
    cadet's fight), every 10 s its own offers, missions and place; the player under test's chain (after_cadet: from
    the flight on, for a continued save of the cadet mission's end, e.g. a terran_cadet-M2-slotK milestone save)."""
    plans = []
    for k in range(1, players + 1):
        plan = [[30 + j, 'god', j] for j in range(1, players + 1)]
        plan.append([200, 'every', 300, end, [['rc_offers', STORY_OFFER], ['rc_look'], ['rc_where']]])
        if k == slot:
            plan.append([300, 'chain', end - 330, story_chain(to_sector)[STORY_AFTER_CADET if after_cadet else 0:]])
        plans.append(plan)
    return plans


CHAIN_STEP = re.compile(r'step=(\w+) n=\d+ at=\d+ ok=(true|false) (.*?)(?= step=\w+ n=| chain_end |$)')
WHERE = re.compile(r'sector=(\S+) known=(\S+) owner=(\S+)')


def chain_rows(log):
    """[(tick, step, ok, answer)] of a client's chain rows, and the chain's end ('chain_end ...'), or None."""
    out, end = [], None
    for t, op, ok, result in script_rows(log, {'chain'}):
        for m in CHAIN_STEP.finditer(result):
            out.append((t, m.group(1), m.group(2) == 'true', m.group(3)))
        if 'chain_end' in result:
            end = result[result.index('chain_end'):][:160]
    return out, end


def story_verdict(report, logs, players, slot, run_dir, to_sector=STORY_SECTOR, solo=None, after_cadet=False):
    """The ledger's steps (STORY_STEPS) of player `slot` from every client's rows: {step: (ok, detail)}; after_cadet:
    a continued save of the cadet mission's end (its M1 and M2 are the save's past: n/a)."""
    steps = {}

    def check(name, ok, detail, evidence=()):
        steps[name] = (ok, detail)
        report.check('player %d: %s' % (slot, name), ok, detail, evidence)

    own = logs.get(slot)
    reached = {k: {m.group(1) for line in read_lines(log) for m in [MILESTONE.search(line)] if m} for k, log in logs.items()}
    chain, end = chain_rows(own) if own else ([], None)
    last = {}
    for t, name, ok, answer in chain:
        last[name] = (t, ok, answer[:120])
    for n, title, step in ((1, 'cadet M1', 'cadet_ch1'), (2, 'cadet M2', 'cadet_ch2'), (3, 'Terran story M3', 'story_ch1')):
        name = 'terran_cadet-M%d-slot%d' % (n, slot)
        if after_cadet and n < 3:
            check(title, None, '%s: before the continued save' % name)
            continue
        on = [k for k in sorted(logs) if name in reached[k]]
        check(title, bool(logs) and len(on) == len(logs), '%s on client(s) %s of %s' % (name, on or '-', sorted(logs)),
              ['last %s row: %s' % (step, last[step])] if step in last and len(on) < len(logs) else [])
    arrived = [(t, a) for t, name, ok, a in chain if name == 'travel' and ok and a.startswith('arrived')]
    check('travel', bool(arrived), 'arrived at tick %d: %s' % (arrived[0][0], arrived[0][1][:100]) if arrived else
          'no arrival in %s (%s)' % (to_sector, last.get('travel', end or 'the chain did not get there')))
    wheres = [(t, WHERE.search(r)) for t, op, ok, r in script_rows(own, {'rc_where'}) if ok] if own else []
    there = [(t, m.group(2)) for t, m in wheres if m and m.group(1).lower() == to_sector.lower() and (not arrived or t >= arrived[0][0])]
    check('sector known', bool(there) and all(k == '1' for _, k in there),
          '%d look(s) in %s, known=%s' % (len(there), to_sector, ','.join(sorted({k for _, k in there})) or '-'))
    shown = {k: [(t, o) for t, o in ((t, parse_offers(r)) for t, op, ok, r in script_rows(log, {'rc_offers'}) if ok)
                 if any(STORY_OFFER in name for _, name in o['story'])] for k, log in logs.items()}
    mine = [(t, o) for t, o in shown.get(slot, []) if any(STORY_OFFER in name and owner in own_owner(slot) for owner, name in o['story'])]
    check('offer shown', bool(mine), 'first at tick %d: %s' % (mine[0][0], mine[0][1]['story']) if mine else
          "never in player %d's offer list (%s)" % (slot, last.get('offer', '-')))
    leaked = [(k, t, o['story']) for k, rows in shown.items() if k != slot for t, o in rows]
    check('offer for its player only', (bool(mine) and not leaked) if len(logs) > 1 else None,
          '%d look(s) of another client listed it' % len(leaked) if len(logs) > 1 else 'one client',
          ['client %d tick %d: %s' % row for row in leaked[:3]])
    took = [(t, a) for t, name, ok, a in chain if name == 'accept' and ok and a.startswith('accepted')]
    looks = {k: [(t, parse_look(r)) for t, op, ok, r in script_rows(log, {'rc_look'}) if ok] for k, log in logs.items()}
    listed = [(t, l) for t, l in looks.get(slot, []) if any(STORY_OFFER in n for n in l['own'])]
    others = [(k, t) for k, rows in looks.items() if k != slot for t, l in rows if any(STORY_OFFER in n for n in l['own'])]
    check('accepted', bool(took) and bool(listed) and not others,
          "%s; in player %d's own missions from tick %s; listed as own on another client %d time(s)"
          % (took[0][1][:80] if took else 'not accepted (%s)' % (last.get('accept', '-'),), slot,
             listed[0][0] if listed else '-', len(others)))
    asked = [(t, a) for t, name, ok, a in chain if name == 'comm' and ok and a.startswith('comm ')]
    started = {k: [m.groups() for line in read_lines(log) for m in [COMM_START.search(line)] if m] for k, log in logs.items()}
    refused = {k: sum('UI_CONVERSATION_MD_REFUSED' in line or 'op=PerformCompSlotPlayerAction' in line for line in read_lines(log))
               for k, log in logs.items()}
    check('comm', bool(asked) and all(started[k] for k in logs) and not any(refused.values()),
          '%s; the pilot answered on client(s) %s of %s; %d refusal row(s)'
          % (asked[0][1][:80] if asked else 'no comm (%s)' % (last.get('comm', '-'),), [k for k in sorted(logs) if started[k]] or '-',
             sorted(logs), sum(refused.values())))
    seen = []
    for t, l in listed:
        if not seen or seen[-1][1:] != (l['step'], l['objective']):
            seen.append((t, l['step'], l['objective']))
    check('objective', len(seen) >= 2, '%d objective(s) shown on client %d' % (len(seen), slot),
          ['tick %d step %s: %s' % row for row in seen[:6]])
    if solo:
        check('in sync', None, 'one X4 (--solo %d)' % solo)
    else:
        ok, first = sync_state(run_dir)
        hashes = {k: world_hashes(log) for k, log in logs.items()}
        common = sorted(set.intersection(*(set(h) for h in hashes.values()))) if hashes else []
        split = [t for t in common if len({hashes[k][t] for k in hashes}) > 1]
        check('in sync', ok and not split and bool(common),
              '%s; census at %d common tick(s), %d differ' % ('no desync' if ok else first[:160], len(common), len(split)),
              ['tick %d differs' % t for t in split[:3]])
    if end:
        report.note('player %d chain: %s' % (slot, end))
    return steps


def story_ledger(steps, run, players, slot, mode, commit, path=None):
    """The ledger (STORY_LEDGER): per players, slot and mode the last run's step results, and every run's line."""
    path = Path(path or STORY_LEDGER)
    try:
        ledger = json.loads(path.read_text(encoding='utf-8'))
    except (OSError, ValueError):
        ledger = {}
    key = '%dp-slot%d-%s' % (players, slot, mode)
    words = {name: ('n/a' if ok is None else 'pass' if ok else 'FAIL', detail) for name, (ok, detail) in steps.items()}
    entry = ledger.setdefault(key, {'runs': []})
    entry['last'] = {'run': str(run), 'commit': commit, 'steps': {n: list(words.get(n, ('-', 'not judged'))) for n in STORY_STEPS}}
    entry['runs'].append({'run': str(run), 'commit': commit, 'at': time.strftime('%Y-%m-%d %H:%M:%S'),
                          'passed': [n for n in STORY_STEPS if words.get(n, ('-',))[0] == 'pass']})
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(ledger, indent=1, sort_keys=True), encoding='utf-8')
    return ledger


def story_report(run, players, slot, to_sector=STORY_SECTOR, mode='factions', commit=None, solo=None, after_cadet=False):
    logs = client_logs(run)
    report = Report('Terran story as player %d (%s)' % (slot, run))
    common_checks(report, logs, run)
    steps = story_verdict(report, logs, players, slot, run, to_sector, solo, after_cadet)
    story_ledger(steps, Path(run).name, players, slot, mode + ('-continued' if after_cadet else ''), commit)
    print(report.text())
    save_report(run, report)
    return 1 if report.failed else 0


def cmd_story(args):
    """The Terran story for each player of --slots in turn (one session run each, the others sitting in their ships), at
    the session's 150 ms input delay (X4LS_NET_DELAY_MS, the emulated round trip)."""
    runner = Runner(args)
    dll, commit = parse_dll(args.gate_dll)
    repo = checkout(commit)
    end = int(args.minutes * 60 * 30)
    os.environ['X4LS_NET_DELAY_MS'] = str(args.net_delay)
    if getattr(args, 'save', None):     # a continued save of the cadet mission's end (a terran_cadet-M2-slotK milestone)
        sidecar = json.loads(Path(str(args.save).replace('.xml.gz', '.json')).read_text(encoding='utf-8'))
        players = int(sidecar.get('players') or args.players)
        code = 0
        for slot in [int(k) for k in str(args.slots).split(',') if k.strip()]:
            plan = lua(story_plans(players, slot, end, args.to_sector, after_cadet=True))
            sets = ['native_gate_ui_replay_script=' + plan] + census_sets(args.census_every) + list(args.set)
            overlay, snapshot = continue_session(repo, dll, args.save, SESSIONS / ('story-%s-%s-s%d-%dm%s' % (
                file_sha(dll)[:8], Path(args.save).stem.split('.')[0], slot, args.minutes, args.tag)), args.minutes, sets)
            run = runner.play(repo, overlay, snapshot, 'story-cont-s%d-%s' % (slot, time.strftime('%Y%m%d-%H%M%S')),
                              clients=players, timeout=int(args.minutes * 60 * 3 + 900))
            code = max(code, story_report(run, players, slot, args.to_sector, args.mode, commit, after_cadet=True))
            if not args.keep_logs:
                prune_run(run, runner.log)
        return code
    if getattr(args, 'hosted', None):
        session = hosted_session(args.hosted, args.players)
    else:
        session = SESSIONS / ('cadet-%dp-%s-%s' % (args.players, args.mode, (commit or 'here')[:8]))
    if not (session / 'session.json').exists():
        runner.held('one', lambda lock: fresh_session(repo, dll, args.players, session, args.minutes, display=args.display,
                                                       lanes=args.lanes, mode=args.mode))
    code = 0
    for slot in [int(k) for k in str(args.slots).split(',') if k.strip()]:
        if not 1 <= slot <= args.players:
            raise SystemExit('--slots %s: slots of 1..%d' % (args.slots, args.players))
        plan = lua(story_plans(args.players, slot, end, args.to_sector))
        sets = ['native_gate_ui_replay_script=' + plan] + census_sets(args.census_every) + list(args.set)
        overlay = session_overlay(repo, session, dll, SESSIONS / ('%s-story-s%d-%s-%dm%s' % (
            session.name, slot, file_sha(dll)[:8], args.minutes, args.tag)), args.players, args.minutes, sets, mode=args.mode)
        run = runner.play(repo, overlay, session / 'session-save.xml.gz', 'story-%dp-s%d-%s' % (args.players, slot, time.strftime('%Y%m%d-%H%M%S')),
                          clients=args.players, timeout=int(args.minutes * 60 * 3 + 900))
        code = max(code, story_report(run, args.players, slot, args.to_sector, args.mode, commit))
        if not args.keep_logs:
            prune_run(run, runner.log)
    return code

# ---------------------------------------------------------------------------------------------------------------------
# The chat (native_gate_chat.lua): its plan, the real keys on one window, the screenshots, the verdict.
CHAT_NAMES = ('Vex', 'Lior', 'Orin', 'Kael', 'Sura', 'Tamsin', 'Ivo', 'Neve')
CHAT_KEYS_AT = 700          # plan tick from which client 1's chat_look rows come every 30 ticks: the real keys go then
CHAT_TYPED = 'hi wasd m'    # typed with the box open: W A S D fly the ship and M opens the map when the box is closed
CHAT_ROW = re.compile(r'NATIVE_GATE CHAT tick=(\d+) slot=(\d+) kind=(\w+) name=(\S*) text=(\S*)')
CHAT_SHOWN = re.compile(r'NATIVE_GATE CHAT_SHOWN mode=(\w+)')
CHAT_INPUT = re.compile(r'NATIVE_GATE CHAT_INPUT (open|close|send) (?:by=(\S+)|chars=(\d+) ok=(\w+))')


def chat_hex(text):
    return 'hex:' + text.encode('utf-8').hex()


CHAT_MENU_AT = 1700          # plan tick at which player 1 opens the map and player 2 the Multiplayer session page


def chat_stages(players):
    """{plan tick of a screenshot: its name}: each after the lines of its stage and at least 8 s before the next stage
    begins (the driver reads the logs every few seconds)."""
    return {200 + 40 * players + 60: 'flight', 480: 'typing', 1300 + 40 * players + 60: 'foot',
            CHAT_MENU_AT + 100 + 40 * players + 60: 'menu', 2340: 'names'}


def chat_lines(players):
    """[(slot, kind, text)] every client must apply (the 'name' line's text is the name before)."""
    out = []
    for k in range(1, players + 1):
        name = CHAT_NAMES[k - 1]
        out.append((k, 'say', '%s here, flying. Hello everyone!' % name))
    out.append((1, 'say', 'Typing in the box: Enter sends, Esc closes.'))
    out.append((2, 'say', 'Got it, the box works. ✓ äöü'))
    for k in range(1, players + 1):
        out.append((k, 'say', '%s on foot now.' % CHAT_NAMES[k - 1]))
        out.append((k, 'say', '%s in a menu.' % CHAT_NAMES[k - 1]))
    out.append((1, 'me', 'waves to everyone'))
    out.append((2, 'name', CHAT_NAMES[1]))
    if players >= 3:
        out.append((3, 'say', 'Three of us, all in sync.'))
    return out


def chat_plan(slot, players):
    """One player's chat by the script ops of native_gate_chat.lua (ticks after the pilot window's start)."""
    name = CHAT_NAMES[slot - 1]
    plan = [[150, 'chat_look'], [200 + 40 * (slot - 1), 'chat', chat_hex('%s here, flying. Hello everyone!' % name), name]]
    if slot == 1:   # the edit box: opened, typed into, sent with Enter (the box's own path; the real keys come later)
        plan += [[420, 'chat_open'], [445, 'chat_type', chat_hex('Typing in the box: Enter sends, Esc closes.')], [540, 'chat_send'],
                 [CHAT_KEYS_AT, 'every', 30, CHAT_KEYS_AT + 330, [['chat_look']]]]
    if slot == 2:
        plan += [[600, 'chat', chat_hex('Got it, the box works. ✓ äöü')]]
    plan += [[1050, 'input', 'action', GET_UP_KEY, 0], [1300 + 40 * (slot - 1), 'chat', chat_hex('%s on foot now.' % name)]]
    if slot == 1:   # a menu: the mission manager (the map in its mission mode), closed again later
        plan += [[CHAT_MENU_AT, 'rc_mm', 'open'], [2160, 'chat_me', chat_hex('waves to everyone')], [2420, 'rc_mm', 'close']]
    if slot == 2:   # (its menu, the Multiplayer session page, opens by native_gate_mp_menu_test at the same tick)
        plan += [[2200, 'chat_name', chat_hex('%s the Second' % name)]]
    if slot == 3:
        plan += [[2240, 'chat', chat_hex('Three of us, all in sync.')]]
    plan += [[CHAT_MENU_AT + 100 + 40 * (slot - 1), 'chat', chat_hex('%s in a menu.' % name)]]
    plan += [[t, 'chat_look'] for t in sorted(chat_stages(players)) if t != 480 or slot == 1]
    return sorted(plan, key=lambda e: e[0])


def host_pids(host_log):
    """{client: pid} from the launcher's log ('client K: pid N')."""
    try:
        text = Path(host_log).read_text(encoding='utf-8', errors='replace')
    except OSError:
        return {}
    return {int(k): int(p) for k, p in re.findall(r'client (\d+): pid (\d+)', text)}


def chat_driver(players, shots, keys=False, log=print):
    """until() of a chat run: the screenshots of every window when client 1's log reaches each stage's chat_look, the real
    keys (keys=True) on client 1's window at the first chat_look of CHAT_KEYS_AT; the run ends after the last stage."""
    stages = chat_stages(players)
    state = {'seen': set(), 'keys': None, 'base': None, 'offset': 0, 'rest': b'', 'file': None, 'last': None}
    look = re.compile(rb'UI_REPLAY_SCRIPT tick=(\d+) op=chat_look ok=')

    def shoot(name, host_log):
        sys.path.insert(0, str(DEV))
        import station_walk_test
        for k, pid in sorted(host_pids(host_log).items()):
            path = Path(shots) / ('%s-client%d.png' % (name, k))
            try:
                if station_walk_test.window_shot(pid, path):
                    log('chat: screenshot %s' % path)
            except Exception as error:      # a picture is evidence, not part of the run
                log('chat: no screenshot of client %d (%s)' % (k, error))

    def press_keys(host_log):
        sys.path.insert(0, str(DEV))
        import ui_clicks
        pid = host_pids(host_log).get(1)
        if not pid:
            return 'no pid of client 1'
        before = ui_clicks.user32.GetForegroundWindow()
        FOCUS_HOLD.parent.mkdir(parents=True, exist_ok=True)
        FOCUS_HOLD.write_text('chat keys', encoding='utf-8')   # --never-focus gives the focus back 20 times a second
        try:
            done = [ui_clicks.key(pid, 0xbf)]                 # the chat key ('/' on a US keyboard: VK_OEM_2)
            time.sleep(0.6)
            for c in CHAT_TYPED:
                vk = 0x20 if c == ' ' else ord(c.upper())
                done.append(ui_clicks.key(pid, vk))
            time.sleep(0.4)
            done.append(ui_clicks.key(pid, 0x0d))             # Enter sends
            time.sleep(0.8)
            done.append(ui_clicks.key(pid, 0xdc))             # the second chat key (the backslash key on a US keyboard: VK_OEM_5)
            time.sleep(0.6)
            done.append(ui_clicks.key(pid, 0x1b))             # Esc closes
        finally:
            FOCUS_HOLD.unlink(missing_ok=True)
            if before:
                ui_clicks.front(before)                       # the window that was in front before
        return ', '.join(done)

    def until(logs, host_log=None):
        path = logs.get(1)
        if not path:
            return None
        try:
            st = os.stat(path)
            if host_log and st.st_mtime < os.stat(host_log).st_ctime - 2:
                return None                   # still the log of an earlier run on that profile
            if state['file'] not in (None, st.st_ino) or st.st_size < state['offset']:
                state.update(offset=0, rest=b'', base=None)   # X4 began the log anew
            state['file'] = st.st_ino
            with open(path, 'rb') as f:
                f.seek(state['offset'])
                data = state['rest'] + f.read(1 << 24)
                state['offset'] = f.tell()
        except OSError:
            return None
        *lines, state['rest'] = data.split(bytes([10]))
        for line in lines:
            m = look.search(line)
            if not m:
                continue
            tick = int(m.group(1))
            if state['base'] is None:
                state['base'] = tick - 150    # the plan's first look is at its tick 150 (chat_plan)
            plan = tick - state['base']
            for at, name in stages.items():
                if name not in state['seen'] and abs(plan - at) <= 3:
                    state['seen'].add(name)
                    shoot(name, host_log)
            if keys and state['keys'] is None and plan >= CHAT_KEYS_AT:
                shoot('keys-before', host_log)
                state['keys'] = press_keys(host_log)
                log('chat: real keys on client 1: %s' % state['keys'])
                time.sleep(1.5)
                shoot('keys-after', host_log)
        if len(state['seen']) == len(stages):
            state['last'] = state['last'] or time.time()
            if time.time() - state['last'] > 20:
                return 'every chat stage seen'
        return None
    return until


def chat_rows(log):
    """[(tick, slot, kind, name, text)] of the CHAT rows of a client's log."""
    sys.path.insert(0, str(ROOT / 'src'))
    from lockstep.launcher import chatlog
    out = []
    for line in read_lines(log):
        m = CHAT_ROW.search(line)
        if m:
            out.append((int(m.group(1)), int(m.group(2)), m.group(3), chatlog.text(m.group(4)), chatlog.text(m.group(5))))
    return out


def chat_verdict(report, logs, players, run_dir, keys=False):
    rows = {k: chat_rows(log) for k, log in logs.items()}
    first = rows[min(rows)] if rows else []
    differ = [k for k in rows if rows[k] != first]
    report.check('the same lines everywhere', bool(first) and not differ,
                 '%d CHAT row(s) on client %d; %s' % (len(first), min(rows) if rows else 0,
                                                      'clients %s differ' % differ if differ else 'every client the same, tick by tick'),
                 [('client %d' % k, rows[k][:2]) for k in differ[:2]])
    said = {(slot, kind, text) for _, slot, kind, name, text in first}   # a name change's text is the name before
    missing = [line for line in chat_lines(players) if line not in said]
    report.check('every planned line arrived', not missing, '%d of %d' % (len(chat_lines(players)) - len(missing), len(chat_lines(players))),
                 missing[:4])
    names = {slot: name for _, slot, kind, name, _ in first if kind == 'say'}
    want = {k: CHAT_NAMES[k - 1] for k in range(1, players + 1)}
    report.check('each player under its name', all(names.get(k) == n for k, n in want.items()),
                 ', '.join('player %d %s' % (k, names.get(k)) for k in sorted(want)))
    for k, log in sorted(logs.items()):
        text = list(read_lines(log))
        shown = {m.group(1) for line in text for m in [CHAT_SHOWN.search(line)] if m}
        errors = [line.split('NATIVE_GATE ', 1)[-1][:160] for line in text if 'CHAT_FRAME_ERROR' in line or 'CHAT_ERROR' in line]
        need = {'hud', 'input'} if k == 1 else {'hud'}
        report.check('client %d: the box drawn' % k, need <= shown and not errors,
                     'frames shown: %s; %d error row(s)' % (','.join(sorted(shown)) or '-', len(errors)), errors[:3])
        looks = [r for t, op, ok, r in script_rows(log, {'chat_look'}) if ok]
        foot = any(' firstperson=true' in r for r in looks)
        menus = sorted({m for r in looks for m in (re.search(r' menus=(\S+)', r).group(1).split(',') if re.search(r' menus=(\S+)', r) else [])
                        if m not in ('-', 'TopLevelMenu')})
        report.check('client %d: on foot and in a menu' % k, foot and (bool(menus) or k > 2),
                     'first person seen: %s; menus open at a look: %s' % (foot, ','.join(menus) or '-'))
    if keys and 1 in logs:
        text = list(read_lines(logs[1]))
        opened = [line for line in text if 'CHAT_INPUT open by=key' in line]
        typed = [r for r in first if r[1] == 1 and r[4] == CHAT_TYPED]
        report.check('player 1: the chat key and Enter', bool(opened) and bool(typed),
                     '%d open by the key; the typed line %s every client' % (len(opened), 'reached' if typed else 'did not reach'),
                     opened[:1] + [str(typed[:1])])
        report.check('player 1: the second chat key', len(opened) >= 2,
                     '%d opens by a key (the / key, then the \\ key)' % len(opened), opened[:2])
        looks = [(t, r) for t, op, ok, r in script_rows(logs[1], {'chat_look'}) if ok and t]
        base = looks[0][0] - 150 if looks else 0          # the plan's first look is at its tick 150
        while_open = [int(m.group(1)) for t, r in looks if t >= base + CHAT_KEYS_AT and ' input=true' in r
                      for m in [re.search(r' recorded=(\d+)', r)] if m]
        report.check('player 1: typing flies nothing', len(while_open) >= 1 and len(set(while_open)) == 1,
                     'the stock capture recorded %s while the box the key opened was open (%d look(s))' %
                     (sorted(set(while_open)) or 'no row', len(while_open)))
    chat_log = Path(run_dir) / 'chat.log'
    lines = chat_log.read_text(encoding='utf-8').splitlines() if chat_log.exists() else []
    report.check('chat.log in the run folder', len([l for l in lines if 'tick ' in l]) >= len(first) > 0,
                 '%d line(s) in %s' % (len(lines), chat_log))
    sync_verdict(report, logs, run_dir)


def chat_report(run, players, keys=False, shots=None):
    logs = client_logs(run)
    report = Report('the players’ chat (%s)' % run)
    common_checks(report, logs, run)
    chat_verdict(report, logs, players, run, keys)
    if shots:
        report.note('screenshots: %s' % shots)
    print(report.text())
    save_report(run, report)
    return 1 if report.failed else 0


CHAT_THREE = (('x4-a', 'x4-b', 'x4-d'), 4)   # three X4 while x4-c is the user's: profiles 45855..45857 of a+b, x4-d's slot


# ---------------------------------------------------------------------------------------------------------------------
# Player colours (native_gate_player_colours, players/player_colours.h): screenshots and rows.
COLOUR_STAGES = {330: 'flight', 450: 'target', 820: 'map', 960: 'done'}   # plan tick of a colour_look: its screenshot
COLOUR_STATUS = re.compile(r'armed=(\d+) set=(\d+) sets=(\d+) checks=(\d+) injected=(\d+) failed=(\d+) hud=(\d+) rel=(\d+) held=(\d+) map=(\d+) kept=(\d+) why=(\S+)')
COLOUR_SET = re.compile(r'PLAYER_COLOURS_SET tick=(\d+) slot=(\d+) objects=(\d+) codes=(\S+) set=(\d+)')


def colours_plan(slot, players):
    """One player's colour run (ticks after the pilot window's start): the ships put facing each other (every plan holds
    the fixture at the same tick), another player's ship as its target, the map open and zoomed to its ship."""
    if players == 2:
        face = [[200, 'slot_face', 2, 1, 300, 0]]
    else:   # three: a triangle of 300 m sides, every ship looking at its middle (each sees the other two 30 degrees aside)
        face = [[200, 'slot_face', 2, 1, 260, -150, 173, 0], [202, 'slot_face', 3, 1, 260, 150, 173, 0]]
    plan = [[150, 'colour_look']] + face + [[360, 'target_slot', 2 if slot == 1 else 1]]
    # the map as the mission manager opens it (rc_mm, the chat check's menu), its first-open question closed by map_zoom
    plan += [[600, 'rc_mm', 'open'], [700, 'map_zoom', 1500], [880, 'rc_mm', 'close']]
    plan += [[t, 'colour_look'] for t in sorted(COLOUR_STAGES)]
    return sorted(plan, key=lambda e: e[0])


def colours_driver(shots, log=print):
    """until() of a colour run: the screenshots of every window when client 1's log reaches each stage's colour_look;
    the run ends after the last stage."""
    state = {'seen': set(), 'base': None, 'offset': 0, 'rest': b'', 'file': None, 'last': None}
    look = re.compile(rb'UI_REPLAY_SCRIPT tick=(\d+) op=colour_look ok=')

    def shoot(name, host_log):
        sys.path.insert(0, str(DEV))
        import station_walk_test
        for k, pid in sorted(host_pids(host_log).items()):
            path = Path(shots) / ('%s-client%d.png' % (name, k))
            try:
                if station_walk_test.window_shot(pid, path):
                    log('colours: screenshot %s' % path)
            except Exception as error:      # a picture is evidence, not part of the run
                log('colours: no screenshot of client %d (%s)' % (k, error))

    def until(logs, host_log=None):
        path = logs.get(1)
        if not path:
            return None
        try:
            st = os.stat(path)
            if host_log and st.st_mtime < os.stat(host_log).st_ctime - 2:
                return None                   # still the log of an earlier run on that profile
            if state['file'] not in (None, st.st_ino) or st.st_size < state['offset']:
                state.update(offset=0, rest=b'', base=None)   # X4 began the log anew
            state['file'] = st.st_ino
            with open(path, 'rb') as f:
                f.seek(state['offset'])
                data = state['rest'] + f.read(1 << 24)
                state['offset'] = f.tell()
        except OSError:
            return None
        *lines, state['rest'] = data.split(bytes([10]))
        for line in lines:
            m = look.search(line)
            if not m:
                continue
            tick = int(m.group(1))
            if state['base'] is None:
                state['base'] = tick - 150    # the plan's first look is at its tick 150 (colours_plan)
            for at, name in COLOUR_STAGES.items():
                if name not in state['seen'] and abs(tick - state['base'] - at) <= 3:
                    state['seen'].add(name)
                    if name != 'done':
                        shoot(name, host_log)
        if len(state['seen']) == len(COLOUR_STAGES):
            state['last'] = state['last'] or time.time()
            if time.time() - state['last'] > 10:
                return 'every colour stage seen'
        return None
    return until


def colours_verdict(report, logs, players, run_dir):
    for k, log in sorted(logs.items()):
        text = list(read_lines(log))
        armed = [l.split('NATIVE_GATE ', 1)[-1][:200] for l in text if 'PLAYER_COLOURS_ARMED' in l or 'PLAYER_COLOURS_REFUSED' in l]
        report.check('client %d: armed' % k, bool(armed) and 'PLAYER_COLOURS_ARMED' in armed[-1], armed[-1] if armed else 'no arming row')
        looks = [(t, r) for t, op, ok, r in script_rows(log, {'colour_look'}) if ok]
        last = COLOUR_STATUS.search(looks[-1][1]) if looks else None
        if last:
            f = dict(zip(('armed', 'set', 'sets', 'checks', 'injected', 'failed', 'hud', 'rel', 'held', 'map', 'kept'), map(int, last.groups()[:11])))
            report.check('client %d: target system entries' % k, f['injected'] >= 1 and f['failed'] == 0,
                         'injected=%d failed=%d (getElapsedTime checks %d)' % (f['injected'], f['failed'], f['checks']))
            report.check('client %d: HUD, radar and map answers' % k, f['rel'] > 0 and f['map'] > 0,
                         'relation answers %d (held %d), map/radar answers %d (kept %d), set of %d' % (f['rel'], f['held'], f['map'], f['kept'], f['set']))
        else:
            report.check('client %d: HUD, radar and map answers' % k, False, 'no colour_look row with the status')
        sets = [m for l in text for m in [COLOUR_SET.search(l)] if m and m.group(5) == '1']
        codes = set()
        for m in sets:
            codes |= {int(c.split('=')[0]) for c in m.group(4).split(',') if '=' in c}
        others = set(range(1, players + 1)) - {k}
        report.check('client %d: every other player, never its own' % k, bool(sets) and others <= codes and k not in codes and (12 + k) not in codes,
                     'codes seen %s (want %s, never %d or %d)' % (sorted(codes) or '-', sorted(others), k, 12 + k))
        maps = [r for t, r in looks if '/map=' in r]
        if maps:
            report.note('client %d map lists: %s' % (k, ' '.join(p for p in maps[-1].split() if p.startswith('slot'))))
    sync_verdict(report, logs, run_dir)


def colours_report(run, players, shots=None):
    logs = client_logs(run)
    report = Report('every player in its own colour (%s)' % run)
    common_checks(report, logs, run)
    colours_verdict(report, logs, players, run)
    if shots:
        report.note('screenshots: %s' % shots)
    print(report.text())
    save_report(run, report)
    return 1 if report.failed else 0


def cmd_explore(args):
    """Player 1 explores, then player 2 explores the same route on the same cadet session (action_tests.py 'explore':
    by hand through the Asteroid Belt's jump gate into Getsu Fune, then on the autopilot); every difference between what
    player 1 got and what player 2 got is a row (explore_diff.py). FAIL on any difference or a failed run."""
    runner = Runner(args)
    dll, commit = parse_dll(args.gate_dll)
    repo = checkout(commit)
    session = SESSIONS / ('cadet-2p-%s' % (commit or 'here')[:8])
    name = 'explore-%s' % time.strftime('%Y%m%d-%H%M%S')
    out = WORK / 'results' / name
    out.mkdir(parents=True, exist_ok=True)

    def body(lock):
        if not (session / 'session.json').exists():
            fresh_session(repo, dll, 2, session, args.minutes, display=args.display, lanes=args.lanes)
        first = runner.locks.index if lock else args.first_profile
        if first is None:
            raise SystemExit('without --locks give --first-profile (the index of the profiles your slots own)')
        for k in (1, 2):
            cmd = [sys.executable, str(repo / 'tools/dev/action_tests.py'), 'run', 'explore', '--explorer', str(k), '--snapshot',
                   str(session / 'session-save.xml.gz'), '--session', str(session / 'session.json'), '--gate-dll', str(dll),
                   '--first-profile', str(first), '--lanes', str(runner.lane), '--display', str(args.display or 3)] +                   [x for s in args.set for x in ('--set', s)]
            done = subprocess.run(cmd, cwd=repo, capture_output=True, text=True)
            (out / ('explorer%d.txt' % k)).write_text(done.stdout + done.stderr, encoding='utf-8')
            runner.log('explore: player %d explored, exit %d' % (k, done.returncode))
        return out
    runner.held('two', body)
    diff = subprocess.run([sys.executable, str(repo / 'tools/dev/explore_diff.py'), str(out / 'explorer1.txt'), str(out / 'explorer2.txt')],
                          cwd=repo, capture_output=True, text=True)
    (out / 'diff.txt').write_text(diff.stdout + diff.stderr, encoding='utf-8')
    print(diff.stdout)
    print('explore: %s (%s)' % ('PASS' if diff.returncode == 0 else 'FAIL', out))
    return diff.returncode


def cmd_leave(args):
    """A player leaves the game from X4's Escape menu while the other plays on (action_tests.py 'leave' on the cadet session:
    player 2 in another cluster, Escape, Exit to main menu). FAIL on a FAIL row of the action test's report (its X4 not at the
    start menu, a crash line, the stayer out of sync) or a failed run."""
    runner = Runner(args)
    dll, commit = parse_dll(args.gate_dll)
    repo = checkout(commit)
    session = SESSIONS / ('cadet-2p-%s' % (commit or 'here')[:8])
    name = 'leave-%s' % time.strftime('%Y%m%d-%H%M%S')
    out = WORK / 'results' / name
    out.mkdir(parents=True, exist_ok=True)

    def body(lock):
        if not (session / 'session.json').exists():
            fresh_session(repo, dll, 2, session, args.minutes, display=args.display, lanes=args.lanes)
        first = runner.locks.index if lock else args.first_profile
        if first is None:
            raise SystemExit('without --locks give --first-profile (the index of the profiles your slots own)')
        cmd = [sys.executable, str(repo / 'tools/dev/action_tests.py'), 'run', 'leave', '--snapshot', str(session / 'session-save.xml.gz'),
               '--session', str(session / 'session.json'), '--gate-dll', str(dll), '--first-profile', str(first), '--lanes', str(runner.lane),
               '--display', str(args.display or 3)] + [x for s in args.set for x in ('--set', s)]
        done = subprocess.run(cmd, cwd=repo, capture_output=True, text=True)
        (out / 'leave.txt').write_text(done.stdout + done.stderr, encoding='utf-8')
        runner.log('leave: exit %d' % done.returncode)
        return done.returncode
    code = runner.held('two', body)
    verdict = leave_verdict(code, (out / 'leave.txt').read_text(encoding='utf-8', errors='replace'))
    print('leave: %s (%s)' % (verdict, out))
    return 0 if verdict == 'PASS' else 1


def leave_verdict(code, text):
    """PASS only when the action test ended 0 and its report holds no FAIL row (a row: 'name  FAIL  ...')."""
    if code != 0 or re.search(r'^\S+\s+FAIL\b', text, re.M):
        return 'FAIL'
    return 'PASS' if re.search(r'^\S+\s+ok\b', text, re.M) else 'FAIL'


def cmd_colours(args):
    """Every other player in its own colour on the cadet session, with screenshots. One queue line holds the slots for
    both: the session's capture (one X4, made once per player count) and the run."""
    runner = Runner(args)
    if args.players >= 3 and args.three_with_d and runner.locks:
        runner.locks.three = CHAT_THREE
    dll, commit = parse_dll(args.gate_dll)
    repo = checkout(commit)
    session = SESSIONS / ('cadet-%dp-%s' % (args.players, (commit or 'here')[:8]))
    name = 'colours-%dp-%s' % (args.players, time.strftime('%Y%m%d-%H%M%S'))
    shots = WORK / 'results' / name
    shots.mkdir(parents=True, exist_ok=True)

    def body(lock):
        if not (session / 'session.json').exists():
            fresh_session(repo, dll, args.players, session, args.minutes, display=args.display, lanes=args.lanes)
        plan = lua([colours_plan(k, args.players) for k in range(1, args.players + 1)])
        sets = ['native_gate_ui_replay_script=' + plan] + census_sets(args.census_every) + list(args.set)
        overlay = session_overlay(repo, session, dll, SESSIONS / ('%s-colours-%s-%dm%s' % (session.name, file_sha(dll)[:8], args.minutes,
                                                                                                   args.tag)), args.players, args.minutes, sets)
        if lock:
            first, allowed = runner.locks.index, lock_profiles(runner.locks.held)
        else:
            first, allowed = args.first_profile, None
        if first is None:
            raise SystemExit('without --locks give --first-profile (the index of the profiles your slots own)')
        return play(repo, overlay, session / 'session-save.xml.gz', runner.lane, name, first, clients=args.players, log=runner.log,
                    timeout=int(args.minutes * 60 * 3 + 900), allowed=allowed, until=colours_driver(shots, log=runner.log))
    run = runner.held('three' if args.players >= 3 else 'two', body)
    code = colours_report(run, args.players, shots=shots)
    if not args.keep_logs:
        prune_run(run, runner.log)
    return code


COMPANY_LOOKS = (150, 900, 1800)   # ticks of the companies check's reads (company_look on every client)


def companies_plan(slot, players, end=None):
    """One player's own-companies run: what its menus see of its own company and of the other players' (company_look,
    scoped), at fixed ticks and every 1,800 ticks to the end."""
    ticks = sorted(set(COMPANY_LOOKS) | set(range(3600, int(end or 0), 1800)))
    return [[t, 'company_look'] for t in ticks]


def company_rows(log):
    """{tick: {field: value}} of a client's company_look rows."""
    out = {}
    for tick, _, ok, result in script_rows(log, {'company_look'}):
        out[tick] = dict(x.split('=', 1) for x in result.split() if '=' in x) if ok else {'error': result}
    return out


def companies_verdict(report, logs, players):
    """Own companies: each client's money is its own slot's account, its ships and stations are its own, every other
    player's ship is not 'mine' and names that player's company."""
    for k, log in sorted(logs.items()):
        looks = company_rows(log)
        if not looks:
            report.check('company %d' % k, False, 'no company_look row in client %d' % k)
            continue
        tick = max(looks)
        row = looks[tick]
        report.note('client %d at %d: %s' % (k, tick, ' '.join('%s=%s' % kv for kv in sorted(row.items()))))
        own = row.get('acct%d' % k)
        if own not in (None, '-'):
            report.check('money %d' % k, row.get('money') == own, "client %d's money %s, its account %s" % (k, row.get('money'), own))
        others = [(j, row.get('slot%d' % j, '')) for j in range(1, players + 1) if j != k]
        report.check('others not owned %d' % k, not any('|mine=true' in o for _, o in others),
                     "client %d: %s" % (k, '; '.join('player %d %s' % (j, o) for j, o in others)))


def companies_report(run, players):
    logs = client_logs(run)
    report = Report('own companies (%s)' % run)
    common_checks(report, logs, run)
    companies_verdict(report, logs, players)
    sync_verdict(report, logs, run)
    print(report.text())
    save_report(run, report)
    return 1 if report.failed else 0


def cmd_companies(args):
    """Own companies (factions mode) on a session of the hosted games' start: every player's own money, property and
    the other players' as another company's, read by each client's menus. One queue line holds the slots for both: the
    session's capture (one X4, made once per player count) and the run."""
    runner = Runner(args)
    if args.players >= 3 and args.three_with_d and runner.locks:
        runner.locks.three = CHAT_THREE
    dll, commit = parse_dll(args.gate_dll)
    repo = checkout(commit)
    starts = ''.join('-%s' % x.replace('x4ep1_gamestart_', '').replace('=', '') for x in args.start)
    session = SESSIONS / ('companies-%s-%dp%s-%s' % (args.mode, args.players, starts, (commit or 'here')[:8]))
    name = 'companies-%dp-%s' % (args.players, time.strftime('%Y%m%d-%H%M%S'))
    end = int(args.minutes * 60 * 30)

    def body(lock):
        if not (session / 'session.json').exists():
            fresh_session(repo, dll, args.players, session, args.minutes, display=args.display, lanes=args.lanes,
                          base_start=args.base_start, mode=args.mode, omit=[x for x in args.omit.split(',') if x], starts=args.start)
        plan = lua([companies_plan(k, args.players, end) for k in range(1, args.players + 1)])
        sets = ['native_gate_ui_replay_script=' + plan] + census_sets(args.census_every) + list(args.set)
        overlay = session_overlay(repo, session, dll, SESSIONS / ('%s-run-%s-%dm%s' % (session.name, file_sha(dll)[:8], args.minutes,
                                                                                           args.tag)), args.players, args.minutes, sets, mode=args.mode)
        if lock:
            first, allowed = runner.locks.index, lock_profiles(runner.locks.held)
        else:
            first, allowed = args.first_profile, None
        if first is None:
            raise SystemExit('without --locks give --first-profile (the index of the profiles your slots own)')
        return play(repo, overlay, session / 'session-save.xml.gz', runner.lane, name, first, clients=args.players, log=runner.log,
                    timeout=int(args.minutes * 60 * 3 + 900), allowed=allowed)
    run = runner.held('three' if args.players >= 3 else 'two', body)
    code = companies_report(run, args.players)
    if not args.keep_logs:
        prune_run(run, runner.log)
    return code


def cmd_chat(args):
    """The chat both ways in flight, in the open box, on foot and in a menu, on the cadet session; screenshots. One queue
    line holds the slots for both: the session's capture (one X4, made once per player count) and the run."""
    runner = Runner(args)
    if args.players >= 3 and args.three_with_d and runner.locks:
        runner.locks.three = CHAT_THREE
    dll, commit = parse_dll(args.gate_dll)
    repo = checkout(commit)
    session = SESSIONS / ('cadet-%dp-%s' % (args.players, (commit or 'here')[:8]))
    name = 'chat-%dp-%s' % (args.players, time.strftime('%Y%m%d-%H%M%S'))
    shots = WORK / 'results' / name
    shots.mkdir(parents=True, exist_ok=True)

    def body(lock):
        if not (session / 'session.json').exists():
            fresh_session(repo, dll, args.players, session, args.minutes, display=args.display, lanes=args.lanes)
        plan = lua([chat_plan(k, args.players) for k in range(1, args.players + 1)])
        sets = (['native_gate_ui_replay_script=' + plan, "native_gate_mp_menu_test={slot='p2',tick=%d}" % (40 + CHAT_MENU_AT)] +
                census_sets(args.census_every) + list(args.set))
        overlay = session_overlay(repo, session, dll, SESSIONS / ('%s-chat-%s-%dm%s' % (session.name, file_sha(dll)[:8], args.minutes,
                                                                                             args.tag)), args.players, args.minutes, sets)
        if lock:
            first, allowed = runner.locks.index, lock_profiles(runner.locks.held)
        else:
            first, allowed = args.first_profile, None
        if first is None:
            raise SystemExit('without --locks give --first-profile (the index of the profiles your slots own)')
        return play(repo, overlay, session / 'session-save.xml.gz', runner.lane, name, first, clients=args.players, log=runner.log,
                    timeout=int(args.minutes * 60 * 3 + 900), allowed=allowed, until=chat_driver(args.players, shots, keys=args.keys, log=runner.log))
    run = runner.held('three' if args.players >= 3 else 'two', body)
    code = chat_report(run, args.players, keys=args.keys, shots=shots)
    if not args.keep_logs:
        prune_run(run, runner.log)
    return code

# ---------------------------------------------------------------------------------------------------------------------
# The chat's death lines (native_gate_chat.lua M.death_frame): real deaths by X4's own enemies and Tides of Avarice's Tide.
DEATH_NAMES = ('Vex', 'Lior', 'Orin')
DEATH_XENON = 'ship_xen_s_fighter_02_a_macro'     # X4's Xenon M (its own name, "M", owner Xenon)
DEATH_HULL = 5                                     # the victim's hull percentage before the enemies or the Tide come
# (slot, fixture tick, the sector its ship is first put in (the hostile op's WARP), Xenon heavy fighters) of each death:
# Windfall IV (in Windfall I, 27 Nov, the Xenon chased the sector's own ships and never the player's), and last the
# Tide's, Avarice I without enemies. The Tide is asked for at DEATH_TIDE: its warning comes after X4's 57 s transition
# and the wave about 60 s later (27 Nov: op at 2870, wave at 6500), so player 2 is put there shortly before.
DEATH_TIDE = 200
DEATH_STAGES = ((2, 300, 'cluster_503_sector001_macro', 3), (1, 1500, 'cluster_503_sector001_macro', 3),
                (2, 3000, 'cluster_500_sector001_macro', 0))
DEATH_EXPECT = ((2, 'ship', 'Xenon'), (1, 'ship', 'Xenon'), (2, 'tide', None))   # (slot, cause, the killer's owner) in order
DEATH_ROW = re.compile(r'NATIVE_GATE CHAT_EVENT tick=(\d+) kind=died slot=(\d+) name=(\S*) cause=(\w+) by=(\d+) lost=(\w+) text=(\S*)')
DEATH_FACTS = re.compile(r'NATIVE_GATE CHAT_DEATH (.*)$')


def death_fixtures():
    """The rows every client's plan holds at the same tick (fixtures: each client's MD runs them at that step): each
    victim's ship put in its stage's sector with Xenon heavy fighters ahead of it (X4's own names: NAME ''), its hull
    lowered, and for the last stage the Tide."""
    rows = [[DEATH_TIDE, 'tide']]
    for slot, at, sector, count in DEATH_STAGES:
        rows.append([at, 'hostile', slot, '', 'xenon', DEATH_XENON, 1500, count, None, sector])
        rows.append([at + 120, 'hull_set', slot, DEATH_HULL])
    return rows


def death_plan(slot, players):
    """One player's plan: its chat name, a look now and then; the shared fixtures."""
    own = [[150, 'chat_look'], [160 + 10 * slot, 'chat_name', chat_hex(DEATH_NAMES[slot - 1] if slot <= len(DEATH_NAMES) else 'P%d' % slot)]]
    own += [[t, 'chat_look'] for t in range(600, 5400, 600)]
    return sorted(own + death_fixtures(), key=lambda e: e[0])


def death_rows(log):
    """[(tick, slot, cause, by, lost, text)] of the death lines a client applied."""
    sys.path.insert(0, str(ROOT / 'src'))
    from lockstep.launcher import chatlog
    out = []
    for line in read_lines(log):
        m = DEATH_ROW.search(line)
        if m:
            out.append((int(m.group(1)), int(m.group(2)), m.group(4), int(m.group(5)), m.group(6) == 'true', chatlog.text(m.group(7))))
    return out


def death_facts(log):
    """The CHAT_DEATH rows (the facts each line came from: X4's kill method and killer, the cause's tick, the sector)."""
    return [m.group(1) for line in read_lines(log) for m in [DEATH_FACTS.search(line)] if m]


def death_driver(shots, log=print, expect=len(DEATH_EXPECT)):
    """until() of a death run: screenshots of every window 1.5 s after each death line in client 1's log; the run ends
    20 s after the expected number of lines."""
    state = {'seen': 0, 'offset': 0, 'rest': b'', 'file': None, 'last': None}
    row = re.compile(rb'NATIVE_GATE CHAT_EVENT tick=(\d+) kind=died slot=(\d+)')

    def shoot(name, host_log):
        sys.path.insert(0, str(DEV))
        import station_walk_test
        for k, pid in sorted(host_pids(host_log).items()):
            path = Path(shots) / ('%s-client%d.png' % (name, k))
            try:
                if station_walk_test.window_shot(pid, path):
                    log('death: screenshot %s' % path)
            except Exception as error:      # a picture is evidence, not part of the run
                log('death: no screenshot of client %d (%s)' % (k, error))

    def until(logs, host_log=None):
        path = logs.get(1)
        if not path:
            return None
        try:
            st = os.stat(path)
            if host_log and st.st_mtime < os.stat(host_log).st_ctime - 2:
                return None
            if state['file'] not in (None, st.st_ino) or st.st_size < state['offset']:
                state.update(offset=0, rest=b'')
            state['file'] = st.st_ino
            with open(path, 'rb') as f:
                f.seek(state['offset'])
                data = state['rest'] + f.read(1 << 24)
                state['offset'] = f.tell()
        except OSError:
            return None
        *lines, state['rest'] = data.split(bytes([10]))
        for line in lines:
            m = row.search(line)
            if m:
                state['seen'] += 1
                time.sleep(1.5)
                shoot('death%d-tick%s-slot%s' % (state['seen'], m.group(1).decode(), m.group(2).decode()), host_log)
        if state['seen'] >= expect:
            state['last'] = state['last'] or time.time()
            if time.time() - state['last'] > 20:
                return 'every expected death line seen'
        return None
    return until


def death_verdict(report, logs, run_dir):
    rows = {k: death_rows(log) for k, log in logs.items()}
    first = rows[min(rows)] if rows else []
    differ = [k for k in rows if rows[k] != first]
    report.check('the same death lines everywhere', bool(first) and not differ,
                 '%d death line(s) on client %d; %s' % (len(first), min(rows) if rows else 0,
                                                        'clients %s differ' % differ if differ else 'every client the same, tick by tick'),
                 [('client %d' % k, rows[k][:3]) for k in differ[:2]])
    for tick, slot, cause, by, lost, text in first:
        report.note('tick %d, player %d: %s (cause %s)' % (tick, slot, text, cause))
    facts = {k: death_facts(log) for k, log in logs.items()}
    fdiffer = [k for k in facts if facts[k] != facts[min(facts)]] if facts else []
    report.check('the same facts everywhere (kill method, killer, tick)', bool(facts) and not fdiffer,
                 '%d CHAT_DEATH row(s) per client' % len(facts.get(min(facts), [])) if facts else 'no client',
                 facts.get(min(facts), [])[:4] if facts else ())
    at = 0
    for slot, cause, owner in DEATH_EXPECT:
        found = next(((i, r) for i, r in enumerate(first[at:], at) if r[1] == slot and r[2] == cause and
                      (owner is None or owner in r[5])), None)
        name = 'player %d: %s' % (slot, 'killed by the Tide' if cause == 'tide' else 'killed by an enemy ship (%s)' % owner)
        report.check(name, found is not None, found[1][5] if found else 'no such line after the earlier ones (lines: %s)' %
                     ['%d/%d/%s' % (r[0], r[1], r[2]) for r in first], [f for f in facts.get(min(facts), []) if ' slot=%d ' % slot in f][:3]
                     if not found and facts else ())
        if found:
            at = found[0] + 1
    chat_log = Path(run_dir) / 'chat.log'
    lines = chat_log.read_text(encoding='utf-8').splitlines() if chat_log.exists() else []
    report.check('chat.log has the death lines', bool(first) and all(any(r[5] in l for l in lines) for r in first),
                 '%d line(s) in %s' % (len(lines), chat_log))
    sync_verdict(report, logs, run_dir)


def death_report(run, shots=None):
    logs = client_logs(run)
    report = Report('the chat’s death lines (%s)' % run)
    common_checks(report, logs, run)
    death_verdict(report, logs, run)
    if shots:
        report.note('screenshots: %s' % shots)
    print(report.text())
    save_report(run, report)
    return 1 if report.failed else 0


def cmd_death(args):
    """Real deaths on the cadet session: player 2's ship by Xenon fighters, player 1's, then player 2's again by the
    Tide in Avarice I; every client's death lines compared, screenshots at each. One queue line holds the slots for the
    session's capture (made once per player count) and the run."""
    runner = Runner(args)
    dll, commit = parse_dll(args.gate_dll)
    repo = checkout(commit)
    session = SESSIONS / ('cadet-%dp-%s' % (args.players, (commit or 'here')[:8]))
    name = 'death-%dp-%s' % (args.players, time.strftime('%Y%m%d-%H%M%S'))
    shots = WORK / 'results' / name
    shots.mkdir(parents=True, exist_ok=True)

    def body(lock):
        if not (session / 'session.json').exists():
            fresh_session(repo, dll, args.players, session, args.minutes, display=args.display, lanes=args.lanes)
        plan = lua([death_plan(k, args.players) for k in range(1, args.players + 1)])
        sets = ['native_gate_ui_replay_script=' + plan] + census_sets(args.census_every) + list(args.set)
        overlay = session_overlay(repo, session, dll, SESSIONS / ('%s-death-%s-%dm%s' % (session.name, file_sha(dll)[:8], args.minutes,
                                                                                              args.tag)), args.players, args.minutes, sets)
        if lock:
            first, allowed = runner.locks.index, lock_profiles(runner.locks.held)
        else:
            first, allowed = args.first_profile, None
        if first is None:
            raise SystemExit('without --locks give --first-profile (the index of the profiles your slots own)')
        return play(repo, overlay, session / 'session-save.xml.gz', runner.lane, name, first, clients=args.players, log=runner.log,
                    timeout=int(args.minutes * 60 * 3 + 900), allowed=allowed, until=death_driver(shots, log=runner.log))
    run = runner.held('two', body)
    code = death_report(run, shots=shots)
    if not args.keep_logs:
        prune_run(run, runner.log)
    return code


def suit_report(run, solo=None):
    logs = client_logs(run)
    report = Report('spacesuit beside the ship (%s)' % run)
    common_checks(report, logs, run)
    suit = [(k, t, r) for k, log in sorted(logs.items()) for t, op, ok, r in script_rows(log, {'suit_out'})]
    report.check('the suit-out ran', bool(suit) and all(r.startswith('zone=') for _, _, r in suit),
                 '; '.join('client %d tick %d: %s' % x for x in suit[:2]) or 'no suit_out row')
    sync_verdict(report, logs, run, solo)
    split = first_part_split(logs)
    if split:
        report.note('first tick whose digest parts differ: %d (%s)' % (split[0], ' '.join(split[1])))
    if report.failed:
        for line in census_diff(run):
            report.note('census: ' + line)
    print(report.text())
    save_report(run, report)
    return 1 if report.failed else 0


class Watch:
    """The rows a run waits for, read incrementally from the clients' growing logs: found(name, slot) when that client's
    log has a MILESTONE reached row of that name. A profile's log of an earlier run (written before `since`) is not
    read; a log that X4 started anew (another file, or shorter than what was read) is read from its start again (live:
    the previous run's longer log on that profile was read to its end first, so the new log's M1 rows were never read
    and two runs went on to their time)."""

    def __init__(self):
        self.offsets, self.found, self.rest, self.files = {}, {}, {}, {}

    def forget(self, k):
        self.offsets.pop(k, None)
        self.rest.pop(k, None)
        for seen in self.found.values():
            seen.pop(k, None)

    def read(self, logs, since=None):
        for k, path in logs.items():
            try:
                st = os.stat(path)
                if since and st.st_mtime < since:
                    continue                  # still the log of an earlier run on that profile
                if self.files.get(k) not in (None, st.st_ino) or st.st_size < self.offsets.get(k, 0):
                    self.forget(k)
                self.files[k] = st.st_ino
                with open(path, 'rb') as f:
                    f.seek(self.offsets.get(k, 0))
                    data = self.rest.get(k, b'') + f.read(1 << 24)
                    self.offsets[k] = f.tell()
            except OSError:
                continue
            *lines, self.rest[k] = data.split(bytes([10]))
            for line in lines:
                m = re.search(rb'MILESTONE reached name=(\S+)', line)
                if m:
                    self.found.setdefault(m.group(1).decode(), {})[k] = time.time()


RELAY_DESYNC = re.compile(rb'relay: NATIVE_GATE DESYNC ')


def milestones_done(slots, clients, settle=120):
    """until() for a satellite run: every slot's M1 on every client's log, then `settle` seconds more (a census after it).
    A session the relay found split ends as well once every slot's M1 is in on its own client and `settle` seconds
    passed (on another client it may never come: that world went its own way, and the in-sync check fails anyway)."""
    watch = Watch()
    state = {'split': False}

    def until(logs, host_log=None):
        since = None
        if host_log:                          # the launcher's log is made when the run starts
            try:
                since = os.stat(host_log).st_ctime - 2
            except OSError:
                since = None
        watch.read(logs, since)
        names = ['terran_cadet-M1-slot%d' % k for k in slots]
        if all(len(watch.found.get(n, {})) >= clients for n in names):
            last = max(t for n in names for t in watch.found[n].values())
            if time.time() - last >= settle:
                return 'every M1 on every client'
            return None
        if not state['split'] and host_log:
            try:
                state['split'] = bool(RELAY_DESYNC.search(Path(host_log).read_bytes()))
            except OSError:
                pass
        own = [watch.found.get(n, {}).get(k) for k, n in zip(slots, names)]
        if state['split'] and all(own) and time.time() - max(own) >= settle:
            return 'the session split; every M1 on its own client'
        return None
    return until


def satellite_report(run, players, solo=None):
    logs = client_logs(run)
    report = Report('first mission to the satellite (%s)' % run)
    common_checks(report, logs, run)
    satellite_verdict(report, logs, players, run, solo)
    missions_verdict(report, logs, None, fresh=True)
    split = first_part_split(logs)
    if split:
        report.note('first tick whose digest parts differ: %d (%s)' % (split[0], ' '.join(split[1])))
    if not solo and not sync_state(run)[0]:
        for line in census_diff(run):
            report.note('census: ' + line)
    print(report.text())
    save_report(run, report)
    return 1 if report.failed else 0


def cmd_report(args):
    if args.kind == 'perf':
        # NAME=RUN groups (the same name: repeats of one build, merged); without names the first run is the candidate
        profiles, variants, named = {}, [], []
        for i, spec in enumerate(map(str, args.runs)):
            name, sep, run = spec.partition('=')
            if not sep or len(name) > 40 or ':' in name:
                name, run = ('candidate' if i == 0 else 'baseline%d' % i), spec
            named.append((name, Path(run)))
        if not any(n == 'candidate' for n, _ in named) or len({n for n, _ in named}) < 2:
            raise SystemExit('report perf [candidate=]RUN [NAME=]RUN ...: a candidate and at least one other build')
        slots = sorted({k for _, run in named for k in client_logs(run)})
        for name, run in named:
            if name not in [v[0] for v in variants]:
                variants.append((name, run, None, ()))
            kept = Path(run) / 'release-check-profile.json'
            if not client_logs(run) and kept.exists():          # a pruned run: the profile its series kept
                for k, profile in json.loads(kept.read_text(encoding='utf-8')).items():
                    if profile.get('tick_hz') is None:            # a profile kept from before the tick rate
                        profile['tick_hz'] = run_tick_hz(run)
                    profiles.setdefault((name, int(k)), []).append(shown_figures(profile))
                    slots = sorted(set(slots) | {int(k)})
                continue
            for k, log in client_logs(run).items():
                profiles.setdefault((name, k), []).append(perf_profile(log, run, args.skip))
        return perf_summary(profiles, variants, slots, args.tolerance, judge_map(args), pace_map(args), args.beside_other_x4)
    code = 0
    for run in args.runs:
        players = args.players or len(client_logs(run)) or 2
        solo = None
        try:
            solo = json.loads((Path(run) / 'summary.json').read_text(encoding='utf-8')).get('solo')
        except (OSError, ValueError):
            pass
        if args.kind == 'missions':
            code = max(code, missions_report(run, args.offer, players, solo))
        elif args.kind == 'story':
            code = max(code, story_report(run, players, args.slot, args.to_sector, solo=solo, after_cadet=args.after_cadet))
        else:
            code = max(code, satellite_report(run, players, solo))
    return code


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest='command', required=True)

    def common(p):
        p.add_argument('--set', action='append', default=[], metavar='native_gate_KEY=VALUE', help='more session settings')
        p.add_argument('--tag', default='', help='a name part of the sessions this run makes (a variant with --set)')
        p.add_argument('--lanes', default='C:/x4ls-lanes-relcheck', help="the clients' game views (default C:/x4ls-lanes-relcheck)")
        p.add_argument('--display', type=int, default=3, help='the monitor of the windows (default 3)')
        p.add_argument('--size', default='960x540')
        p.add_argument('--locks', action='store_true', help='take this PC\'s slots by C:/x4ls-locks (and wait for them)')
        p.add_argument('--lock-name', default='X4-Multiplayer-%s' % ROOT.name.split('-')[-1], help='the name in owner.txt and want-both.txt')
        p.add_argument('--lock-what', default='release check')
        p.add_argument('--lock-slots', default='', help='the slots this run may take, e.g. a,b (default: all four)')
        p.add_argument('--beside-user', action='store_true',
                       help='x4-a and x4-b may be taken while USER-PLAYING.txt exists (only when the coordinator has opened them)')
        p.add_argument('--first-profile', type=int, help='without --locks: X4LS_FIRST_PROFILE of the profiles this run may use')
        p.add_argument('--tolerance', type=float, default=TOLERANCE, help='how much slower fails (default 0.10)')
        p.add_argument('--min-free-gb', type=float, default=MIN_FREE_GB, help='no run starts below this free space (default 8)')
        p.add_argument('--keep-logs', action='store_true', help="keep a run's raw X4 logs and saves after its verdict")
        p.add_argument('--skip-queue', action='store_true', help='a one-slot run does not wait behind queued pairs (when the coordinator says so)')
        p.add_argument('--during-priority', action='store_true',
                       help="a run the showcase asked for: it may start under the user's PRIORITY (PROFILES.txt); a showcase one-turn PRIORITY still holds it")
        p.add_argument('--clients-normal', action='store_true',
                       help='the clients at normal priority: a recorded showcase take only (checks keep them below normal)')

    def continued(p, required=True):
        p.add_argument('--save', type=Path, required=required, help='the save to continue (a periodic, a person\'s or a milestone save)')
        p.add_argument('--session', type=Path, help='its session.json (a save without a sidecar)')
        p.add_argument('--recipe', type=Path, help='a folder with its play-recipe.json (a save without a sidecar)')

    perf = sub.add_parser('perf', help='the candidate against baseline builds on the same session and play')
    for p in (perf,):
        p.add_argument('--candidate', required=True, help='the gate DLL (DLL@COMMIT: from that commit\'s tree; default this checkout)')
        p.add_argument('--baseline', action='append', default=[], help='[NAME=]DLL@COMMIT of a baseline release (repeat for more)')
        p.add_argument('--solo', type=int, help='one X4 for this slot (default: every slot, one X4 each)')
        p.add_argument('--minutes', type=float, default=6)
        p.add_argument('--repeat', type=int, default=1, help='runs per build, interleaved (default 1)')
        p.add_argument('--ablate', default='', help="session keys (without native_gate_) to turn off in extra candidate runs; 'new': %s" % ','.join(NEW_MODULES))
        p.add_argument('--ablate-repeat', type=int, default=1, help='rounds of --repeat that include the --ablate runs (default 1)')
        p.add_argument('--with', dest='with_keys', default='', help='opt-in session keys (without native_gate_) to turn on in extra '
                       'candidate runs (native_gate_KEY=true; every round of --repeat): the cost of that module, the other way round')
        p.add_argument('--sample-ms', type=int, default=0, help='native_gate_sample_profile period (0: off)')
        p.add_argument('--plan-lua', help='a file with the ui replay script of every slot (a Lua table) instead of the perf flight plan')
        p.add_argument('--beside-other-x4', action='store_true', help='run and judge although other X4 run on the PC (reported '
                       'only; without it a run waits up to 10 min for them, then refuses, and a run they ran beside does not count: exit 2)')
        judging(p)
        continued(p)
        common(p)
    missions = sub.add_parser('missions', help='the mission manager per player on a continued save')
    missions.add_argument('--gate-dll', required=True)
    missions.add_argument('--players', type=int, default=2)
    missions.add_argument('--solo', type=int)
    missions.add_argument('--minutes', type=float, default=14, help='default 14 (the Terran story offers by a ten-minute timer)')
    missions.add_argument('--offer', default='Defenders', help='a part of the story offer\'s name (default Defenders)')
    continued(missions)
    common(missions)
    sat = sub.add_parser('satellite', help='every player on the cadet start flies its first chapter (M1)')
    sat.add_argument('--gate-dll', required=True)
    sat.add_argument('--players', type=int, default=2)
    sat.add_argument('--solo', type=int)
    sat.add_argument('--minutes', type=float, default=20)
    sat.add_argument('--plan', choices=('satellite', 'suit', 'film', 'film2p'), default='satellite',
                     help='satellite: every player flies the cadet chapter 1; suit: one player gets out in the spacesuit and floats beside its ship; '
                          'film: slots 1 and 2 repair at --film-at at once, slot 3 watches both (no verdict: a showcase take)')
    sat.add_argument('--film-at', type=int, default=7500, help='film: the tick at which both players get up at the repair objective')
    sat.add_argument('--film-watch-until', type=int, help='film: the last tick at which the watcher tries its placement (default film-at - 360)')
    sat.add_argument('--film-spot', metavar='X,Y,Z', help='film2p: where slot 1\'s suit is put, metres from slot 2\'s satellite in the zone\'s axes '
                     '(default -45,10,-12: 45 m from the side; it looks halfway between that satellite and its suit)')
    sat.add_argument('--suit-slot', type=int, default=1)
    sat.add_argument('--continue-at', type=int, default=0,
                     help='through a continue: slot 1 saves at this tick of a run where nobody flies, then every player flies the '
                          'chapter in the continue of that save (0: one fresh run, as before; 1500 is before every approach)')
    sat.add_argument('--second-continue-at', type=int, default=0,
                     help='with --continue-at: slot 1 saves again at this tick of the continued run, and a third run continues that save')
    sat.add_argument('--capture-skips-queue', action='store_true',
                     help='the session capture (one slot, a few minutes) does not wait behind queued pairs (when the coordinator allows it)')
    sat.add_argument('--census-every', type=int, default=0, help='a census every N ticks in one step, the last 16 records, digest parts (a split named)')
    sat.add_argument('--hosted', metavar='DIR', help='a made session of the cadet start instead of one made here: e.g. a '
                     'hosted game\'s (<kit>/sessions/host-x4ep1_gamestart_terran1-<N>p-coop-<dll>-n)')
    common(sat)
    story = sub.add_parser('story', help="one player at a time plays the Terran story as a person does: the cadet mission, the "
                           "flight to a Terran sector, the story's first offer taken and its first chapter (a ledger of each step)")
    story.add_argument('--gate-dll', required=True)
    story.add_argument('--players', type=int, default=2)
    story.add_argument('--slots', default='2,1', help='the players who play it, one run each (default 2,1)')
    story.add_argument('--mode', choices=('coop', 'factions'), default='factions', help="the session's companies (a hosted game's 'own': factions)")
    story.add_argument('--minutes', type=float, default=60)
    story.add_argument('--net-delay', type=int, default=150, help='emulated round trip in ms (X4LS_NET_DELAY_MS)')
    story.add_argument('--to-sector', default=STORY_SECTOR, help='the Terran sector the player flies to after the cadet mission')
    story.add_argument('--census-every', type=int, default=600)
    story.add_argument('--hosted', metavar='DIR', help='a made session of the cadet start instead of one made here')
    story.add_argument('--save', type=Path, help="a continued save after the cadet mission (a terran_cadet-M2-slotK milestone "
                       "save with its .json): the chain from the flight on")
    common(story)
    chat = sub.add_parser('chat', help="the players' chat both ways, in flight, on foot and in a menu, with screenshots")
    chat.add_argument('--gate-dll', required=True)
    chat.add_argument('--players', type=int, default=2)
    chat.add_argument('--minutes', type=float, default=3)
    chat.add_argument('--keys', action='store_true', help="press the real keys on client 1's window (takes the focus for a moment)")
    chat.add_argument('--census-every', type=int, default=600, help='a census every N ticks in one step (default 600)')
    chat.add_argument('--three-with-d', action='store_true',
                      help='three clients on x4-a, x4-b and x4-d (profiles 45855..45857) while x4-c is reserved for the user')
    common(chat)
    colours = sub.add_parser('colours', help='every other player in its own colour: HUD brackets, radar, map, with screenshots')
    colours.add_argument('--gate-dll', required=True)
    colours.add_argument('--players', type=int, default=2)
    colours.add_argument('--minutes', type=float, default=3)
    colours.add_argument('--census-every', type=int, default=300, help='a census every N ticks in one step (default 300)')
    colours.add_argument('--three-with-d', action='store_true',
                         help='three clients on x4-a, x4-b and x4-d (profiles 45855..45857) while x4-c is reserved for the user')
    common(colours)
    comp = sub.add_parser('companies', help="own companies: every player's money, property and the others' as another company's")
    comp.add_argument('--gate-dll', required=True)
    comp.add_argument('--players', type=int, default=2)
    comp.add_argument('--minutes', type=float, default=5)
    comp.add_argument('--mode', choices=('factions', 'coop'), default='factions')
    comp.add_argument('--base-start', default='x4ep1_gamestart_discover', help="the session start (a hosted game's default)")
    comp.add_argument('--three-with-d', action='store_true', help='three clients on x4-a, x4-b and x4-d (x4-c is the user reserved slot)')
    comp.add_argument('--start', action='append', default=[], metavar='K=GAMESTART', help="slot K's own start (its money, relations, ship)")
    comp.add_argument('--omit', default='', help="parts slots 2..N's start leaves out (x4ls new-session --omit), e.g. known")
    comp.add_argument('--census-every', type=int, default=1800, help='a census every N ticks in one step (default 1800)')
    common(comp)
    explore = sub.add_parser('explore', help='player 1 explores, then player 2 the same route: every difference between them is a row')
    explore.add_argument('--gate-dll', required=True)
    explore.add_argument('--minutes', type=float, default=6)
    common(explore)
    leave = sub.add_parser('leave', help="player 2 leaves from X4's Escape menu (Exit to main menu) while player 1 plays on")
    leave.add_argument('--gate-dll', required=True)
    leave.add_argument('--minutes', type=float, default=6, help='of the cadet session made for it')
    common(leave)
    death = sub.add_parser('death', help="the chat's death lines: player 2 and player 1 killed by Xenon fighters, player 2 by the Tide")
    death.add_argument('--gate-dll', required=True)
    death.add_argument('--players', type=int, default=2)
    death.add_argument('--minutes', type=float, default=5)
    death.add_argument('--census-every', type=int, default=600, help='a census every N ticks in one step (default 600)')
    common(death)
    render = sub.add_parser('render', help="p2-view and p3-view of fixed spots against p1-view: pictures, render statistics, audio")
    sys.path.insert(0, str(DEV))
    import render_parity
    render_parity.add_run_args(render)
    every = sub.add_parser('all', help='perf, missions, satellite, story, leave and render')
    every.add_argument('--candidate', required=True)
    every.add_argument('--baseline', action='append', default=[])
    every.add_argument('--players', type=int, default=2)
    every.add_argument('--solo', type=int)
    every.add_argument('--minutes', type=float, default=6, help='of the perf runs')
    every.add_argument('--repeat', type=int, default=1)
    every.add_argument('--ablate', default='')
    every.add_argument('--ablate-repeat', type=int, default=1)
    every.add_argument('--sample-ms', type=int, default=0)
    every.add_argument('--offer', default='Defenders')
    every.add_argument('--skip-checks', default='', help='comma separated: perf, missions, satellite, story, leave, render')
    continued(every)
    common(every)
    logs = sub.add_parser('perf-logs', help='two client logs compared (no X4)')
    logs.add_argument('base', type=Path)
    logs.add_argument('cand', type=Path)
    logs.add_argument('--base-run', type=Path)
    logs.add_argument('--cand-run', type=Path)
    logs.add_argument('--skip', type=int, default=PERF_SKIP)
    logs.add_argument('--end', type=int)
    logs.add_argument('--tolerance', type=float, default=TOLERANCE)
    rep = sub.add_parser('report', help='the verdicts of finished runs again (no X4)')
    rep.add_argument('kind', choices=('perf', 'missions', 'satellite', 'story'))
    rep.add_argument('--slot', type=int, default=2, help='story: the player who played it')
    rep.add_argument('--to-sector', default=STORY_SECTOR)
    rep.add_argument('--after-cadet', action='store_true', help='story: a run continued from a save after the cadet mission')
    rep.add_argument('runs', nargs='+', help='run folders; perf: NAME=RUN (candidate=..., rk9=..., without-KEY=...; a name twice: repeats)')
    rep.add_argument('--players', type=int)
    rep.add_argument('--offer', default='Defenders')
    rep.add_argument('--skip', type=int, default=PERF_SKIP)
    rep.add_argument('--tolerance', type=float, default=TOLERANCE)
    rep.add_argument('--beside-other-x4', action='store_true', help='perf: judge runs other X4 ran beside (reported only)')
    judging(rep)
    args = parser.parse_args(argv)
    global NORMAL_CLIENTS
    NORMAL_CLIENTS = bool(getattr(args, 'clients_normal', False))
    if args.command == 'perf-logs':
        return perf_logs(args)
    if args.command == 'report':
        return cmd_report(args)
    if args.command == 'all':
        args.gate_dll = args.candidate
        args.skip_checks = [c for c in args.skip_checks.split(',') if c]
        sat_minutes = 20
        perf_minutes = args.minutes
        code = 0
        for name in ('perf', 'missions', 'satellite', 'story', 'leave', 'render'):
            if name in args.skip_checks:
                continue
            args.minutes = perf_minutes if name == 'perf' else 14 if name == 'missions' else 60 if name == 'story' else sat_minutes
            if name == 'story':   # the Terran story as players 2 and 1 (the user, 1 Dec): its own defaults
                for key, value in (('slots', '2,1'), ('mode', 'factions'), ('net_delay', 150), ('to_sector', STORY_SECTOR), ('census_every', 600)):
                    if getattr(args, key, None) is None:
                        setattr(args, key, value)
            fn = {'perf': cmd_perf, 'missions': cmd_missions, 'satellite': cmd_satellite, 'story': cmd_story, 'leave': cmd_leave,
                  'render': render_check}[name]
            print('\n######## %s' % name, flush=True)
            try:
                code = max(code, fn(args))
            except (RuntimeError, TimeoutError) as error:
                print('%s: the run did not work: %s' % (name, error))
                code = 2
        return code
    if args.command == 'render':
        import render_parity
        return render_parity.cmd_run(args)
    return {'perf': cmd_perf, 'missions': cmd_missions, 'satellite': cmd_satellite, 'story': cmd_story, 'chat': cmd_chat, 'colours': cmd_colours, 'companies': cmd_companies, 'death': cmd_death, 'explore': cmd_explore,
            'leave': cmd_leave}[args.command](args)


def render_check(args):
    """'all': the render test with the check's DLL, locks and lanes (its own window size, its sessions made once)."""
    import render_parity
    sub = argparse.ArgumentParser()
    render_parity.add_run_args(sub)
    own = sub.parse_args(['--gate-dll', str(args.gate_dll)])
    own.locks, own.first_profile, own.display, own.keep_logs = args.locks, args.first_profile, args.display, args.keep_logs
    own.lock_name, own.lanes = args.lock_name, args.lanes        # the check's own queue line and lanes
    return render_parity.cmd_run(own)


if __name__ == '__main__':
    import rigenv   # tools/dev, this script's folder
    rigenv.quiet()   # every launcher this rig starts: no automatic problem report (tools/dev/rigenv.py)
    sys.exit(main())
