//! The step sample ring (X4MP_PICTURE_RING: exactly '1' turns it on; off until its two-client sync pair and the
//! frame captures pass). The step's display sample (the camera's chain and motion, the moving objects' generation)
//! is taken ONCE a step at one fixed point: slot 10's entry on the MoveWorker for a step frame (no extra or midstep
//! frame open), with no other client's slot scope and no foreign presenting scope open, before the stage's early
//! picture can consume the call. Every other call (a helper's early picture, a midstep or render-only frame, a
//! repeat in the same step) only reads the ring. The ring holds the steps of the newest two samples; their data are
//! the camera history (last pose + motion) and the items' two generations. A picture's display offset is counted
//! from the newest sample's step (the lag), so a picture drawn before its step's sample shows its present time,
//! and the shown time never goes back (held, counted). Per client: one X4 process presents one client.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

/// No sample yet (the gate's steps start at 1).
pub const NONE: u64 = 0;
/// The largest lag (in steps) a picture is drawn ahead of the newest sample; a staler ring draws at this.
pub const LAG_MAX: f64 = 2.0;
/// A shown time this far back is a new start (a resync or a restart), not a jump to hold.
pub const RESTART_STEPS: f64 = 4.0;

/// What a call at slot 10 does with the ring.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Take {
    /// The fixed point: take the step's sample now.
    Sample,
    /// Not the MoveWorker (a helper's early picture): read only.
    Helper,
    /// A midstep frame: read only.
    Midstep,
    /// A render-only (extra) frame: read only.
    Extra,
    /// Another client's slot scope or a foreign presenting scope is open: read only.
    Scope,
    /// This step is sampled already: read only.
    Repeat,
}

/// Refusal kinds in the counters' order.
const KINDS: usize = 5;

/// The facts of one call at slot 10's entry.
#[derive(Clone, Copy)]
pub struct Point {
    /// The step being issued.
    pub tick: u64,
    /// The caller is the MoveWorker (X4's frame thread).
    pub frame_thread: bool,
    /// A midstep frame is open.
    pub midstep: bool,
    /// A render-only frame is open.
    pub extra: bool,
    /// pstk_scope_slot: the slot scope open on this thread's frame (0 none).
    pub scope_slot: u32,
    /// pilot_present's scope is open.
    pub presenting: bool,
    /// The slot this client presents (1 = player 1).
    pub own: u32,
}

/// The decision, a pure function of the newest sample's step and the call.
pub fn decide(newest: u64, at: &Point) -> Take {
    if !at.frame_thread {
        Take::Helper
    } else if at.midstep {
        Take::Midstep
    } else if at.extra {
        Take::Extra
    } else if (at.scope_slot != 0 && at.scope_slot != at.own) || (at.presenting && at.own < 2) {
        Take::Scope
    } else if newest != NONE && at.tick <= newest {
        Take::Repeat
    } else {
        Take::Sample
    }
}

/// The ring after a sample of `tick`: [previous, newest].
pub fn push(ring: [u64; 2], tick: u64) -> [u64; 2] {
    [ring[1], tick]
}

/// How far (steps) the present step is ahead of the newest sample: None without a sample; at most LAG_MAX.
pub fn lag(newest: u64, issued: u64) -> Option<f64> {
    if newest == NONE {
        return None;
    }
    Some((issued.saturating_sub(newest) as f64).min(LAG_MAX))
}

/// The time to show for `wanted` after `last` was shown (NaN: nothing shown yet): never back, except a new start.
/// The flag: the picture was held at `last`.
pub fn forward(last: f64, wanted: f64) -> (f64, bool) {
    if last.is_nan() || wanted >= last || last - wanted > RESTART_STEPS {
        (wanted, false)
    } else {
        (last, true)
    }
}

/// Unread until the first use.
const UNREAD: u32 = u32::MAX;
/// The switch, read once.
static ON: AtomicU32 = AtomicU32::new(UNREAD);
/// The steps of the newest two samples: [previous, newest].
static RING: [AtomicU64; 2] = [AtomicU64::new(NONE), AtomicU64::new(NONE)];
/// The display time last shown (step + offset, f64 bits; NaN nothing yet).
static SHOWN: AtomicU64 = AtomicU64::new(f64::NAN.to_bits());
/// Samples taken at the fixed point.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// Calls that read only, by kind (helper, midstep, extra, scope, repeat).
static READ: [AtomicU64; KINDS] =
    [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];
