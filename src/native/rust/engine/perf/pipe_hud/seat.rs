//! X4's menus go beside the picture only while this PC's own player sits. On foot X4's UI reads what the picture's walk
//! makes anew (`foot_way`: the way at the crosshair; one player's X4 ended there), so then the UI move stays on X4's own
//! thread, behind our own step, as with `X4MP_PIPE_HUD=1`.
//!
//! The question comes after our step and before the picture of the same step: nobody gets up between the two. After sitting
//! down `SETTLE` steps pass first: X4's crosshair for a walking player may still stand while the seat is taken.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::player;
use x4::{Row, image};

use crate::players::slots::pilot_slots::c_api::{canonical_player, own_slot, slot_player};

/// Steps in the seat before the menus may leave X4's own thread.
const SETTLE: u32 = 100;

/// Steps in the seat without a break, at most `SETTLE`.
static SAT: AtomicU32 = AtomicU32::new(0);
/// Steps whose UI move stayed because the player does not sit, or sits too short a time.
static STAYED: AtomicU64 = AtomicU64::new(0);
/// Times the player got up.
static ROSE: AtomicU64 = AtomicU64::new(0);

/// The steps in the seat after one more, `seated` or not.
const fn after(sat: u32, seated: bool) -> u32 {
    if !seated {
        0
    } else if sat < SETTLE {
        sat + 1
    } else {
        SETTLE
    }
}

/// This PC's player holds a control position. An unreadable one counts as none.
fn seated() -> bool {
    let slot = own_slot();
    let own = if slot < 2 { canonical_player() } else { slot_player(slot) };
    let none = image::read_global::<u32>(&player::global::CONTROL_POSITION_NONE);
    let held = if own.is_null() { None } else { own.offset(player::CONTROL_POSITION).read::<u32>() };
    matches!((held, none), (Some(held), Some(none)) if held != none)
}

/// One step more (MoveWorker, slot 6): the menus may go beside this step's picture.
pub(super) fn settled() -> bool {
    let before = SAT.load(Relaxed);
    let now = after(before, seated());
    SAT.store(now, Relaxed);
    ROSE.fetch_add(u64::from(before != 0 && now == 0), Relaxed);
    let may = now == SETTLE;
    STAYED.fetch_add(u64::from(!may), Relaxed);
    may
}

/// The rule's fields of the `PERF_ENGINE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("phud_sat", SAT.load(Relaxed));
    row.u64("phud_foot", STAYED.load(Relaxed));
    row.u64("phud_rose", ROSE.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Getting up counts at once, sitting down after `SETTLE` steps.
    #[test]
    fn up_at_once_down_after_a_while() {
        let mut sat = 0;
        for step in 1..=SETTLE + 50 {
            sat = after(sat, true);
            assert_eq!(sat == SETTLE, step >= SETTLE);
        }
        assert_eq!(after(sat, false), 0);
        assert_eq!(after(0, false), 0);
    }
}
