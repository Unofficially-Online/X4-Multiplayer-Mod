//! Names for the pieces of a step that `step_breakdown`'s phases leave in `other_us`, `render_us` and `ui_us`.
//!
//! The marks stand at places the gate is at already: no site of X4 is touched, and a step pays a handful of counter
//! readings for them. They go into the row every log has once in 200 steps (`STEP_BREAKDOWN`), as the mean of a step.
//!
//! In `other_us`, in the order of a step:
//! - `head_us`: from the step's begin on the window thread to the MoveWorker's first work: what the gate begins a step
//!   with, and the head of X4's frame (`step_gap` splits it in two and times three calls of X4 in it),
//! - `phys_us`: collisions: from the end of movement to the copy of the places: X4's physics scenes, the bodies that
//!   waited for theirs, and the small update of the player's camera before them,
//! - `anim_us`: the character animation as far as the MoveWorker does it or waits for it in its place,
//! - `tail_us`: from the end of the picture to the MoveWorker's wait for the next step,
//! - `back_us`: from there to the next step's begin, without the hold: the wait for small traffic and for the regions
//!   (it has clocks of its own, `MASS_TRAFFIC` and `REGION_PASS`), the step's report, and the gate's other work between
//!   two steps,
//! - `rest_us`: what still has no name: input, sound, and what X4 does between the copy and the menus.
//!
//! Inside other phases:
//! - `mwait_us`: the MoveWorker waits for X4's menus on their helper (nearly always inside `render_us`),
//! - `own_us`: our own step (inside `ui_us`),
//! - `xmenu_us`: X4's menus on the MoveWorker itself (on foot inside `ui_us`; else inside `render_us`),
//! - `extra_us`: pictures between two steps. They are in `render_us`; those drawn in the hold are not in `total_us`.
use core::sync::atomic::{
    AtomicBool, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Row, os};

use super::step_breakdown;
use crate::presentation::render::render_display;

/// A named piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Part {
    /// The step's begin to the MoveWorker's first work.
    Head = 0,
    /// The end of movement to the copy of the places.
    Collisions = 1,
    /// Character animation in its place.
    Animation = 2,
    /// The picture's end to the MoveWorker's wait.
    Tail = 3,
    /// From that wait to the next step's begin, without the hold.
    Back = 4,
    /// The wait for X4's menus on their helper.
    MenusWait = 5,
    /// Our own step.
    OwnStep = 6,
    /// X4's menus on the MoveWorker.
    MenusHere = 7,
    /// Pictures between two steps, outside the hold.
    Between = 8,
    /// Pictures between two steps inside the hold, which `total_us` leaves out.
    InHold = 9,
}

/// How many there are.
const PARTS: usize = 10;
/// The pieces that lie in `other_us`.
const IN_OTHER: [Part; 5] = [Part::Head, Part::Collisions, Part::Animation, Part::Tail, Part::Back];

/// A piece's begin, nanoseconds; 0: it is not open.
struct Mark(AtomicU64);

impl Mark {
    /// Not open.
    const fn new() -> Self {
        Self(AtomicU64::new(0))
    }

    /// The piece begins (again) at `now`.
    fn open(&self, now: u64) {
        self.0.store(now, Release);
    }

    /// It is open.
    fn is_open(&self) -> bool {
        self.0.load(Relaxed) != 0
    }

    /// How long it has been open at `now`; None: it was not. It is closed.
    fn close(&self, now: u64) -> Option<u64> {
        let from = self.0.swap(0, Acquire);
        (from != 0).then(|| now.saturating_sub(from))
    }
}

/// The pieces' clocks and their sums. Every `now` and every time is in nanoseconds.
struct Clocks {
    /// The sums of the open window of steps.
    window: [AtomicU64; PARTS],
    /// Microseconds a step in the last whole window.
    last: [AtomicU64; PARTS],
    /// What had no name there.
    rest: AtomicU64,
    /// `Part::Head` is open.
    head: Mark,
    /// `Part::Collisions` is open.
    collisions: Mark,
    /// `Part::Tail` is open.
    tail: Mark,
    /// `Part::Back` is open.
    back: Mark,
    /// The MoveWorker's frame is a step's, not an extra picture's.
    in_step: AtomicBool,
    /// Pictures outside the hold since `back` was opened.
    since: AtomicU64,
}

/// The session's clocks.
static CLOCKS: Clocks = Clocks::new();