/// Pictures drawn ahead of the newest sample (lag > 0).
static LAGGED: AtomicU64 = AtomicU64::new(0);
/// Pictures held at the last shown time (a backward jump refused).
static HELD: AtomicU64 = AtomicU64::new(0);

/// Unset or `'1'` enables `X4MP_PICTURE_RING` on experimental; `'0'` disables it.
pub(crate) fn switch(length: u32, first: u8) -> bool {
    matches!((length, first), (0, _) | (1, b'1'))
}

/// The switch, from the environment on first use.
pub fn on() -> bool {
    let value = ON.load(Relaxed);
    if value != UNREAD {
        return value == 1;
    }
    let mut text = [0; 4];
    let n = crate::perf::switches::setting(c"X4MP_PICTURE_RING", &mut text);
    let on = switch(n, text[0]);
    ON.store(u32::from(on), Relaxed);
    on
}

/// The newest sample's step (NONE none).
pub fn newest() -> u64 {
    RING[1].load(Relaxed)
}

/// Slot 10's entry: the decision for this call, counted; on Sample the caller samples and then calls `taken`.
pub fn point(at: &Point) -> Take {
    let take = decide(newest(), at);
    let kind = match take {
        Take::Sample => return take,
        Take::Helper => 0,
        Take::Midstep => 1,
        Take::Extra => 2,
        Take::Scope => 3,
        Take::Repeat => 4,
    };
    READ[kind].fetch_add(1, Relaxed);
    take
}

/// The step's sample was taken (true) or failed (false: the histories were reset, so the ring is emptied).
pub fn taken(tick: u64, ok: bool) {
    if !ok {
        clear();
        return;
    }
    let ring = push([RING[0].load(Relaxed), RING[1].load(Relaxed)], tick);
    RING[0].store(ring[0], Relaxed);
    RING[1].store(ring[1], Relaxed);
    TAKEN.fetch_add(1, Relaxed);
}

/// Forget the samples (the histories were dropped).
pub fn clear() {
    RING[0].store(NONE, Relaxed);
    RING[1].store(NONE, Relaxed);
}

/// The shift (steps) to add to the frame's display offsets: the lag behind the present step, minus what a held
/// picture takes back. `s_time` is the frame's offset from `issued`. 0 without a sample.
pub fn shift(issued: u64, s_time: f64) -> f64 {
    let Some(lag) = lag(newest(), issued) else {
        return 0.0;
    };
    if lag > 0.0 {
        LAGGED.fetch_add(1, Relaxed);
    }
    let wanted = issued as f64 + s_time;
    let (shown, held) = forward(f64::from_bits(SHOWN.load(Relaxed)), wanted);
    SHOWN.store(shown.to_bits(), Relaxed);
    if held {
        HELD.fetch_add(1, Relaxed);
    }
    lag + (shown - wanted)
}

/// The PIC-PREP fields: ring_on, ring_taken, ring_newest, ring_helper / _mid / _extra / _scope / _repeat,
/// ring_lagged, ring_held.
pub fn fields(row: &mut Row<'_>) {
    row.u64("ring_on", u64::from(ON.load(Relaxed) == 1));
    row.u64("ring_taken", TAKEN.load(Relaxed));
    row.u64("ring_newest", newest());
    for (name, kind) in
        ["ring_helper", "ring_mid", "ring_extra", "ring_scope", "ring_repeat"].into_iter().zip(&READ)
    {
        row.u64(name, kind.load(Relaxed));
    }
    row.u64("ring_lagged", LAGGED.load(Relaxed));
    row.u64("ring_held", HELD.load(Relaxed));
}

