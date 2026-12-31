//! What ends in the very step it was made. A thing gets the name all PCs know it by at the boundary behind its step
//! (`world_created`). An end X4 asks for before that can be told to nobody, so it went X4's way (`leave::hold_death`): at once,
//! on the PC that asked, whether it works the sector out or not, and counted nowhere.
//! MEASURED (shipped71, both logs): in 2,864 a ship fell apart in player 1's sector and let three parts of weapons fall, on both
//! PCs. By 2,866 the third was gone on player 2's PC, and nowhere else. The sector's turns named it from 5,439 on, no look could
//! help, and the meeting there waited to the end of the patience and opened out of step in 6,277. One of some 72,000 crates in
//! 40 games.
//! READING: X4 lays out what falls from a ship as it delivers that ship's death, behind our record, and two of its calls may end
//! such a thing at once: a ship touches the crate and takes it (0x3cbba0), or it goes out of sight and has no lifetime
//! (0x6d2520). MEASURED in the owner's save of 5,286: what fell from ships has one, X4 ends it 300 s after it was made. So the
//! copy of a ship took the third part on player 2's PC (INFERENCE, no row says so). A copy takes nothing any more (`loot`); the
//! last end that came here stands in the log, with X4's reason.
//!
//! So what a ship lays out or lets fall (`lone::is_laid`) stays on a PC that does not decide, as it would one step later. Its
//! owner's PC puts the end aside and tells it with one of its next messages, when the thing has its name: all PCs end it in
//! one step. An end X4 sets for later is part of laying the thing out, the same on every PC, and goes X4's way.
//!
//! Not covered: whatever else has a hull and ends without a name; `sown_nn_others` counts those.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, gate};

use super::events::count;
use super::{Decides, leave};

/// Ends of such things another PC decides: they stayed.
static STAYED: AtomicU64 = AtomicU64::new(0);
/// Those in this PC's sectors: told later.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// Those of other things: X4 did them. All three are each PC's own numbers.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// The last that stayed or was put aside: its runtime ID, the step, and X4's reason.
static LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// What becomes of the end of a thing without a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// X4 does it, on this PC;
    Now,
    /// nobody does: another PC decides;
    Never,
    /// this PC tells it when the thing has its name.
    Told,
}

/// X4 wants the end of a thing without a name now, where `who` decides; a ship laid it out or let it fall (`is_laid`).
pub(super) fn end(who: Decides, is_laid: bool) -> End {
    match who {
        Decides::Elsewhere if is_laid => End::Never,
        Decides::Here if is_laid => End::Told,
        _ => End::Now,
    }
}

/// It does not come to this `end` now. `put_aside`: the owner tells it later; false when there is no room, so X4 does it.
pub(super) fn is_kept(end: End, put_aside: impl FnOnce() -> bool) -> bool {
    match end {
        End::Now => false,
        End::Never => true,
        End::Told => put_aside(),
    }
}

/// X4 wants this `end` now, for the reason `why`, of the thing with the runtime ID `runtime`. See `is_kept`; it is counted.
pub(super) fn stays(runtime: u64, why: u32, end: End, put_aside: impl FnOnce() -> bool) -> bool {
    let is_kept = is_kept(end, put_aside);
    count(match end {
        _ if !is_kept => &OTHERS,
        End::Told => &ASIDE,
        _ => &STAYED,
    });
    if is_kept {
        for (own, value) in LAST.iter().zip([runtime, gate::tick(), why.into()]) {
            own.store(value, Relaxed);
        }
    }
    is_kept
}

/// Another session begins.
pub(super) fn forget() {
    [&STAYED, &ASIDE, &OTHERS].into_iter().chain(&LAST).for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_nn_stayed", STAYED.load(Relaxed));
    row.u64("sown_nn_aside", ASIDE.load(Relaxed));
    row.u64("sown_nn_others", OTHERS.load(Relaxed));
    let [last, step, why] = [0, 1, 2].map(|at: usize| LAST[at].load(Relaxed));
    row.hex_u64("sown_nn_last", leave::key_by_all(last).unwrap_or(0));
    row.u64("sown_nn_last_step", step);
    row.u64("sown_nn_last_why", why);
}
