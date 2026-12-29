//! X4MP_SHAKE_BETWEEN (default `1`): the pictures between two steps show the shake of their own moment.
//!
//! render_display draws the eye moved on along its last step. A shake swings 8 or 10 times a second: thrown on along a
//! line it went two to three times as far as X4 lets it. So X4's links are asked for the step's own moment, for half a
//! step later and for the next step; a picture between them lies on the way from one to the next, never beyond, and
//! the rest of the eye's movement is moved on without the shake, as ever.
//!
//! `own_shake::seat` fills it with each table; render_display takes it over with the step's sample (`sampled`).
//! HEAD_OWN row, on every PC: `shake_between=on/drawn/most/odd`: pictures drawn between steps with a shake, the
//! farthest of them in micrometres a metre ahead (beside the steps' own `most` in `seat_shake` and `own_shake`),
//! tables on foot that were not as studied (left as before).
//! History: docs/native/history/pilot_walk_camera.md
use core::ffi::CStr;
use core::sync::atomic::Ordering::Relaxed;

use x4::{Address, AtomicI64, Cell, Flag, Row, float, math};

use super::Pose;
use super::turn::{self, Rows};
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_SHAKE_BETWEEN";
/// The step's own moment, half a step later, the next step.
pub const MOMENTS: usize = 3;
/// A longer step, in seconds, is no step: a break, another session.
const LONGEST: f64 = 0.25;

/// An eye's pose as render_display keeps it: three rows, then the place.
type Eye = [f64; 12];

/// Whether a step has a shake.
#[derive(Clone, Copy, PartialEq)]
enum Has {
    /// None.
    No,
    /// None any more: nothing of the step before is thrown on.
    Over,
    /// One.
    Now,
}

/// The shake of one step.
#[derive(Clone, Copy)]
struct Shaken {
    /// The rest counts only with one.
    has: Has,
    /// The eye seen from its player without it.
    rest: Pose,
    /// The same at the moments, with it.
    seen: [Pose; MOMENTS],
}

/// A step without a shake.
const NONE: Shaken = Shaken { has: Has::No, rest: [0.0; 16], seen: [[0.0; 16]; MOMENTS] };

/// The switch is on.
static ON: Flag = Flag::new(true);
/// With the step's table, until render_display takes it over.
static FILLED: Cell<Shaken> = Cell::new(NONE);
/// What the pictures of this step are drawn with.
static DRAWN: Cell<Shaken> = Cell::new(NONE);
/// The time of the last table.
static LAST: Cell<f64> = Cell::new(0.0);
/// The length of the last step, 0: unknown.
static STEP: Cell<f64> = Cell::new(0.0);
/// Pictures between steps, drawn with a shake.
static SHOWN: AtomicI64 = AtomicI64::new(0);
/// The farthest of them, in micrometres.
static MOST: AtomicI64 = AtomicI64::new(0);
/// Tables on foot that were not as studied.
static ODD: AtomicI64 = AtomicI64::new(0);

/// With the shakes' own switch.
pub fn arm() {
    let mut text = [0; 2];
    ON.set(!(switches::setting(SWITCH, &mut text) == 1 && text[0] == b'0'));
}

/// A new session.
pub fn reset() {
    FILLED.set(NONE);
    DRAWN.set(NONE);
    LAST.set(0.0);
    STEP.set(0.0);
    for counter in [&SHOWN, &MOST, &ODD] {
        counter.store(0, Relaxed);
    }
}

/// The moments a step's shake is asked for; a step is as long as the last one was, also when its table is filled again.
pub fn moments(now: f64) -> [f64; MOMENTS] {
    let gone = now - LAST.get();
    if gone != 0.0 {
        LAST.set(now);
        STEP.set(if gone > 0.0 && gone <= LONGEST { gone } else { 0.0 });
    }
    let step = STEP.get();
    [now, now + step / 2.0, now + step]
}

/// This step's table shows the eye as `seen[0]` from its player, `rest` without the shake.
pub fn fill(rest: Pose, seen: [Pose; MOMENTS]) {
    FILLED.set(Shaken { has: Has::Now, rest, seen });
}

/// A shaken table on foot was not as studied.
pub fn is_odd() {
    ODD.fetch_add(1, Relaxed);
}

