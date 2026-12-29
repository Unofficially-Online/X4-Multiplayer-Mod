//! Where the time of the menus' panel goes, with a menu open: from one of our calls to the next.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Row, os};

/// The parts of a step of that panel.
#[derive(Clone, Copy)]
pub(super) enum Part {
    /// X4 clears its lists and hands the events on.
    Before,
    /// The walk over the elements.
    Walk,
    /// The moves of the elements' values, up to the scene; before another hand-over, what ran between.
    Moves,
    /// The changed elements into the nodes.
    Take,
    /// The walk over the nodes.
    Nodes,
    /// The scripts and the rest of the update.
    Scripts,
}
/// Their number.
const PARTS: usize = 6;

/// When the last part ended.
static SINCE: AtomicU64 = AtomicU64::new(0);
/// The panel's update runs.
static UPDATE: AtomicU32 = AtomicU32::new(0);
/// A menu is open (the last walk's word).
static OPEN: AtomicU32 = AtomicU32::new(0);
/// Nanoseconds in every part: in X4's half, in ours.
static SPENT: [[AtomicU64; PARTS]; 2] = [const { [const { AtomicU64::new(0) }; PARTS] }; 2];

/// A menu is open.
pub(super) fn open() -> bool {
    OPEN.load(Relaxed) != 0
}

/// A walk found that a menu is open, or not.
pub(super) fn set_open(open: bool) {
    OPEN.store(u32::from(open), Relaxed);
}

/// The panel's update begins.
pub(super) fn begins() {
    SINCE.store(os::now_ns(), Relaxed);
    UPDATE.store(1, Relaxed);
}

/// A part ends here, and the next one begins. What runs before a hand-over outside the panel's update is not ours.
pub(super) fn ends(part: Part, half: usize) {
    let now = os::now_ns();
    let since = SINCE.swap(now, Relaxed);
    let foreign = matches!(part, Part::Moves) && UPDATE.load(Relaxed) == 0;
    if open() && !foreign {
        SPENT[half][part as usize].fetch_add(now.saturating_sub(since), Relaxed);
    }
    if matches!(part, Part::Scripts) {
        UPDATE.store(0, Relaxed);
    }
}

/// Microseconds a walk in every part, X4's half and ours: `v4m_before= v4m_walk= v4m_moves= v4m_take= v4m_nodes=
/// v4m_scripts=`.
pub(super) fn fields(row: &mut Row<'_>, walks: [u64; 2]) {
    let names = ["v4m_before", "v4m_walk", "v4m_moves", "v4m_take", "v4m_nodes", "v4m_scripts"];
    let mean = |half: usize, n: usize| SPENT[half][n].load(Relaxed) / 1000 / walks[half].max(1);
    for (n, name) in names.into_iter().enumerate() {
        row.u64(name, mean(0, n)).append_text("/").append_u64(mean(1, n));
    }
}