impl Clocks {
    /// Nothing open, nothing counted.
    const fn new() -> Self {
        Self {
            window: [const { AtomicU64::new(0) }; PARTS],
            last: [const { AtomicU64::new(0) }; PARTS],
            rest: AtomicU64::new(0),
            head: Mark::new(),
            collisions: Mark::new(),
            tail: Mark::new(),
            back: Mark::new(),
            in_step: AtomicBool::new(false),
            since: AtomicU64::new(0),
        }
    }

    /// `ns` more of `part`.
    fn add(&self, part: Part, ns: u64) {
        if ns != 0 {
            self.window[part as usize].fetch_add(ns, Relaxed);
        }
    }

    /// `mark` is closed at `now`, and its time is `part`'s.
    fn end(&self, mark: &Mark, part: Part, now: u64) {
        if let Some(ns) = mark.close(now) {
            self.add(part, ns);
        }
    }

    /// The MoveWorker's frame begins. An extra picture's frame finds no step begun.
    fn worker_begins(&self, now: u64) {
        if let Some(ns) = self.head.close(now) {
            self.add(Part::Head, ns);
            self.in_step.store(true, Relaxed);
        }
    }

    /// A picture between two steps, in the hold or not.
    fn drawn_between(&self, ns: u64, in_hold: bool) {
        if in_hold {
            self.add(Part::InHold, ns);
        } else {
            self.add(Part::Between, ns);
            self.since.fetch_add(ns, Relaxed);
        }
    }

    /// The MoveWorker waits for its next frame, behind a step.
    fn worker_waits(&self, now: u64) {
        self.in_step.store(false, Relaxed);
        self.end(&self.tail, Part::Tail, now);
        self.since.store(0, Relaxed);
        self.back.open(now);
    }

    /// The next step is about to begin, after `idle_us` of hold.
    fn held(&self, now: u64, idle_us: u64) {
        if let Some(ns) = self.back.close(now) {
            let away = idle_us.saturating_mul(1000).saturating_add(self.since.swap(0, Relaxed));
            self.add(Part::Back, ns.saturating_sub(away));
        }
    }

    /// A window of `steps` steps is over; `other_us` is what the phases left of a mean step.
    fn window_over(&self, steps: u64, other_us: u64) {
        let mean = self.window.each_ref().map(|ns| ns.swap(0, Relaxed) / 1000 / steps.max(1));
        for (kept, us) in self.last.iter().zip(mean) {
            kept.store(us, Relaxed);
        }
        self.rest.store(rest(&mean, other_us), Relaxed);
    }

    /// The row's fields, behind the phases'.
    fn fields(&self, row: &mut Row<'_>) {
        let last = |part: Part| self.last[part as usize].load(Relaxed);
        for (name, us) in [
            ("head_us", last(Part::Head)),
            ("phys_us", last(Part::Collisions)),
            ("anim_us", last(Part::Animation)),
            ("tail_us", last(Part::Tail)),
            ("back_us", last(Part::Back)),
            ("rest_us", self.rest.load(Relaxed)),
            ("mwait_us", last(Part::MenusWait)),
            ("own_us", last(Part::OwnStep)),
            ("xmenu_us", last(Part::MenusHere)),
            ("extra_us", last(Part::Between) + last(Part::InHold)),
        ] {
            row.u64(name, us);
        }
    }
}

/// What has no name: `other_us` without the pieces in it. The phases' picture holds the ones drawn in the hold too,
/// which the step's whole time does not: `other_us` is too small by just them.
fn rest(mean: &[u64; PARTS], other_us: u64) -> u64 {
    let named: u64 = IN_OTHER.iter().map(|part| mean[*part as usize]).sum();
    (other_us + mean[Part::InHold as usize]).saturating_sub(named)
}

/// `ns` nanoseconds more of `part`.
pub(crate) fn add(part: Part, ns: u64) {
    CLOCKS.add(part, ns);
}

/// Window thread: a step begins.
pub(super) fn step_begins() {
    CLOCKS.head.open(os::now_ns());
}

/// MoveWorker: its frame begins.
pub(crate) fn worker_begins() {
    CLOCKS.worker_begins(os::now_ns());
}

/// MoveWorker: movement is over (said again when a wait for the paths behind it is over too).
pub(super) fn moved() {
    if CLOCKS.in_step.load(Relaxed) {
        CLOCKS.collisions.open(os::now_ns());
    }
}

/// MoveWorker: the copy of the places begins; only a step's first one ends the collisions.
pub(super) fn copies() {
    if CLOCKS.collisions.is_open() {
        CLOCKS.end(&CLOCKS.collisions, Part::Collisions, os::now_ns());
    }
}