/// render_display has taken the step's table: its pictures get this step's shake. Whether there is one, or was one a
/// step ago.
pub fn sampled() -> bool {
    let mut shaken = FILLED.get();
    FILLED.set(NONE);
    if shaken.has == Has::No && DRAWN.get().has == Has::Now {
        shaken.has = Has::Over;
    }
    DRAWN.set(shaken);
    ON.is_set() && shaken.has != Has::No
}

/// The shake this step's pictures are drawn with.
fn shake() -> Option<Shaken> {
    Some(DRAWN.get()).filter(|shaken| shaken.has == Has::Now)
}

/// `at`, the eye in its room as the table has it: without the shake.
pub fn off(at: Address) {
    if let Some(Shaken { rest, seen, .. }) = shake() {
        change(at, |eye| turned_to(&wide(&seen[0]), &wide(&rest), eye));
    }
}

/// `at`, the eye in its room without the shake: with that of `s` steps later.
pub fn on(at: Address, s: f64) {
    if let Some(Shaken { rest, seen, .. }) = shake() {
        change(at, |eye| turned_to(&wide(&rest), &seen_at(&seen, s), eye));
    }
}

/// `at`, the eye seen from its player as the table has it: `s` steps later.
pub fn row(at: Address, s: f64) {
    if let Some(Shaken { seen, .. }) = shake() {
        change(at, |_| seen_at(&seen, s));
    }
}

/// A picture is drawn with the eye at `at`, seen from its player.
pub fn drawn(at: Address) {
    if let (Some(Shaken { rest, .. }), Some(eye)) = (shake(), at.read::<Eye>()) {
        SHOWN.fetch_add(1, Relaxed);
        MOST.fetch_max(movement(&compose(&eye, &inverse(&wide(&rest)))), Relaxed);
    }
}

/// The eye at `at` becomes `made` of it.
fn change(at: Address, made: impl FnOnce(&Eye) -> Eye) {
    if let Some(eye) = at.read::<Eye>() {
        at.store_plain(made(&eye));
    }
}

/// `eye` in its room, which its player sees as `from`, when he sees it as `to`.
fn turned_to(from: &Eye, to: &Eye, eye: &Eye) -> Eye {
    compose(&compose(to, &inverse(from)), eye)
}

/// How far a point a metre ahead is moved by `eye`, in micrometres.
fn movement(eye: &Eye) -> i64 {
    let [x, y, z] = [eye[9] + eye[6], eye[10] + eye[7], eye[11] + eye[8] - 1.0];
    float::to_i64_c(math::sqrt(x * x + y * y + z * z) * 1e6)
}

/// The eye `s` steps later: on the way between the two moments around it.
fn seen_at(seen: &[Pose; MOMENTS], s: f64) -> Eye {
    let at = s.clamp(0.0, 1.0) * 2.0;
    if at < 1.0 { way(&seen[0], &seen[1], at) } else { way(&seen[1], &seen[2], at - 1.0) }
}

/// `share` of the way from one eye to the other, the turn about its one axis.
fn way(from: &Pose, to: &Pose, share: f64) -> Eye {
    let (from, to) = (wide(from), wide(to));
    let part = turn::part(&rows(&compose(&to, &inverse(&from))), share);
    let mut eye = compose(&eye_of(&part), &from);
    for axis in 9..12 {
        eye[axis] = from[axis] + (to[axis] - from[axis]) * share;
    }
    eye
}

/// The rows of `eye`.
fn rows(eye: &Eye) -> Rows {
    core::array::from_fn(|row| core::array::from_fn(|axis| eye[3 * row + axis]))
}

/// The eye with these rows and no way.
fn eye_of(rows: &Rows) -> Eye {
    core::array::from_fn(|i| if i < 9 { rows[i / 3][i % 3] } else { 0.0 })
}

/// X4's pose as render_display keeps it.
fn wide(pose: &Pose) -> Eye {
    core::array::from_fn(|i| f64::from(if i < 9 { pose[4 + i / 3 * 4 + i % 3] } else { pose[i - 9] }))
}

