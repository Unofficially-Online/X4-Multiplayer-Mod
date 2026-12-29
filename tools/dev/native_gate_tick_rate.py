"""The dynamic step rate, relay side (src/native/engine/core/tick_rate.h; native_gate_relay.py --tick-dynamic MIN:MAX).

The session's step rate (native_gate_tick_hz: dt = 1/hz) changes during play. The relay decides from the load the clients
report and announces each change as a rate entry (epoch E = 1, 2, ..., first step N, rate H). Every permit carries the
newest entry the relay held when it issued that permit, frozen with the permit (a resend is the same bytes), as ~E.N.H
after the window (protocol 4: k[/mask]~E.N.H) or after the mask (protocol 5: mm~E.N.H); a permit issued before the first
entry has no field. N lies at least LEAD steps past the newest permit issued (more than the 16-step window of lookahead and
forwarding), and the next entry is announced only after every client reported step N: one entry in flight. Every client
switches dt at step N; the relay checks each step's real time against this schedule (rate_at, elapsed).

Load: twice a second each client sends NGLOAD|1|<token>|<slot>|<tick>|<mean busy us>|<steps>|<max busy us>|<hz>|<frame us>:
its steps' own work (the period less the pace hold, the permit wait with the extra frames drawn in it, and the midstep), and
what one more drawn frame takes on it. The rule (RatePolicy; 6 Dec, "pick the fastest it can"): the highest rate at which
every player's PC still has room for its step and some extra frames, so that the game runs at real time and looks smooth.
  a step at r Hz   r * (busy + extra frames * frame) of the time; busy without the window's longest step (a hitch is no load);
                   the extra frames below are scaled by FRAMES (13 Dec: 0 by default, the reserve goes to the steps)
  kept             while that is at most KEEP with keep_frames(r): one extra frame a step at 30 Hz and less, half at 40
  down             after DOWN_SETTLE intervals in a row over it: straight to the rate that fits (STEP_DOWN at most)
  up               after UP_SETTLE intervals in a row with room at UP for the higher rate with room_frames(r): one and a half extra
                   frames a step at 30 Hz and less, 0.75 at 43 and more; about a tenth up at a time (a fifth when there is much room)
The gap between the two (half a frame a step, and the shares) keeps it from hunting; an up that had to be taken back soon makes the next one
wait twice as long (UP_WAIT_S .. UP_WAIT_MAX_S). When the session itself falls behind the rate though every PC has room (the
connection): down to what it made. Protocol 5: no rate the input window does not cover (rate_net_max). After a change the
policy waits until the entry is in force everywhere and SETTLE_S more. The range is the host's (min..max). No change while a
hot join runs, and none before every played slot sent a load: only a gate that armed the dynamic rate sends one, so a gate
that cannot read the permits' field (an older release, the Linux gate) never gets one and the session keeps its start rate.
"""
import math
import os

LEAD = 36                 # TRATE_LEAD in core/tick_rate.h: more than the forwarding window (native_gate_adaptive.FORWARD_MAX, 32)
LOAD_VERSION = 1
LOAD_FRESH_S = 3.0        # a slot's load older than this does not count
KEEP = 0.98              # of a step's time, with keep_frames: above it the rate falls
UP = 0.95                # with room_frames at the higher rate: up to it the rate rises
FRAME_MAX_US = 6000      # an extra frame dearer than this (a graphics card at its limit) holds no step back further
BEHIND = 0.92            # the release rate over BEHIND_S has about a step of jitter
BEHIND_S = 1.5
PAUSE_S = 0.15           # a release this long after the one before is a pause, not the session's speed
INTERVAL_S = 0.5
DOWN_SETTLE = 2
UP_SETTLE = 6
SETTLE_S = 1.0
STEP_DOWN = 0.35
STEP_UP = 0.1
UP_WAIT_S = 5.0
UP_WAIT_MAX_S = 80.0
# Back up fast (9 Dec, the owner: "goes back up faster"): with room FAST_SHARE above the rate and the session making the rate it
# has, after FAST_SETTLE looks with room and FAST_WAIT of the up wait, straight to the rate every PC has room for. Close to the
# limit the slow steps above keep it from hunting; an up that did not hold still doubles the wait.
FAST_SHARE = 1.2
FAST_SETTLE = 3
FAST_WAIT = 0.4
FLIP_S = 20.0            # a step down this soon after a step up takes it back
# The floor (9 Dec, the owner: "prevent the steps going below 25"): no rate below FLOOR_HZ unless the session cannot make it:
# for FLOOR_SLOW_S in a row the slowest PC's step took over FLOOR_BUSY_MS (25 a second cannot fit it) or the session made
# less than BEHIND of the rate; then the range's MIN for FLOOR_HOLD_S at least. A PC that cannot make the rate is no stall
# storm: every PC waits a little each step and the game runs that much slower than real time; the exception keeps that short.
FLOOR_HZ = 25
FLOOR_BUSY_MS = 39.0      # 9 Dec game: 40 ms / 5 s held 25 but ran 3-7 % slower than real time 15 % of the time; 39 / 3 s: 3 %
FLOOR_SLOW_S = 3.0
FLOOR_HOLD_S = 60.0
PLAN_HZ = 25             # protocol 5: the input window is planned for at least this rate (native_gate_adaptive.plan)
START_STEPS = 100        # the session's first steps (the load's end) are no load


def keep_frames(hz, scale=1.0, rate_60hz=False):
    if rate_60hz and hz >= NO_FRAME_RESERVE_HZ:
        return 0.0
    return scale*min(1.0, max(0.5, 60/hz-1))


def room_frames(hz, scale=1.0, rate_60hz=False):
    """Only the reserve shared with keep_frames is scaled: the gap between the two (what keeps the rate from hunting)
    stays at any scale. In 60 Hz cadence mode, >= 45 Hz needs zero extra render-frame reserve (one picture per step)."""
    if rate_60hz and hz >= NO_FRAME_RESERVE_HZ:
        return 0.0
    return min(1.5, max(0.75, 75/hz-1))-(1-scale)*keep_frames(hz)