/// MoveWorker: a picture of `ticks` counter ticks was drawn. Between two steps it is counted apart.
pub(super) fn drawn(ticks: u64) {
    if !CLOCKS.in_step.load(Relaxed) {
        let ns = step_breakdown::qpc_to_ns(ticks, step_breakdown::qpc_freq());
        CLOCKS.drawn_between(ns, render_display::in_hold());
    }
}

/// MoveWorker: the picture's place in the frame is over.
pub(crate) fn picture_ends() {
    if CLOCKS.in_step.load(Relaxed) {
        CLOCKS.tail.open(os::now_ns());
    }
}

/// MoveWorker: it waits for its next frame.
pub(crate) fn worker_waits() {
    if CLOCKS.in_step.load(Relaxed) {
        CLOCKS.worker_waits(os::now_ns());
    }
}

/// Window thread: the next step is about to begin, after `idle_us` of hold.
pub(super) fn held(idle_us: u64) {
    CLOCKS.held(os::now_ns(), idle_us);
}

/// See `Clocks::window_over`.
pub(super) fn window_over(steps: u64, other_us: u64) {
    CLOCKS.window_over(steps, other_us);
}

/// See `Clocks::fields`.
pub(super) fn fields(row: &mut Row<'_>) {
    CLOCKS.fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A microsecond.
    const US: u64 = 1_000;

    /// One step that begins at `at`, with a hold of 2,000 us behind it, seen from both threads.
    fn step(clocks: &Clocks, at: u64) {
        clocks.head.open(at);
        clocks.worker_begins(at + 300 * US);
        clocks.collisions.open(at + 5_000 * US);
        clocks.collisions.open(at + 5_100 * US); // the paths were waited for behind movement
        clocks.end(&clocks.collisions, Part::Collisions, at + 6_000 * US);
        clocks.end(&clocks.collisions, Part::Collisions, at + 7_000 * US); // a second copy ends nothing
        clocks.tail.open(at + 9_000 * US);
        clocks.worker_waits(at + 9_400 * US);
    }

    /// The pieces of a step, and what stays without a name.
    #[test]
    fn a_step_falls_into_its_pieces() {
        let clocks = Clocks::new();
        for n in 0..4 {
            let at = (1 + n * 20_000) * US;
            step(&clocks, at);
            clocks.held(at + 12_000 * US, 2_000);
        }
        // head 300, collisions 900, tail 400, back 2,600 less 2,000 of hold
        clocks.window_over(4, 3_000);
        let last = clocks.last.each_ref().map(|us| us.load(Relaxed));
        assert_eq!(last, [300, 900, 0, 400, 600, 0, 0, 0, 0, 0]);
        assert_eq!(clocks.rest.load(Relaxed), 3_000 - 2_200);
        clocks.window_over(4, 0);
        assert!(clocks.last.iter().all(|us| us.load(Relaxed) == 0), "a window begins with nothing");
    }

    /// An extra picture's frame begins no step, and its time is taken out of the way back, in the hold or not.
    #[test]
    fn a_picture_between_two_steps_is_no_step() {
        let clocks = Clocks::new();
        step(&clocks, US);
        let end = 9_401 * US;
        clocks.worker_begins(end + 100 * US);
        assert!(!clocks.in_step.load(Relaxed), "no step has begun");
        clocks.drawn_between(1_500 * US, true); // in the hold: the hold has it already
        clocks.drawn_between(700 * US, false);
        clocks.held(end + 4_000 * US, 2_000);
        clocks.window_over(1, 3_000);
        let last = |part: Part| clocks.last[part as usize].load(Relaxed);
        assert_eq!((last(Part::Back), last(Part::Between), last(Part::InHold)), (1_300, 700, 1_500));
        assert_eq!(clocks.rest.load(Relaxed), 3_000 + 1_500 - (300 + 900 + 400 + 1_300));
    }

    /// The row names every piece once, in microseconds a step.
    #[test]
    fn the_row_has_a_name_for_each() {
        let clocks = Clocks::new();
        for (part, us) in [(Part::MenusWait, 1_840), (Part::OwnStep, 2_570), (Part::MenusHere, 10)] {
            clocks.add(part, us * 200 * US);
        }
        clocks.add(Part::Animation, 50 * 200 * US);
        clocks.window_over(200, 3_900);
        let mut text = [0u8; 256];
        let mut row = Row::begin(&mut text);
        clocks.fields(&mut row);
        assert!(row.fits());
        let length = row.finish();
        assert_eq!(
            core::str::from_utf8(&text[..length]).expect("utf8"),
            "head_us=0 phys_us=0 anim_us=50 tail_us=0 back_us=0 rest_us=3850 mwait_us=1840 own_us=2570 xmenu_us=10 \
             extra_us=0"
        );
    }
}