/// `inner`'s pose, seen from what `outer` is seen from.
fn compose(inner: &Eye, outer: &Eye) -> Eye {
    core::array::from_fn(|i| {
        let (first, axis) = (i / 3 * 3, i % 3);
        let turned: f64 = (0..3).map(|k| inner[first + k] * outer[3 * k + axis]).sum();
        if i < 9 { turned } else { turned + outer[i] }
    })
}

/// What `eye` is seen from, seen from `eye`.
fn inverse(eye: &Eye) -> Eye {
    let mut back = [0.0; 12];
    for axis in 0..3 {
        for row in 0..3 {
            back[3 * row + axis] = eye[3 * axis + row];
        }
    }
    for axis in 0..3 {
        back[9 + axis] = -(0..3).map(|k| eye[9 + k] * back[3 * k + axis]).sum::<f64>();
    }
    back
}

/// The HEAD_OWN row's part.
pub fn status(row: &mut Row) {
    row.int("shake_between", i32::from(ON.is_set()));
    for counter in [&SHOWN, &MOST, &ODD] {
        row.append_text("/").append_i64(counter.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turned by `angle` about the second axis, `x` to the side.
    fn swung(angle: f64, x: f64) -> Pose {
        let (s, c) = (math::sin(angle) as f32, math::cos(angle) as f32);
        [x as f32, 0.0, 0.0, 0.0, c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0]
    }

    /// Whether two eyes are one.
    fn same(a: &Eye, b: &Eye) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
    }

    /// A swing of ten a second at thirty steps: no picture goes beyond X4's own farthest, thrown on it would go more
    /// than twice as far.
    #[test]
    fn no_picture_goes_beyond_the_swing() {
        let swing = |t: f64| 0.0175 * math::sin(t * 10.0 * core::f64::consts::TAU);
        let (mut farthest, mut thrown) = (0.0_f64, 0.0_f64);
        for step in 0..300 {
            let t = f64::from(step) / 30.0 + 0.004;
            let seen = [0.0, 1.0 / 60.0, 1.0 / 30.0].map(|later| swung(swing(t + later), 0.0));
            for part in 0..=10 {
                let eye = seen_at(&seen, f64::from(part) / 10.0);
                farthest = farthest.max(math::asin(eye[6]).abs());
            }
            thrown = thrown.max((2.0 * swing(t) - swing(t - 1.0 / 30.0)).abs());
        }
        assert!(farthest <= 0.0176 && farthest > 0.014, "{farthest}");
        assert!(thrown > 2.0 * farthest, "{thrown}");
    }

    /// At the moments the eye is X4's, halfway between two of them half of the way.
    #[test]
    fn the_moments_are_x4s_own() {
        let seen = [swung(0.1, 0.0), swung(0.3, 0.2), swung(0.2, 0.0)];
        for (s, angle, x) in
            [(0.0, 0.1, 0.0), (0.25, 0.2, 0.1), (0.5, 0.3, 0.2), (1.0, 0.2, 0.0), (2.0, 0.2, 0.0)]
        {
            assert!(same(&seen_at(&seen, s), &wide(&swung(angle, x))), "{s}");
        }
    }

    /// The shake off and on again at the same moment changes nothing, in any room and with any rest.
    #[test]
    fn off_and_on_are_one_another() {
        let (rest, seen) = (wide(&swung(0.7, 0.3)), wide(&swung(0.8, 0.31)));
        let mut stood = wide(&swung(-1.1, 40.0));
        stood[10] = -3.0;
        let still = turned_to(&seen, &rest, &stood);
        assert!(!same(&still, &stood) && same(&turned_to(&rest, &seen, &still), &stood));
    }

    /// One step after the last shake nothing is thrown on; after that render_display is on its own.
    #[test]
    fn a_shake_ends_once() {
        reset();
        assert!(!sampled());
        fill(swung(0.0, 0.0), [swung(0.1, 0.0); MOMENTS]);
        assert!(sampled() && sampled() && !sampled());
    }

    /// A break is no step.
    #[test]
    fn a_step_is_as_long_as_the_last() {
        LAST.set(10.0);
        assert_eq!(moments(10.5), [10.5; MOMENTS]);
        assert_eq!(moments(10.75), [10.75, 10.875, 11.0]);
        assert_eq!(moments(10.75), [10.75, 10.875, 11.0]);
    }
}
