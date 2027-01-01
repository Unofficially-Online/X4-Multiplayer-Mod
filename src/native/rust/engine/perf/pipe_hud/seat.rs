//! X4's menus go beside the picture while this PC's own player sits, and on foot too (`X4MP_HUD_ON_FOOT`, default on).
//! On foot X4's UI reads what the picture's walk makes anew, the way at the crosshair: one player's X4 ended there (25
//! Dec), and until 1 Jan the UI move stayed on X4's own thread then, behind our own step, as with `X4MP_PIPE_HUD=1`. That
//! way has its own door since (`foot_way`), and so have a target's outlines (`outlines`). MEASURED (main PC, 1 Jan, by
//! turns of 23 steps, `X4MP_PIPE_HUD=3`): 0.7 to 1.9 ms less a step for player 2 on foot, -0.1 to 1.0 for player 1.
//! `X4MP_HUD_ON_FOOT=0`: on foot at home, as before.
//!
//! The question comes after our step and before the picture of the same step: nobody gets up between the two. After sitting
//! down `SETTLE` steps pass first: X4's crosshair for a walking player may still stand while the seat is taken.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::player;
use x4::{Row, image};

use super::super::switches;
use super::foot_way;
use crate::players::slots::pilot_slots::c_api::{canonical_player, own_slot, slot_player};

/// Steps in the seat before the menus may leave X4's own thread.
const SETTLE: u32 = 100;

/// Steps in the seat without a break, at most `SETTLE`.
static SAT: AtomicU32 = AtomicU32::new(0);
/// Steps whose UI move stayed because the player does not sit, or sits too short a time.
static STAYED: AtomicU64 = AtomicU64::new(0);
/// Such steps whose UI move may go beside the picture all the same.
static WALKED: AtomicU64 = AtomicU64::new(0);
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// `X4MP_HUD_ON_FOOT`, read once: 1, or 0.
static ON_FOOT: AtomicU32 = AtomicU32::new(UNREAD);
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

/// A step with the menus beside its picture: behind `sat` steps in the seat, `on_foot` at any time.
const fn goes(sat: u32, on_foot: bool) -> bool {
    sat == SETTLE || on_foot
}

/// The menus go beside the picture on foot, too: never without the door for the way at the crosshair (`X4MP_PIPE_WAY=0`).
fn on_foot() -> bool {
    let known = ON_FOOT.load(Relaxed);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0; 2];
    let is_off =
        switches::setting(c"X4MP_HUD_ON_FOOT", &mut text) == 1 && text[0] == b'0' || !foot_way::has_door();
    ON_FOOT.store(u32::from(!is_off), Relaxed);
    !is_off
}

/// One step more (MoveWorker, slot 6): the menus may go beside this step's picture.
pub(super) fn settled() -> bool {
    let before = SAT.load(Relaxed);
    let now = after(before, seated());
    SAT.store(now, Relaxed);
    ROSE.fetch_add(u64::from(before != 0 && now == 0), Relaxed);
    let may = goes(now, now != SETTLE && on_foot());
    WALKED.fetch_add(u64::from(may && now != SETTLE), Relaxed);
    STAYED.fetch_add(u64::from(!may), Relaxed);
    may
}

/// The rule's fields of the `PERF_ENGINE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("phud_sat", SAT.load(Relaxed));
    row.u64("phud_foot", STAYED.load(Relaxed));
    row.u64("phud_rose", ROSE.load(Relaxed));
    row.u64("phud_walked", WALKED.load(Relaxed));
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

    /// In the seat as before, with the switch or without; on foot, and for a while after, only with it.
    #[test]
    fn on_foot_only_with_the_switch() {
        for sat in 0..SETTLE {
            assert!(goes(sat, true) && !goes(sat, false));
        }
        assert!(goes(SETTLE, true) && goes(SETTLE, false));
    }
}