/// The native fixture (picture::selftest): order, the two-sample window, the fixed point only, present-time lag,
/// no backward jump. Pure: the ring's state is not touched.
pub fn selftest() -> bool {
    let at = Point {
        tick: 10,
        frame_thread: true,
        midstep: false,
        extra: false,
        scope_slot: 0,
        presenting: false,
        own: 1,
    };
    let ring = push(push(push([NONE, NONE], 1), 2), 3);
    ring == [2, 3]
        && decide(9, &at) == Take::Sample
        && decide(10, &at) == Take::Repeat
        && decide(9, &Point { frame_thread: false, ..at }) == Take::Helper
        && decide(9, &Point { midstep: true, ..at }) == Take::Midstep
        && decide(9, &Point { extra: true, ..at }) == Take::Extra
        && decide(9, &Point { scope_slot: 2, ..at }) == Take::Scope
        && lag(NONE, 10).is_none()
        && lag(9, 10) == Some(1.0)
        && lag(1, 10) == Some(LAG_MAX)
        && forward(3.75, 3.25) == (3.75, true)
        && forward(3.25, 3.75) == (3.75, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A step frame on the MoveWorker with no scope, at `tick`.
    fn step(tick: u64) -> Point {
        Point {
            tick,
            frame_thread: true,
            midstep: false,
            extra: false,
            scope_slot: 0,
            presenting: false,
            own: 1,
        }
    }

    /// The ring keeps the newest two in order.
    #[test]
    fn ring_order_and_two_sample_window() {
        let mut ring = [NONE, NONE];
        for tick in 1..=4 {
            ring = push(ring, tick);
        }
        assert_eq!(ring, [3, 4]);
        assert_eq!(push([NONE, NONE], 7), [NONE, 7]);
    }

    /// Only the fixed point samples, once a step.
    #[test]
    fn samples_once_a_step_at_the_fixed_point() {
        assert_eq!(decide(NONE, &step(1)), Take::Sample);
        assert_eq!(decide(9, &step(10)), Take::Sample);
        assert_eq!(decide(10, &step(10)), Take::Repeat);
        assert_eq!(decide(11, &step(10)), Take::Repeat);
    }

    /// A helper's call, a midstep, an extra frame and a foreign scope never sample, even for a new step.
    #[test]
    fn no_sample_inside_a_helper_or_midstep_call() {
        assert_eq!(decide(9, &Point { frame_thread: false, ..step(10) }), Take::Helper);
        assert_eq!(decide(9, &Point { midstep: true, ..step(10) }), Take::Midstep);
        assert_eq!(decide(9, &Point { extra: true, ..step(10) }), Take::Extra);
        assert_eq!(decide(9, &Point { scope_slot: 3, ..step(10) }), Take::Scope);
        assert_eq!(decide(9, &Point { presenting: true, ..step(10) }), Take::Scope);
        // Client k samples inside its own scope.
        assert_eq!(decide(9, &Point { scope_slot: 3, presenting: true, own: 3, ..step(10) }), Take::Sample);
        assert_eq!(decide(9, &Point { scope_slot: 2, own: 3, ..step(10) }), Take::Scope);
    }

    /// The lag counts from the newest sample's step, capped; none without a sample.
    #[test]
    fn present_time_selection() {
        assert_eq!(lag(NONE, 5), None);
        assert_eq!(lag(5, 5), Some(0.0));
        assert_eq!(lag(4, 5), Some(1.0));
        assert_eq!(lag(1, 9), Some(LAG_MAX));
        assert_eq!(lag(6, 5), Some(0.0));
    }

    /// Never back, except at a new start.
    #[test]
    fn no_backward_jump() {
        assert_eq!(forward(f64::NAN, 3.5), (3.5, false));
        assert_eq!(forward(3.5, 3.75), (3.75, false));
        assert_eq!(forward(3.75, 3.25), (3.75, true));
        assert_eq!(forward(100.0, 2.0), (2.0, false));
    }

    /// The early picture of step N (drawn before N's sample) shows N; the step frame after the sample shows N too.
    #[test]
    fn early_picture_shows_its_present_time() {
        let newest = 9;
        let early = lag(newest, 10).unwrap();
        assert_eq!(newest as f64 + early + 0.0, 10.0);
        let after = lag(10, 10).unwrap();
        assert_eq!(10.0 + after + 0.0, 10.0);
    }
}