# The frame reserve and the gentle rule (13 Dec, pass-3). In the owner's three-client game the steps held 5-6 ms each: the
# room kept for extra drawn frames that did not fit, and long 25 Hz plateaus. FRAMES scales the extra frames kept and asked
# for (1.0: the reserve as above; 0.5: half; 0: none, the rate the steps alone fit). The owner (13 Dec, "lets give the
# reserve to the simulation"): 0 is the session default; in-between pictures are still drawn when a PC has time left
# after its step (rf_plan in lockstep_render_frames.h), so only a PC at the session's limit loses them; --tick-dynamic-frames
# 1 brings the old reserve back. GENTLE (on by default, --tick-dynamic-gentle 0 to disable): the owner's game has stall clusters (10-14 a minute, ~72 ms,
# often two half-second windows in a row), and two heavy windows took the rate down for many seconds; gentle needs
# GENTLE_DOWN_SETTLE heavy windows in a row (2 s; a lasting load still takes it down, a stall cluster does not), a step
# down goes to the highest rate that fits at KEEP with the frames kept (not to the midpoint with more frames), and a step
# up taken back doubles the up wait only to GENTLE_UP_WAIT_MAX_S. Relay only: the rate still reaches every client as an
# entry of the schedule (epoch, step, rate), so every client, of any release that follows entries, switches dt at the
# same step.
FRAMES = 0.0
GENTLE_DOWN_SETTLE = 4
GENTLE_UP_WAIT_MAX_S = 20.0

# Opt-in 60 Hz Cadence Mode (X4LS_RATE_60HZ=1, default OFF): eliminates the kmax <= 8 / 50 Hz ceiling at 150 ms RTT,
# uses the discrete 60 Hz headroom ladder with asymmetric hysteresis (fast down, smooth up when busy_p90 <= 0.88 * step),
# drops extra render-frame reserve at >= 45 Hz (one picture per step is smooth), and exposes game-time cadence helpers.
RATE_60HZ_ENV = 'X4LS_RATE_60HZ'
RATE_120HZ_SWITCH = 'X4MP_RATE_120HZ'
RATE_START_HZ_ENV = 'X4LS_RATE_START_HZ'
RATE_WARMUP_EPOCHS_ENV = 'X4LS_RATE_WARMUP_EPOCHS'
RATE_DOWN_SETTLE_ENV = 'X4LS_RATE_DOWN_SETTLE'
RATE_TEST_ENV = 'X4LS_RATE_TEST'          # tests only (rate_test)
DEFAULT_START_HZ_60HZ = 60
LADDER_60HZ = (20, 25, 30, 35, 40, 45, 50, 55, 60)
LADDER_120HZ = (20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 90, 100, 110, 120)
HEADROOM_60HZ = 0.88
KEEP_60HZ = 0.95
DOWN_SETTLE_60HZ = 4          # sustained overload confirmation (4 consecutive spike-filtered epochs)
UP_SETTLE_60HZ = 4            # smooth step-up confirmation (2 s of steady headroom; prevents long low-Hz plateaus)
UP_SETTLE_120HZ = 4           # smooth single-rung step-up confirmation in 120 Hz mode
UP_WAIT_MAX_60HZ_S = 10.0     # cap step-up backoff in 60/120 Hz mode so brief spikes never trap rate low for 60 s
WARMUP_EPOCHS_60HZ = 3        # post-load startup grace window (never step down while shaders/UI settle)
SPIKE_HISTORY_LEN_60HZ = 5    # rolling window length for steady_busy_ms median
SPIKE_RATIO_60HZ = 1.8        # isolated raw > 1.8 * steady_busy_ms is a transient freeze/hitch
REBOUND_HEADROOM_60HZ = 0.80  # fast rebound threshold: busy <= 0.80 * (1000 / prev_hz)
REBOUND_SETTLE_60HZ = 2       # consecutive calm epochs required for immediate fast rebound to prev_hz
# The wall (21 Dec, 8.4 h of players' relay logs): a PC with 17 ms of work a step at 40 Hz was full at 45 (22.4 ms, 43.7 steps
# made): work that fits into the pace hold at 40 does not at 45, so the load at 40 promised room that was not there. 246 of the
# steps up from 40 to 45 were taken back, after 4 s in the median, and tried again at once. A step down within FLIP_S of the
# step up marks that rate as the wall: the rate settles on the whole Hz just under what the PCs made (42, not 40), and the
# wall is tried again after WALL_WAIT_S, doubled up to WALL_WAIT_MAX_S while it stands; sooner when the load at the wall's
# rate falls to WALL_EASY (another scene).
WALL_WAIT_S = 30.0
WALL_WAIT_MAX_S = 120.0
WALL_MADE = 0.97              # of the steps a second the session made at the wall
WALL_EASY = 0.62
WALL_FORGET_S = 120.0         # this long without a wall: the next one waits WALL_WAIT_S again
# Whole rates (24 Dec, on by default in the 120 Hz mode; X4MP_RATE_FINE=0: the rungs above). Measured in four two-player games:
# the rungs of 5 with 12 % asked for the next one left the slower PC asleep for 9 to 15 % of every step (22.4 ms of work
# played at 38 Hz: 3.2 ms of hold a step), and one slow moment took the rate down for 500 to 1,500 steps. The pace hold's due
# times add up (gate_pace_deadline), so a slow step is made up by the next ones: the rate must fit the mean of the work, not
# its peaks. The load is the mean of the last FINE_WINDOW looks near their median, with the picture a PC draws inside a step where it
# draws one (frame_us: the gate leaves that out of its report); over FINE_KEEP of the time the rate goes to
# the whole Hz that fits at FINE_FIT; with room it climbs half the way there, so work a lower rate hides (the wall above) shows
# at a rate one or two Hz too high and not at five.
RATE_FINE_SWITCH = 'X4MP_RATE_FINE'
FINE_KEEP = 0.985
FINE_HITCH_US = 250000        # GATE_PACE_CATCHUP_MS: a step longer than this is not made up but dropped, so it is no load
FINE_FIT = 0.97
FINE_WINDOW = 6
FINE_NEAR = (0.8, 1.35)       # of the last three's median: looks outside belong to another scene or to one slow moment
FINE_DOWN_LOOKS = 3
FINE_UP_LOOKS = 2             # with two Hz of room and more; FINE_ONE_LOOKS for a single Hz
FINE_ONE_LOOKS = 6
FINE_MUCH = 1.1               # less room than this waits FINE_CALM_S after the last change: a load that swings does not swing the rate
FINE_CALM_S = 5.0
FINE_HELD = 0.97              # no climb while the session makes less than this of its rate
FINE_BACK = 1.05              # the load before a slow moment, with this much on top: its rate is taken again in one step
FINE_WALL_WAIT_S = 15.0
FINE_WALL_NEAR = (0.95, 1.05) # of the load seen just before the step up that did not hold: outside it is another scene, no wall
NO_FRAME_RESERVE_HZ = 45
KMAX_BASE = 8
KMAX_60HZ = 12
LOOKAHEAD_MAX_120HZ = 24      # permit window cap in 120 Hz mode (covers up to ~190 ms one-way / 260 ms RTT with forwarding at 120 Hz)
KMAX_SCALE_AFTER_HZ = 40
TICK_RATES_120HZ = tuple(range(20, 121))
DUE_EPS_SEC = 1e-9
_UNSET = object()


