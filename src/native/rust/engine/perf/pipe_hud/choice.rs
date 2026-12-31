//! `X4MP_PIPE_HUD=4`: which of two ways this step's picture takes; they exclude each other. Beside the player's camera
//! (`cameras.rs`) a step saves the shorter of the UI move and that camera's walk. The picture window
//! (perf/background/window.rs) draws slot 10 beside slots 7..9 and saves their time (never more than the picture, which
//! holds the walk: where slots 7..9 are the longer ones the window wins either way). In a battle the camera wins, in a
//! busy, quiet sector the window does (first A/B there, 23 Dec: the camera's way made the step 0.6 ms longer).
//! With `X4MP_PIPE_SOUND` 2 or 3 the sound update goes along with the UI move (3: or with the walk, whichever is shorter):
//! beside the camera the step saves the shorter side, beside the window the update is part of slots 7..9.
//! What the window saves is a mean over the steps that went its way: one in which none opened saved nothing and counts
//! as 0. (Until 24 Dec only open windows counted: at a client whose windows opened in the heavy first 38 steps and never
//! again, 24 ms stood there for the whole game, and no step went beside the camera.)
//! The clock chooses which thread draws, never what the simulation finds: both ways end before the step does, and two
//! clients that chose differently stay equal.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, os};

use crate::perf::background::window;
use crate::perf::pipe_sound;

/// One step in so many goes the window's way: what the window saves is only seen there.
const LOOK: u64 = 32;
/// Steps that wait for a first window; without one it saves nothing.
const PATIENCE: u64 = 64;
/// Handing the UI move over, applying its queue: what the camera's way must save on top, nanoseconds.
const COST: u64 = 150_000;
/// The dead band: how much more it must save before a step of the window's way is followed by one of the camera's.
const BAND: u64 = 300_000;
/// A new time weighs 1 / 16.
const WEIGHT: u64 = 16;

/// A running mean of nanoseconds; 0: nothing seen.
pub(crate) struct Typical(AtomicU64);

impl Typical {
    /// No value yet.
    pub(crate) const fn new() -> Self {
        Self(AtomicU64::new(0))
    }

    /// One more time.
    pub(crate) fn took(&self, ns: u64) {
        let old = self.0.load(Relaxed);
        self.0.store(if old == 0 { ns } else { old - old / WEIGHT + ns / WEIGHT }, Relaxed);
    }

    /// `body`, timed.
    pub(super) fn time<R>(&self, body: impl FnOnce() -> R) -> R {
        let start = os::now_ns();
        let result = body();
        self.took(os::now_ns().saturating_sub(start));
        result
    }

    /// The mean.
    pub(crate) fn get(&self) -> u64 {
        self.0.load(Relaxed)
    }
}

/// X4's UI move, on whichever thread.
pub(super) static UI: Typical = Typical::new();
/// The walk of the player's camera, on whichever thread.
pub(super) static WALK: Typical = Typical::new();
/// From a window's opening to the fence that waits for it, the MoveWorker's work beside the picture; 0 for a step that
/// went the window's way and had none.
static WINDOW: Typical = Typical::new();
/// A window's time came in since the last choice.
static OPENED: AtomicBool = AtomicBool::new(false);
/// The last choice was the window's way.
static WENT: AtomicBool = AtomicBool::new(false);

/// Steps that went without a window known.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// Steps left to the window.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Of those: a look at the window's way.
static LOOKS: AtomicU64 = AtomicU64::new(0);
/// Of those: waiting for a first window.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// Steps left to the window in which none opened.
static EMPTY: AtomicU64 = AtomicU64::new(0);
/// The way now: the camera's.
static CAMERA: AtomicBool = AtomicBool::new(false);
/// Changes of the way (the looks at the window are none).
static FLIPS: AtomicU64 = AtomicU64::new(0);

/// The camera's way saves more than the window's; `now` it is taken already.
fn better(now: bool, ui: u64, walk: u64, window: u64) -> bool {
    ui.min(walk) > window + COST + if now { 0 } else { BAND }
}

/// A window of this step was joined after `ns` (MoveWorker).
pub(crate) fn window_joined(ns: u64) {
    WINDOW.took(ns);
    OPENED.store(true, Relaxed);
}

