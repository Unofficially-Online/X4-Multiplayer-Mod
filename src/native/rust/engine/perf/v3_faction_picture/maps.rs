//! The map scenes a helper's picture leaves to slot 10: noted by the helper in X4's order, drawn by the frame thread after
//! the job was joined. At most `ROOM` in a picture (the HUD has two or three, a menu adds one).
//! X4's interface makes and drops map scenes in its own move, which never runs beside the job; when one ran between the
//! note and slot 10, the scenes may be gone: they are left out in this step, as every second step does anyway, are due at
//! once in the next (`holo_steponly::forget_scene`), and that next picture stays in line (`owed`), so none waits longer.
use core::sync::atomic::{
    AtomicBool, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::{Cell, Row};

use crate::perf::pres_hooks;
use crate::presentation::render::holo_steponly;

/// Scenes one picture can leave.
const ROOM: usize = 16;

/// What the helper noted: the map scene and the camera it is drawn for.
type Scene = (Opaque, Opaque);

/// The noted scenes, in X4's order.
struct List<const N: usize> {
    /// The scenes; the first `count` are set.
    scenes: [Cell<Scene>; N],
    /// How many.
    count: AtomicUsize,
}

impl<const N: usize> List<N> {
    /// Nothing noted.
    const fn new() -> Self {
        Self { scenes: [const { Cell::new((Opaque::NULL, Opaque::NULL)) }; N], count: AtomicUsize::new(0) }
    }

    /// Forget all.
    fn clear(&self) {
        self.count.store(0, Release);
    }

    /// One more; false without room. One thread at a time (X4 draws a picture's cameras one after the other).
    fn push(&self, scene: Scene) -> bool {
        let n = self.count.load(Relaxed);
        let Some(place) = self.scenes.get(n) else { return false };
        place.set(scene);
        self.count.store(n + 1, Release);
        true
    }

    /// The scenes, taken out.
    fn take(&self) -> impl Iterator<Item = Scene> + '_ {
        let n = self.count.swap(0, Acquire).min(N);
        self.scenes[..n].iter().map(Cell::get)
    }

    /// Something is noted.
    fn any(&self) -> bool {
        self.count.load(Acquire) != 0
    }
}

/// This step's.
static LIST: List<ROOM> = List::new();
/// X4's interface moved since the list was begun.
static UI_RAN: AtomicBool = AtomicBool::new(false);
/// Scenes were left out: the next picture draws them in line.
static OWED: AtomicBool = AtomicBool::new(false);

/// Scenes noted.
static NOTED: AtomicU64 = AtomicU64::new(0);
/// Scenes drawn in slot 10.
static DRAWN: AtomicU64 = AtomicU64::new(0);
/// Scenes left out because the interface ran in between.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Scenes without room.
static FULL: AtomicU64 = AtomicU64::new(0);

/// A picture leaves for the helper: nothing noted yet (frame thread, no job in flight).
pub(super) fn begin() {
    LIST.clear();
    UI_RAN.store(false, Relaxed);
}

/// Scenes were left out of the last picture; asked once.
pub(super) fn owed() -> bool {
    OWED.swap(false, Relaxed)
}

/// X4's interface moves (the MoveWorker, after the window's fence).
pub(crate) fn ui_ran() {
    UI_RAN.store(true, Relaxed);
}

/// X4 is about to draw `scene`: true when this thread draws for a player with an own company, whose map scenes slot 10
/// draws (then the caller leaves this one out).
pub(crate) fn note(scene: Opaque, camera: Opaque) -> bool {
    let company = pres_hooks::current().map_or(0, |binding| binding.faction_ptr);
    if company == 0 {
        return false;
    }
    if LIST.push((scene, camera)) {
        NOTED.fetch_add(1, Relaxed);
    } else {
        FULL.fetch_add(1, Relaxed);
        OWED.store(true, Relaxed);
        holo_steponly::forget_scene(scene);
    }
    true
}

/// The joined picture left map scenes to this slot 10 (frame thread).
pub(crate) fn due() -> bool {
    if !LIST.any() {
        return false;
    }
    if UI_RAN.load(Relaxed) {
        for (scene, _) in LIST.take() {
            holo_steponly::forget_scene(scene);
            LATE.fetch_add(1, Relaxed);
        }
        OWED.store(true, Relaxed);
        return false;
    }
    true
}

/// In place of X4's own picture call, inside its scopes: the noted scenes, in X4's order.
pub(crate) extern "C" fn draw(_picture: Opaque) {
    for (scene, camera) in LIST.take() {
        holo_steponly::draw_scene(scene, camera);
        DRAWN.fetch_add(1, Relaxed);
    }
}

/// The status row's fields.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("vfp_noted", NOTED.load(Relaxed));
    row.u64("vfp_drawn", DRAWN.load(Relaxed));
    row.u64("vfp_late", LATE.load(Relaxed));
    row.u64("vfp_full", FULL.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(n: usize) -> Scene {
        (Opaque::of_value(n), Opaque::of_value(n + 100))
    }

    /// Scenes come back once, in the order they were noted; one without room is refused.
    #[test]
    fn the_list_keeps_the_order() {
        let list = List::<3>::new();
        assert!(!list.any());
        assert!([1, 2, 3].into_iter().all(|n| list.push(scene(n))));
        assert!(!list.push(scene(4)) && list.any());
        assert!(list.take().map(|(s, c)| (s.value(), c.value())).eq([(1, 101), (2, 102), (3, 103)]));
        assert!(!list.any() && list.take().next().is_none());
        assert!(list.push(scene(5)));
        list.clear();
        assert!(!list.any());
    }

    /// Left-out scenes are owed once.
    #[test]
    fn what_is_left_out_is_owed_once() {
        OWED.store(true, Relaxed);
        assert!(owed() && !owed());
    }

    /// A thread without a player's binding draws every map scene itself.
    #[test]
    fn an_unbound_thread_notes_nothing() {
        assert!(!note(Opaque::of_value(1), Opaque::of_value(2)));
    }
}