def rate_60hz_enabled(environ=None):
    """True when opt-in 60 Hz Cadence Mode (X4LS_RATE_60HZ=1) is enabled in the environment (default OFF)."""
    env = os.environ if environ is None else environ
    return env.get(RATE_60HZ_ENV) == '1'


def rate_fine_enabled(environ=None):
    """Whole rates and the mean load instead of the rungs (FINE_KEEP above): on unless X4MP_RATE_FINE=0."""
    env = os.environ if environ is None else environ
    return env.get(RATE_FINE_SWITCH) != '0'


def rate_120hz_enabled(environ=None):
    """True when opt-in 120 Hz Live Rate Ladder (X4MP_RATE_120HZ=1) is enabled in the environment (default OFF)."""
    env = os.environ if environ is None else environ
    return env.get(RATE_120HZ_SWITCH) == '1'


def rate_warmup_epochs(environ=None):
    """Post-load startup grace epochs in 60 Hz mode: X4LS_RATE_WARMUP_EPOCHS (>= 0) if set, else 3."""
    env = os.environ if environ is None else environ
    raw = env.get(RATE_WARMUP_EPOCHS_ENV, '').strip()
    if not raw:
        return WARMUP_EPOCHS_60HZ
    try:
        val = int(raw)
    except ValueError:
        raise ValueError(f'{RATE_WARMUP_EPOCHS_ENV} must be a non-negative integer, not {raw!r}') from None
    if val < 0:
        raise ValueError(f'{RATE_WARMUP_EPOCHS_ENV} must be >= 0, not {val}')
    return val


def rate_down_settle(environ=None):
    """Sustained overload confirmation epochs in 60 Hz mode: X4LS_RATE_DOWN_SETTLE (>= 1) if set, else 4."""
    env = os.environ if environ is None else environ
    raw = env.get(RATE_DOWN_SETTLE_ENV, '').strip()
    if not raw:
        return DOWN_SETTLE_60HZ
    try:
        val = int(raw)
    except ValueError:
        raise ValueError(f'{RATE_DOWN_SETTLE_ENV} must be a positive integer, not {raw!r}') from None
    if val < 1:
        raise ValueError(f'{RATE_DOWN_SETTLE_ENV} must be >= 1, not {val}')
    return val


def rate_test(lo, hi, environ=None):
    """Tests only, X4LS_RATE_TEST='40,60,45:300': the rates taken in turn, each for 300 steps, whatever the loads say;
    ((40, 60, 45), 300), or None when it is not set. A players' game changes its rate up to once a few seconds, a test
    machine almost never does. The list's rates lie within lo..hi (the rates the clients armed)."""
    text = (os.environ if environ is None else environ).get(RATE_TEST_ENV, '').strip()
    if not text:
        return None
    listed, colon, steps = text.partition(':')
    try:
        turn, steps = tuple(int(v) for v in listed.split(',')), int(steps) if colon else 2*LEAD
    except ValueError:
        raise ValueError(f'{RATE_TEST_ENV} must be H,H,...:STEPS, not {text!r}') from None
    if not all(lo <= hz <= hi for hz in turn) or steps < 2*LEAD:
        raise ValueError(f'{RATE_TEST_ENV}: rates within {lo}..{hi}, each for {2*LEAD} steps at least, not {text!r}')
    return turn, steps