/// The last step `went` the window's way: without a window it saved nothing. Whether that was so.
fn settle(window: &Typical, went: bool, opened: bool) -> bool {
    let empty = went && !opened;
    if empty {
        window.took(0);
    }
    empty
}

/// Step `tick` goes beside the camera (MoveWorker, slot 6).
pub(super) fn camera(tick: u64) -> bool {
    let empty = settle(&WINDOW, WENT.load(Relaxed), OPENED.swap(false, Relaxed));
    EMPTY.fetch_add(u64::from(empty), Relaxed);
    let window = WINDOW.get();
    let unknown = window == 0 && window::requested() && WAITED.fetch_add(1, Relaxed) < PATIENCE;
    let look = tick.is_multiple_of(LOOK) && window::requested();
    let now = CAMERA.load(Relaxed);
    let (helper, here) = pipe_sound::sides(UI.get(), WALK.get());
    let way = !unknown && better(now, helper, here, window);
    if way != now {
        CAMERA.store(way, Relaxed);
        FLIPS.fetch_add(1, Relaxed);
    }
    let camera = way && !look;
    WENT.store(!camera, Relaxed);
    LEFT.fetch_add(u64::from(!camera), Relaxed);
    LOOKS.fetch_add(u64::from(way && look), Relaxed);
    WAITS.fetch_add(u64::from(unknown), Relaxed);
    camera
}

/// The choice's fields of the `PERF_ENGINE` row. `phud_left` less `phud_look` and `phud_wait`: the window saved more.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("phud_left", LEFT.load(Relaxed)),
        ("phud_look", LOOKS.load(Relaxed)),
        ("phud_wait", WAITS.load(Relaxed)),
        ("phud_empty", EMPTY.load(Relaxed)),
        ("phud_flips", FLIPS.load(Relaxed)),
        ("phud_typ_ui", UI.get()),
        ("phud_typ_walk", WALK.get()),
        ("phud_typ_window", WINDOW.get()),
    ] {
        row.u64(name, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The battle goes beside the camera, the busy sector to the window, a short walk never pays the hand-over.
    #[test]
    fn the_longer_saving_wins() {
        for now in [false, true] {
            assert!(better(now, 6_500_000, 7_000_000, 1_000_000));
            assert!(!better(now, 1_700_000, 2_000_000, 2_300_000));
            assert!(!better(now, 5_800_000, 100_000, 0));
        }
    }

    /// Between the two limits the way stays as it is.
    #[test]
    fn the_dead_band_keeps_the_way() {
        let saving = 1_000_000 + COST + BAND / 2;
        assert!(better(true, saving, saving, 1_000_000) && !better(false, saving, saving, 1_000_000));
    }

    /// 38 heavy steps with a window, then none ever again: the camera's way within 60 steps.
    #[test]
    fn a_window_that_never_opens_again_is_forgotten() {
        let window = Typical::new();
        for _ in 0..38 {
            window.took(24_000_000);
            assert!(!settle(&window, true, true));
        }
        assert!(!better(false, 2_200_000, 2_500_000, window.get()));
        let steps = (1..=200).find(|_| {
            assert!(settle(&window, true, false));
            better(false, 2_200_000, 2_500_000, window.get())
        });
        assert!(steps.is_some_and(|steps| steps < 60), "{steps:?}");
    }

    /// A step beside the camera says nothing about the window; one odd second passes.
    #[test]
    fn only_the_windows_own_steps_count() {
        let window = Typical::new();
        window.took(2_000_000);
        assert!(!settle(&window, false, false) && window.get() == 2_000_000);
        window.took(400_000_000);
        for _ in 0..100 {
            window.took(2_000_000);
        }
        assert!(window.get() < 2_100_000, "{}", window.get());
    }

    /// The mean starts at the first time and follows slowly.
    #[test]
    fn a_mean_follows() {
        let mean = Typical::new();
        mean.took(1_600);
        assert_eq!(mean.get(), 1_600);
        mean.took(3_200);
        assert_eq!(mean.get(), 1_700);
    }
}
