//! What sector owners save and cost, measured while playing. The time this PC works on sectors it decides for is what every
//! other PC saves (as far as that PC is as fast); the time the owners' own work takes is what this PC pays for it. A sector
//! left out by turns, as other parts are measured, would no longer be where the owner's is.
//! Counted: the Moves of owned sectors and the scripts of their ships and stations. Not counted: events X4 delivers to them
//! outside a Move, and path searches beside the step. So the row says a little less than is saved.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, gate, guard, os};

use super::{Decides, decides, local};

/// What the time is spent on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// The Moves of sectors this PC decides for.
    Moves,
    /// The scripts of what is in them.
    Scripts,
    /// The owners' own work: the wakes of the others' scripts held back,
    Hold,
    /// records and pieces of ships told,
    Tell,
    /// the records of a step done,
    Records,
    /// and the turns of sectors read, told and written.
    Turns,
}

/// The owners' own work.
const WORK: [Part; 4] = [Part::Hold, Part::Tell, Part::Records, Part::Turns];

/// The nanoseconds spent, by part; what runs inside something that is counted already is not counted again.
pub(super) struct Clock {
    /// By `Part`.
    spent: [AtomicU64; 2 + WORK.len()],
    /// Something is being counted.
    open: AtomicBool,
}

impl Clock {
    /// Nothing is spent.
    pub(super) const fn new() -> Self {
        Self { spent: [const { AtomicU64::new(0) }; 2 + WORK.len()], open: AtomicBool::new(false) }
    }

    /// From time `now` on, something is counted; None: something is already.
    pub(super) fn begin(&self, now: u64) -> Option<u64> {
        (!self.open.swap(true, Relaxed)).then_some(now)
    }

    /// What began at `since` is over at `now`; None: it was not counted.
    pub(super) fn end(&self, part: Part, since: Option<u64>, now: u64) {
        if let Some(since) = since {
            self.spent[part as usize].fetch_add(now.saturating_sub(since), Relaxed);
            self.open.store(false, Relaxed);
        }
    }

    /// The microseconds spent on `part`.
    pub(super) fn us(&self, part: Part) -> u64 {
        self.spent[part as usize].load(Relaxed) / 1_000
    }

    /// Nothing is spent, and nothing is counted.
    fn clear(&self) {
        self.spent.iter().for_each(|spent| spent.store(0, Relaxed));
        self.open.store(false, Relaxed);
    }
}

/// What a step's work at the turns is made of (`turns::go`), in this order.
#[derive(Clone, Copy, Debug)]
pub(super) enum Lap {
    /// What the last pass worked with, and the holds that are looked at behind a turn,
    Held,
    /// who has no turn any longer, the wings and the crossings kept back,
    Left,
    /// who gets a sector,
    Travels,
    /// which one stands next,
    Stands,
    /// the proofs of the turns before,
    Proofs,
    /// what flew on or opened, compared and mended,
    Mended,
    /// the reading itself
    Reads,
    /// and a save.
    Saves,
}

/// The nanoseconds of each.
static LAPS: [AtomicU64; Lap::Saves as usize + 1] = [const { AtomicU64::new(0) }; Lap::Saves as usize + 1];

/// Reads the clock from one lap to the next.
pub(super) struct Laps(u64);

impl Laps {
    /// The first one begins.
    pub(super) fn begin() -> Self {
        Self(os::now_ns())
    }

    /// `lap` is over, the next one begins.
    pub(super) fn over(&mut self, lap: Lap) {
        let now = os::now_ns();
        LAPS[lap as usize].fetch_add(now.saturating_sub(self.0), Relaxed);
        self.0 = now;
    }
}

/// The part of the PERF_NEWER row: `sown_tu_laps`, the microseconds of each `Lap`, in their order. Together they are
/// `sown_cl_turns_us`, but for the steps in which something else is counted already.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.key("sown_tu_laps");
    for (place, lap) in LAPS.iter().enumerate() {
        if place != 0 {
            row.append_char(b':');
        }
        row.append_u64(lap.load(Relaxed) / 1_000);
    }
}

/// This PC's.
static CLOCK: Clock = Clock::new();
/// The scope of the script that is counted and when it began; a scope at 0: none is.
static SCRIPT: Cell<(usize, u64)> = Cell::new((0, 0));

/// Another session begins.
pub(super) fn forget() {
    CLOCK.clear();
    LAPS.iter().for_each(|lap| lap.store(0, Relaxed));
    SCRIPT.set((0, 0));
}

/// Do `run` and count its time as `part`'s, also when X4 throws in it. On a helper with an owned ship (`fight_move::owned`) it
/// is not counted, and the ship does not wait for its turn for that.
pub(crate) fn count<R: Default>(part: Part, run: impl FnOnce() -> R) -> R {
    if !super::requested() || !gate::is_frame_thread() {
        return run();
    }
    let since = CLOCK.begin(os::now_ns());
    guard::finally(run, || CLOCK.end(part, since, os::now_ns()))
}

/// On the frame thread: X4 begins a script in the outermost scope `scope`; `context` is the script's of a ship or a station,
/// 0 for a mission's.
pub(super) fn script_begins(scope: usize, context: usize) {
    if context == 0 || !super::requested() {
        return;
    }
    if decides(local::context_sector(context)) == Decides::Here
        && let Some(since) = CLOCK.begin(os::now_ns())
    {
        SCRIPT.set((scope, since));
    }
}

/// On the frame thread: the scope `scope` ends, as it always does, also when X4 throws in it.
pub(super) fn script_ends(scope: usize) {
    let (counted, since) = SCRIPT.get();
    if counted != 0 && counted == scope {
        SCRIPT.set((0, 0));
        CLOCK.end(Part::Scripts, Some(since), os::now_ns());
    }
}

/// The part of the BACKGROUND row: microseconds since the session began.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("sown_cl_moves_us", CLOCK.us(Part::Moves));
    row.u64("sown_cl_scripts_us", CLOCK.us(Part::Scripts));
    row.u64("sown_cl_work_us", WORK.map(|part| CLOCK.us(part)).iter().sum());
    row.u64("sown_cl_hold_us", CLOCK.us(Part::Hold));
    row.u64("sown_cl_tell_us", CLOCK.us(Part::Tell));
    row.u64("sown_cl_records_us", CLOCK.us(Part::Records));
    row.u64("sown_cl_turns_us", CLOCK.us(Part::Turns));
}