def rate_test_at(test, released):
    """The rate a test's list has for the step `released`."""
    turn, steps = test
    return turn[released//steps % len(turn)]


def rolling_median(samples):
    """Lower median of a non-empty sequence (rejects 1-2 epoch freeze spikes inside a 5-sample window)."""
    ordered = sorted(samples)
    return ordered[(len(ordered)-1)//2]


def rate_start_hz(default=None, environ=None, lookahead=None, rtt_ms=None):
    """Initial tick rate for opt-in 60/120 Hz Cadence Mode: `default` when X4LS_RATE_60HZ != '1'; otherwise
    `X4LS_RATE_START_HZ` (20..120) if set, else 60 Hz, optionally capped to what `(lookahead, rtt_ms)` supports."""
    env = os.environ if environ is None else environ
    if not rate_60hz_enabled(env):
        return default
    raw = env.get(RATE_START_HZ_ENV, '').strip()
    if raw:
        try:
            hz = int(raw)
        except ValueError:
            raise ValueError(f'{RATE_START_HZ_ENV} must be an integer 20..120, not {raw!r}') from None
        if not 20 <= hz <= 120:
            raise ValueError(f'{RATE_START_HZ_ENV} must be 20..120, not {hz}')
    else:
        hz = DEFAULT_START_HZ_60HZ
    if lookahead is not None and rtt_ms is not None and rtt_ms > 0:
        cap = int(1000.0*(lookahead-1)/rtt_ms) if lookahead > 1 else 20
        rungs = [h for h in LADDER_120HZ if h <= cap]
        hz = min(hz, rungs[-1] if rungs else LADDER_120HZ[0])
    return hz


def kmax_for_hz(tick_hz, base_kmax=KMAX_BASE, rate_60hz=False, ceiling=None):
    """Maximum input-delay window k for `tick_hz`: stays at `base_kmax` (<= 8) by default; in 60/120 Hz mode
    scales cleanly up to 12 at 60 Hz and up to LOOKAHEAD_MAX_120HZ (24) at 120 Hz, never exceeding `ceiling`."""
    cap_default = LOOKAHEAD_MAX_120HZ if tick_hz > 60 else KMAX_60HZ
    limit = cap_default if ceiling is None else min(cap_default, ceiling)
    if not rate_60hz:
        return min(base_kmax, limit) if ceiling is not None else base_kmax
    if tick_hz <= KMAX_SCALE_AFTER_HZ:
        return min(base_kmax, KMAX_BASE, limit)
    scaled = math.ceil(KMAX_BASE*tick_hz/KMAX_SCALE_AFTER_HZ)
    return min(limit, max(min(base_kmax, KMAX_BASE), scaled))


def compute_k_60hz(rtt_p90_ms, tick_hz, kmin=1, base_kmax=KMAX_BASE, rate_60hz=True, ceiling=None):
    """Exact RTT-decoupled input-delay window `k = ceil(rtt_p90_s * tick_hz) + 1`, clamped to `[kmin, kmax_for_hz]`."""
    cap = kmax_for_hz(tick_hz, base_kmax=base_kmax, rate_60hz=rate_60hz, ceiling=ceiling)
    lo = max(1, min(kmin, cap))
    if rtt_p90_ms <= 0 or tick_hz <= 0:
        return lo
    raw = max(0, math.ceil((rtt_p90_ms*tick_hz)/1000.0-1e-9))+1
    return max(lo, min(cap, raw))


def ladder_60hz_rates(lo, hi):
    """Discrete 60 Hz headroom ladder rungs within `lo..hi`."""
    rungs = [h for h in LADDER_60HZ if lo <= h <= hi]
    if lo == hi:
        return [lo]
    return rungs if rungs and rungs[0] == lo and rungs[-1] == hi else sorted(set(rungs) | {lo, hi})


def ladder_120hz_rates(lo, hi):
    """Discrete 120 Hz headroom ladder rungs within `lo..hi`."""
    rungs = [h for h in LADDER_120HZ if lo <= h <= hi]
    if lo == hi:
        return [lo]
    return rungs if rungs and rungs[0] == lo and rungs[-1] == hi else sorted(set(rungs) | {lo, hi})


def dt_for_hz(hz):
    """Fixed simulation timestep (seconds) for tick rate `hz`: 1.0 / hz."""
    if hz <= 0:
        raise ValueError('tick rate must be positive')
    return 1.0/hz


def accumulated_step_time(steps, hz):
    """Accumulate `steps` additions of `dt_for_hz(hz)` in IEEE-754 float64 (matching X4's step clock)."""
    dt = dt_for_hz(hz)
    total = 0.0
    for _ in range(steps):
        total += dt
    return total


def verify_step_time_invariance(hz_a, hz_b, duration_s=1.0, tol=1e-9):
    """Verify accumulated step-time invariance across two tick rates (e.g. 60 @ 60 Hz == 30 @ 30 Hz == 1.000 s)."""
    steps_a = round(duration_s*hz_a)
    steps_b = round(duration_s*hz_b)
    time_a = accumulated_step_time(steps_a, hz_a)
    time_b = accumulated_step_time(steps_b, hz_b)
    drift_a = abs(time_a-duration_s)
    drift_b = abs(time_b-duration_s)
    delta = abs(time_a-time_b)
    return {
        'hz_a': hz_a, 'hz_b': hz_b, 'duration_s': duration_s,
        'steps_a': steps_a, 'steps_b': steps_b,
        'time_a': time_a, 'time_b': time_b,
        'drift_a': drift_a, 'drift_b': drift_b, 'delta': delta,
        'ok': drift_a <= tol and drift_b <= tol and delta <= tol,
    }


class GameTimeCadence:
    """Periodic job scheduler driven by simulated game-time seconds rather than raw step counts (matches Rust pacing.rs)."""
    def __init__(self, interval_sec, first_due_sec=None):
        self.interval_sec = float(interval_sec) if interval_sec > 0 else 1.0
        first = self.interval_sec if first_due_sec is None else max(0.0, float(first_due_sec))
        self.anchor_sec = first-self.interval_sec
        self.next_due_sec = first
        self.fire_count = 0

    def reset(self, elapsed_sim_time):
        self.anchor_sec = float(elapsed_sim_time)
        self.next_due_sec = self.anchor_sec+self.interval_sec
        self.fire_count = 0

    def poll(self, elapsed_sim_time):
        if elapsed_sim_time+DUE_EPS_SEC < self.next_due_sec:
            return False
        self.fire_count += 1
        nxt = self.anchor_sec+(self.fire_count+1)*self.interval_sec
        if nxt <= elapsed_sim_time+DUE_EPS_SEC:
            skipped = int((elapsed_sim_time-self.anchor_sec)/self.interval_sec)
            nxt = self.anchor_sec+(skipped+1)*self.interval_sec
            self.anchor_sec = nxt-(self.fire_count+1)*self.interval_sec
        self.next_due_sec = nxt
        return True


def rate_valid(hz, rates):
    return type(hz) is int and hz in rates


class RateSchedule:
    """The base rate and the announced entries (epoch, start, hz), epochs 1, 2, ... in order."""
    def __init__(self, base):
        self.base, self.entries = base, []
        self._segments = [(1, base, 0.0)]     # (first step, hz, real time elapsed before it since step 0)

    @property
    def epoch(self):
        return len(self.entries)

    def add(self, start, hz):
        last_start, last_hz, before = self._segments[-1]
        if start <= last_start:
            raise ValueError('a rate entry must start after the one before')
        self._segments.append((start, hz, before+(start-last_start)/last_hz))
        self.entries.append((len(self.entries)+1, start, hz))
        return self.entries[-1]

    def segment(self, tick):
        lo, hi = 0, len(self._segments)-1
        while lo < hi:
            mid = (lo+hi+1)//2
            if self._segments[mid][0] <= tick:
                lo = mid
            else:
                hi = mid-1
        return self._segments[lo]

    def rate_at(self, tick):
        """The rate of step tick (step 0 is the base's)."""
        return self.segment(tick)[1] if tick >= 1 else self.base

    def elapsed(self, tick):
        """The real time steps 1..tick advance (each 1/rate of its step); tick/base without entries."""
        if tick <= 0:
            return 0.0
        start, hz, before = self.segment(tick)
        return before+(tick-start+1)/hz if len(self._segments) > 1 else tick/hz

    def field(self, epoch):
        """The permit field of entry epoch ('' for 0)."""
        if not epoch:
            return ''
        e, start, hz = self.entries[epoch-1]
        return f'~{e}.{start}.{hz}'

    def summary(self):
        return [{'epoch': e, 'start': s, 'hz': h} for e, s, h in self.entries]


class RatePolicy:
    """When and where the rate moves (module docstring). Pure: fed loads and the session's progress, asked for a decision."""
    def __init__(self, lo, hi, keep=_UNSET, up=_UNSET, interval=INTERVAL_S, down_settle=_UNSET, up_settle=_UNSET,
                 settle_s=_UNSET, step_down=STEP_DOWN, step_up=STEP_UP, behind=BEHIND, up_wait=UP_WAIT_S, floor=FLOOR_HZ,
                 frames=FRAMES, gentle=_UNSET, rate_60hz=None, warmup_epochs=_UNSET, rate_120hz=None, fine=False):
        self.rate_120hz = (rate_120hz_enabled() or hi > 60) if rate_120hz is None else bool(rate_120hz)
        # 120 Hz mode reuses the freeze-resistant 60 Hz cadence rules with LADDER_120HZ & UP_SETTLE_120HZ.
        self.rate_60hz = True if self.rate_120hz else (rate_60hz_enabled() if rate_60hz is None else bool(rate_60hz))
        self.fine = bool(fine) and self.rate_120hz
        if keep is _UNSET:
            keep = FINE_KEEP if self.fine else KEEP_60HZ if self.rate_60hz else KEEP
        if up is _UNSET:
            up = FINE_FIT if self.fine else HEADROOM_60HZ if self.rate_60hz else UP
        if down_settle is _UNSET:
            down_settle = rate_down_settle() if self.rate_60hz else DOWN_SETTLE
        if up_settle is _UNSET:
            up_settle = UP_SETTLE_120HZ if self.rate_120hz else (UP_SETTLE_60HZ if self.rate_60hz else UP_SETTLE)
        if settle_s is _UNSET:
            settle_s = 0.0 if self.rate_60hz else SETTLE_S
        if gentle is _UNSET:
            gentle = not self.rate_60hz
        if warmup_epochs is _UNSET:
            warmup_epochs = rate_warmup_epochs() if self.rate_60hz else 0
        if not 0 < up <= keep <= 1.5:
            raise ValueError('the step-up share must not lie above the step-down one (0 < up <= keep <= 1.5)')
        if interval <= 0 or settle_s < 0 or down_settle < 1 or up_settle < 1 or not 0 < step_down < 1 or step_up <= 0 or not 0 < behind <= 1 or warmup_epochs < 0:
            raise ValueError('rate policy intervals, settles and steps must be positive')
        self.lo, self.hi = lo, hi
        self.set_frames(frames)
        self.gentle = bool(gentle)
        self.keep, self.up, self.interval, self.behind = keep, up, interval, behind
        self.down_settle, self.up_settle, self.settle_s = down_settle, up_settle, settle_s
        self.step_down, self.step_up = step_down, step_up
        self.up_wait_least = self.up_wait = up_wait
        self.loads = {}                       # slot -> {'at', 'tick', 'busy_us', 'steps', 'max_us', 'hz', 'frame_us', 'step_us'}
        self.next_at = None
        self.hold_until = 0.0
        self.down_runs = self.up_runs = self.behind_runs = 0
        self.up_target = None                 # the lowest rate the running up_runs had room for
        self.last_up = self.last_down = float('-inf')
        self.last_down_why = None
        self.last = None                      # the last look's numbers (summary, notices, the players' panel)
        self.loads_seen = 0
        self.floor = floor if floor and lo < floor <= hi else None   # the soft floor (FLOOR_HZ), None: the range's MIN only
        self.slow_since = None                # since when the session cannot make the floor (FLOOR_SLOW_S)
        self.floor_off_until = float('-inf')  # the floor is off (the range's MIN) until then
        # Freeze-resistance state (active only when rate_60hz=True).
        self.warmup_epochs = int(warmup_epochs)
        self.warmup_remaining = self.warmup_epochs if self.rate_60hz else 0
        self.busy_history = []                # last SPIKE_HISTORY_LEN_60HZ slowest step_us samples
        self.prev_within_budget = True
        self.rebound_hz = None                # pre-dip rate eligible for fast 2-epoch rebound
        self.rebound_runs = 0
        self.wall_hz = None                   # the rate that did not hold (WALL_WAIT_S above), None: no wall
        self.wall_until = float('-inf')
        self.wall_wait = WALL_WAIT_S/2
        self.looks = {}                       # slot -> its load at the last FINE_WINDOW looks (whole rates)
        self.climbed_from = None              # the slowest PC's load just before the last step up
        self.fitted = self.back = None        # (rate, load) that fitted at the last look; the same before the last step down
        self.wall_seen = None                 # the same of the step up that made the wall

    def reset_warmup(self, epochs=None):
        """Re-arm the post-load startup grace window (e.g., after a resync or save reload)."""
        if self.rate_60hz:
            self.warmup_remaining = self.warmup_epochs if epochs is None else max(0, int(epochs))
            self.busy_history.clear()
            self.looks.clear()
            self.down_runs = self.behind_runs = self.rebound_runs = 0
            self.prev_within_budget = True

    def set_frames(self, frames):
        """The frame reserve's scale (0..1.5; also at run time: the relay's control line 'rate frames F')."""
        if not 0 <= frames <= 1.5:
            raise ValueError('the frame reserve scale must lie within 0..1.5')
        self.frames = float(frames)

    def keep_frames(self, hz):
        return keep_frames(hz, self.frames, rate_60hz=self.rate_60hz)

    def room_frames(self, hz):
        return room_frames(hz, self.frames, rate_60hz=self.rate_60hz)

    def load(self, slot, now, tick, busy_us, steps, max_us, hz, frame_us=0):
        step = (busy_us*steps-max_us)/(steps-1) if steps >= 4 and max_us >= busy_us else busy_us
        self.loads[slot] = {'at': now, 'tick': tick, 'busy_us': busy_us, 'steps': steps, 'max_us': max_us, 'hz': hz,
                            'frame_us': frame_us, 'step_us': round(max(0.0, step), 1)}
        self.loads_seen += 1

    def rows(self, now, hz, slots):
        """The slots' fresh loads at the current rate; None when one is missing."""
        out = {}
        for s in slots:
            row = self.loads.get(s)
            if not row or now-row['at'] > LOAD_FRESH_S or row['hz'] != hz or not row['steps']:
                return None
            out[s] = row
        return out or None

    @staticmethod
    def share(row, hz, frames):
        """The part of its time a PC's steps at hz take, with so many extra frames a step."""
        return hz*(row['step_us']+frames*min(row['frame_us'], FRAME_MAX_US))/1e6

    def slowest(self, rows, hz):
        """(slot, share) of the PC with the least room at hz with the frames to keep."""
        slot = max(sorted(rows), key=lambda s: self.share(rows[s], hz, self.keep_frames(hz)))
        return slot, self.share(rows[slot], hz, self.keep_frames(hz))

    def fits(self, rows, hz, frames, most):
        return all(self.share(row, hz, frames) <= most for row in rows.values())

    def decide(self, now, hz, slots, measured_hz=None, net_max_hz=None, rates=None, blocked=False):
        """A new rate, or None. measured_hz: the session's release rate over the last BEHIND_S (None: unknown);
        net_max_hz: the highest rate the input window covers (None: no bound); blocked: no change now (a join, an entry
        in flight)."""
        if self.next_at is None:
            self.next_at = now+self.interval
            return None
        if now < self.next_at:
            return None
        self.next_at = now+self.interval
        if blocked or now < self.hold_until:
            self.down_runs = self.up_runs = self.behind_runs = 0
            return None
        rates = [h for h in sorted(rates or TICK_RATES_120HZ) if self.lo <= h <= self.hi]
        if self.fine and not self.frames:
            pass
        elif self.rate_120hz:
            ladder = [h for h in ladder_120hz_rates(self.lo, self.hi) if h in rates]
            if ladder:
                rates = ladder
        elif self.rate_60hz:
            ladder = [h for h in ladder_60hz_rates(self.lo, self.hi) if h in rates]
            if ladder:
                rates = ladder
        rows = self.rows(now, hz, slots)
        slot, share = self.slowest(rows, hz) if rows else (None, None)
        fine = self.fine and not self.frames
        if fine and rows:
            for s, r in rows.items():
                work = r['busy_us'] if r['max_us'] < FINE_HITCH_US else r['step_us']
                self.looks.setdefault(s, []).append(work+min(r['frame_us'], FRAME_MAX_US))
                del self.looks[s][:-FINE_WINDOW]
        mean = {s: self.mean_load(s) for s in rows} if fine and rows else None
        most = self.most_fine(now, hz, mean) if fine else self.wall_hz-1 if self.walled(now, hz, rows) else None
        walled = most is not None
        if walled:
            rates = [h for h in rates if h <= most]
        net = math.inf if net_max_hz is None else net_max_hz
        room = [h for h in rates if h <= hz or (h <= net and self.fits(rows, h, self.room_frames(h), self.up))] if rows else []
        best = max(room, default=hz)
        behind = measured_hz is not None and measured_hz < self.behind*hz
        least = self.floor_now(now, rows, slot, behind)
        if least:
            rates = [h for h in rates if h >= least] or rates[-1:]
        # What holds the rate where it is: a PC ('a', the slot), the connection ('b'), the range's top ('c'); 'd': it rises.
        above = [h for h in rates if h > hz]
        limit = ('a' if walled and not above else 'c' if not above else 'a' if rows and not self.fits(rows, above[0], self.room_frames(above[0]), self.up) else
                 'b' if behind or above[0] > net else 'd')
        self.last = {'at': round(now, 3), 'hz': hz, 'slot': slot, 'share': round(share, 3) if rows else None, 'limit': limit,
                     'busy_ms': round(rows[slot]['step_us']/1000, 2) if rows else None,
                     'frame_ms': round(rows[slot]['frame_us']/1000, 2) if rows else None, 'room_hz': best if rows else None,
                     'net_hz': round(net, 1) if math.isfinite(net) else None,
                     'measured_hz': round(measured_hz, 2) if measured_hz is not None else None,
                     'frames': self.frames, 'gentle': int(self.gentle)}
        below = [h for h in rates if h < hz]
        if fine:
            return self.decide_fine(now, hz, rows, mean, below, [h for h in above if h <= net], behind, measured_hz)
        if self.rate_60hz:
            in_warmup = self.warmup_remaining > 0
            transient_freeze = False
            steady_busy_us = None
            raw_busy_us = rows[slot]['step_us'] if rows else None
            if rows and not in_warmup:
                prior_steady = rolling_median(self.busy_history) if self.busy_history else None
                self.busy_history.append(raw_busy_us)
                if len(self.busy_history) > SPIKE_HISTORY_LEN_60HZ:
                    self.busy_history.pop(0)
                steady_busy_us = rolling_median(self.busy_history)
                steady_row = dict(rows[slot], step_us=steady_busy_us)
                steady_share = self.share(steady_row, hz, self.keep_frames(hz))
                # An isolated spike (> 1.8x steady_busy_ms after a calm epoch, or 1-2 epoch spike whose rolling
                # median stays within budget) is treated as a transient OS/shader freeze, never a rate drop.
                spike_ref = prior_steady if prior_steady is not None else steady_busy_us
                if spike_ref > 0 and raw_busy_us > SPIKE_RATIO_60HZ*spike_ref and (self.prev_within_budget or steady_share <= self.keep):
                    transient_freeze = True
                elif share > self.keep and steady_share <= self.keep:
                    transient_freeze = True
                self.prev_within_budget = share <= self.keep
                heavy = (not transient_freeze) and share > self.keep and steady_share > self.keep
            else:
                steady_share = share
                heavy = False
            if in_warmup:
                self.warmup_remaining -= 1
                self.down_runs = self.behind_runs = 0
            elif transient_freeze:
                self.down_runs = self.behind_runs = 0
            else:
                self.down_runs = self.down_runs+1 if heavy else 0
                self.behind_runs = self.behind_runs+1 if (behind and (not rows or steady_share > self.keep)) else 0
            self.last['steady_busy_ms'] = round(steady_busy_us/1000, 2) if steady_busy_us is not None else None
            self.last['warmup'] = self.warmup_remaining
            self.last['transient_freeze'] = int(transient_freeze)
            self.last['rebound_hz'] = self.rebound_hz
            settle = self.down_settle
            if below and not in_warmup and not transient_freeze and (self.down_runs >= settle or self.behind_runs > settle):
                if heavy:
                    steady_rows = {s: (dict(r, step_us=min(r['step_us'], steady_busy_us)) if s == slot else r) for s, r in rows.items()}
                    fit = [h for h in below if self.fits(steady_rows, h, self.keep_frames(h), self.keep)]
                    want = max(fit, default=below[0])
                else:
                    want = max((h for h in below if h <= measured_hz), default=below[0])
                if heavy and now-self.last_up <= FLIP_S:
                    want = self.wall(now, hz, want, steady_busy_us, measured_hz)
                self.last['why'] = 'down' if heavy else 'behind'
                self.rebound_hz = max(self.rebound_hz or 0, hz)
                self.rebound_runs = 0
                self.busy_history.clear()
                self.prev_within_budget = True
                return self.chosen(now, want)
            # Fast rebound after any brief dip: 2 consecutive epochs cleanly under 0.80 * (1000 / prev_hz).
            if self.rebound_hz is not None and self.rebound_hz > hz:
                target_rb = self.rebound_hz
                if (rows and not behind and target_rb in above and target_rb <= net
                        and self.fits(rows, target_rb, self.room_frames(target_rb), REBOUND_HEADROOM_60HZ)):
                    self.rebound_runs += 1
                    if self.rebound_runs >= REBOUND_SETTLE_60HZ:
                        self.last['why'] = 'rebound'
                        self.rebound_hz = None
                        self.rebound_runs = 0
                        self.busy_history = [raw_busy_us, raw_busy_us]
                        self.prev_within_budget = True
                        return self.chosen(now, target_rb)
                else:
                    self.rebound_runs = 0
            elif self.rebound_hz is not None and hz >= self.rebound_hz:
                self.rebound_hz = None
                self.rebound_runs = 0
        else:
            heavy = bool(rows) and share > self.keep
            self.down_runs = self.down_runs+1 if heavy else 0
            self.behind_runs = self.behind_runs+1 if behind else 0
            settle = max(self.down_settle, GENTLE_DOWN_SETTLE) if self.gentle else self.down_settle
            if below and (self.down_runs >= settle or self.behind_runs > settle):
                # Straight to the rate that fits (between the frames to keep and those to rise with), at most step_down of it.
                if self.gentle:   # the highest rate that fits at KEEP with the frames kept
                    fit = [h for h in below if rows and self.fits(rows, h, self.keep_frames(h), self.keep)]
                else:
                    fit = [h for h in below if rows and self.fits(rows, h, (self.keep_frames(h)+self.room_frames(h))/2, (self.keep+self.up)/2)]
                if heavy:
                    want = max(fit, default=below[0])
                else:
                    want = max((h for h in below if h <= measured_hz), default=below[0])
                self.last['why'] = 'down' if heavy else 'behind'
                floor = [h for h in below if h >= hz*(1-self.step_down)] or below[-1:]
                return self.chosen(now, max(want, floor[0]))
        # Up to the floor at once when it is back on (the session made its rate for FLOOR_HOLD_S), room or not: a PC at its limit
        # there makes the game a little slower than real time, and the floor goes off again if it cannot make it.
        if least and hz < least and not behind and least <= net:
            self.last['why'] = 'floor'
            return self.chosen(now, least)
        # Up, when every PC has had room for it and the connection covers it.
        if heavy or behind or best <= hz:
            self.up_runs, self.up_target = 0, None
            return None
        self.up_runs += 1
        self.up_target = best if self.up_target is None else min(self.up_target, best)
        if now-self.last_down > (20.0 if self.rate_60hz else 60.0):
            self.up_wait = self.up_wait_least
        # Fast only after a PC's load took it down ('down'): after 'behind' the limit is not in the loads (the connection, a
        # PC's frames) and the room they show says nothing. In 60 Hz mode, step up one rung at a time so rate stays smooth.
        fast = (not self.rate_60hz and self.up_target >= FAST_SHARE*hz and measured_hz is not None
                and (self.last_down_why != 'behind' or now-self.last_down > 60))
        if (self.up_runs < (FAST_SETTLE if fast else self.up_settle)
                or now-self.last_down < (FAST_WAIT if fast else 1.0)*self.up_wait):
            return None
        if self.rate_60hz:
            target = above[0] if above[0] <= self.up_target else None
        else:
            if fast:
                most = self.up_target
            else:
                step = self.step_up*(2 if self.up_target >= 1.25*hz else 1)
                most = min(hz+max(1, int(hz*step)), self.up_target)
            target = max((h for h in above if h <= most), default=above[0] if above[0] <= self.up_target else None)
        if target is None:
            return None
        self.last['why'] = 'up'
        return self.chosen(now, target)

    def mean_load(self, slot):
        """A PC's work a step: the mean of its last looks near their median (one slow moment or the scene before do not count)."""
        looks = self.looks[slot]
        mid = rolling_median(looks[-3:])
        near = [v for v in looks if FINE_NEAR[0]*mid <= v <= FINE_NEAR[1]*mid]
        return sum(near)/len(near) if near else mid

    def decide_fine(self, now, hz, rows, mean, below, above, behind, measured_hz):
        """decide() with whole rates (FINE_KEEP): from the mean load of the slowest PC."""
        if self.warmup_remaining > 0:
            self.warmup_remaining -= 1
            self.looks.clear()
            self.down_runs = self.up_runs = self.behind_runs = 0
            return None
        load = max(mean.values()) if mean else None
        share = load*hz/1e6 if load else None
        self.last['steady_busy_ms'] = round(load/1000, 2) if load else None
        self.down_runs = self.down_runs+1 if load and share > self.keep else 0
        self.behind_runs = self.behind_runs+1 if behind and load is None else 0
        if load and self.down_runs == 0:
            self.fitted = (hz, load)
        if below and (self.down_runs >= FINE_DOWN_LOOKS or self.behind_runs > self.down_settle):
            heavy = self.down_runs > 0
            most = self.up*1e6/load if heavy else measured_hz
            want = max((h for h in below if h <= max(most, hz*(1-self.step_down))), default=below[0])
            if heavy and self.climbed_from and now-self.last_up <= FLIP_S:      # it did not hold: work the lower rate hid, or another scene
                self.wall_wait = FINE_WALL_WAIT_S if now-self.wall_until > WALL_FORGET_S else min(WALL_WAIT_MAX_S, 2*self.wall_wait)
                self.wall_hz, self.wall_until, self.wall_seen = hz, now+self.wall_wait, self.climbed_from
                self.looks.clear()                                    # the next looks alone say how the lower rate looks
                self.fitted = None
            self.back = self.fitted if self.fitted and self.fitted[0] == hz else None
            self.climbed_from = None
            self.last['why'] = 'down' if heavy else 'behind'
            return self.chosen(now, want)
        held = measured_hz is None or measured_hz >= FINE_HELD*hz
        room = [h for h in above if load and load*h/1e6 <= self.up]
        if behind or not held or not room or self.last_down_why == 'behind' and now-self.last_down < self.up_wait:
            self.up_runs = 0
            return None
        self.up_runs += 1
        if self.up_runs < (FINE_UP_LOOKS if room[-1] >= hz+2 else FINE_ONE_LOOKS):
            return None
        if room[-1] < FINE_MUCH*hz and now-max(self.last_up, self.last_down) < FINE_CALM_S:
            return None
        most = max(hz+2, hz+(room[-1]-hz+1)//2)
        if self.back and load <= FINE_BACK*self.back[1]:              # a slow moment is over: straight back
            most = max(most, self.back[0])
        self.climbed_from = load
        self.last['why'] = 'up'
        return self.chosen(now, max((h for h in room if h <= most), default=room[0]))     # under the floor only rates over it are left

    def most_fine(self, now, hz, mean):
        """The highest rate the wall lets through (None: any), with whole rates: under the wall while it stands, the wall itself when
        its time is over. It counts only while the load looks as it did just before the step up that did not hold."""
        if self.wall_hz is None or hz >= self.wall_hz:
            self.wall_hz = None
            return None
        fresh = now-self.last_down < FINE_WINDOW*self.interval
        if (mean and self.wall_seen and not fresh
                and not FINE_WALL_NEAR[0]*self.wall_seen <= max(mean.values()) <= FINE_WALL_NEAR[1]*self.wall_seen):
            return None
        return self.wall_hz if now >= self.wall_until else self.wall_hz-1

    def walled(self, now, hz, rows):
        """Whether the wall stands: no rate from it up is chosen now."""
        if self.wall_hz is None:
            return False
        if now >= self.wall_until or hz >= self.wall_hz or rows and self.fits(rows, self.wall_hz, 0.0, WALL_EASY):
            self.wall_hz = None
            return False
        return True

    def wall(self, now, hz, want, busy_us, measured_hz):
        """The rate hz did not hold: the wall is hz; the rate to settle on, want or the whole Hz just under what the PCs made."""
        self.wall_wait = WALL_WAIT_S if now-self.wall_until > WALL_FORGET_S else min(WALL_WAIT_MAX_S, 2*self.wall_wait)
        self.wall_hz, self.wall_until = hz, now+self.wall_wait
        made = min(1e6/busy_us if busy_us else hz, hz if measured_hz is None else measured_hz)   # full: the load is the period
        return max(want, min(hz-1, int(WALL_MADE*made)))

    def floor_now(self, now, rows, slot, behind):
        """The lowest rate allowed now: the floor, unless the session could not make it for FLOOR_SLOW_S (then None for
        FLOOR_HOLD_S at least)."""
        if self.floor is None:
            return None
        slow = behind or bool(rows) and rows[slot]['step_us'] > 1000*FLOOR_BUSY_MS
        self.slow_since = (self.slow_since if self.slow_since is not None else now) if slow else None
        if self.slow_since is not None and now-self.slow_since >= FLOOR_SLOW_S:
            self.floor_off_until = now+FLOOR_HOLD_S
        return None if now < self.floor_off_until else self.floor

    def chosen(self, now, target):
        if self.last['why'] in ('up', 'floor', 'rebound'):
            self.last_up = now
        else:
            if now-self.last_up <= FLIP_S:    # the last step up did not hold: the next one waits longer
                cap = UP_WAIT_MAX_60HZ_S if self.rate_60hz else (GENTLE_UP_WAIT_MAX_S if self.gentle else UP_WAIT_MAX_S)
                self.up_wait = min(cap, 2*self.up_wait)
            self.last_down, self.last_down_why = now, self.last['why']
        self.down_runs = self.up_runs = self.behind_runs = 0
        self.up_target = None
        self.hold_until = now+self.settle_s
        self.last['to'] = target
        return target

    def summary(self):
        return {'min': self.lo, 'max': self.hi, 'keep': self.keep, 'up': self.up, 'interval_s': self.interval,
                'down_settle': self.down_settle, 'up_settle': self.up_settle, 'settle_s': self.settle_s, 'step_down': self.step_down,
                'step_up': self.step_up, 'up_wait_s': self.up_wait, 'frames': self.frames, 'gentle': self.gentle,
                **({'rate_60hz': True, 'warmup_epochs': self.warmup_epochs, 'rebound_hz': self.rebound_hz, 'wall_hz': self.wall_hz} if self.rate_60hz else {}),
                **({'rate_120hz': True} if self.rate_120hz else {}), **({'fine': True} if self.fine else {}),
                'loads_seen': self.loads_seen, 'last': self.last,
                'loads': {s: dict(v, at=round(v['at'], 3)) for s, v in sorted(self.loads.items())}}


def parse_range(text, rates):
    """--tick-dynamic MIN:MAX -> (min, max) of valid rates, min <= max."""
    try:
        lo, hi = (int(v) for v in text.split(':'))
    except ValueError:
        raise ValueError('--tick-dynamic takes MIN:MAX (two step rates)') from None
    if lo not in rates or hi not in rates or lo > hi:
        raise ValueError(f'--tick-dynamic MIN:MAX: two valid step rates, MIN <= MAX ({lo}:{hi})')
    return lo, hi


def session_range(text, start_hz, rate_120hz=None):
    """The relay's --tick-dynamic of a session: its native_gate_tick_dynamic ('MIN:MAX', quoted or not; None, false, off,
    nil: '' = a fixed rate), widened to hold the start rate (the probe's ticklog.arm_tick_dynamic does the same)."""
    text = str(text if text is not None else '').strip().strip('"').strip("'")
    if text in ('', 'false', 'off', 'nil'):
        return ''
    promote_120 = rate_120hz_enabled() if rate_120hz is None else bool(rate_120hz)
    lo, hi = parse_range(text, TICK_RATES_120HZ)
    if promote_120 and hi == 60:
        hi = 120
    return f'{min(lo, start_hz)}:{max(hi, start_hz)}'


def parse_load(fields):
    """NGLOAD|1|<token>|<slot>|<tick>|<busy_us>|<steps>|<max_us>|<hz>|<frame_us> split on '|' (token checked by the caller):
    (slot, tick, busy_us, steps, max_us, hz, frame_us) or None."""
    if len(fields) != 10 or fields[0] != 'NGLOAD' or fields[1] != str(LOAD_VERSION):
        return None
    values = fields[3:]
    if not all(v.isdigit() and (v == '0' or v[0] != '0') and len(v) <= 12 for v in values):
        return None
    slot, tick, busy, steps, top, hz, frame = map(int, values)
    if busy > 10**8 or top > 10**8 or frame > 10**8 or not steps or steps > 10**6:
        return None
    return slot, tick, busy, steps, top, hz, frame
