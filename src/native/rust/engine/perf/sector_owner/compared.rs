//! What of a player's own state the step check compares, with sector sharing. The check stays the whole one there: what is
//! nobody's is the same on every PC. Two things in it are not:
//! - By the rule `near` one PC works out the place around a player who is alone there. What that player does there with X4's
//!   help is this PC's own: the mode and the target X4 clears by itself, the autopilot, the groups, the drones, what X4
//!   answered to a click, who speaks to player 1, where exactly a player walks. So it is left out while the place has an
//!   owner, on every PC in the same steps, as the ship is (`PILOT_SHIPS`). The logs keep it.
//! - What was made while its sector had an owner has a number of each PC's own list for good, also once the sector is
//!   everybody's. As somebody's target it is compared by the key every PC knows it by (READING: no game had such a target
//!   yet, by neither rule).
//!
//! THE STEP IN WHICH THE PLACE BECOMES EVERYBODY'S IS LEFT OUT TOO. The check reads these words before X4 runs its scripts, and
//! right before those every PC begins anew what the player's computer did (`computers`). MEASURED (kit 0517, both logs):
//! docks17-start2 2,579 and docks17-own2 3,044, player 2 behind a take-off: the PC that had worked the place out had switched
//! the autopilot off, the other one still had it on, and in the next step it was off on both. That no script came to see the
//! two words is READING: the computers begin anew before any runs.
//!
//! `sown_cq_before`: players left out for that, one step at each opening around them; the same on every PC and above 0 where
//! players met. More than some hundred: the computers do not begin anew at all, and nothing is compared.
//! `sown_cq_left`: players left out, added up over the steps, `sown_cq_keyed`: targets named by a key; both the same on every
//! PC, and `sown_cq_sum` is made of them. `sown_cq_unknown`: targets with such a number and no key, compared as none: 0 is
//! expected. Which field is compared and why: docs/native/history/short_check.md.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, lockstep};

use super::{afoot, computers, leave};
use crate::determinism::attention::view_points;

/// The random word's domain of `SUM`, "X4LCOMPA".
const DOMAIN: u64 = 0x5834_4c43_4f4d_5041;

/// See the head of the file.
static LEFT: AtomicU64 = AtomicU64::new(0);
static BEFORE: AtomicU64 = AtomicU64::new(0);
static KEYED: AtomicU64 = AtomicU64::new(0);
static UNKNOWN: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&LEFT, &BEFORE, &KEYED, &UNKNOWN, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// One PC works out the place the player in `slot` is in, on foot or in a ship, or did until now, and nothing was told yet of
/// where they are on foot (`afoot`). The same on every PC in the same step.
pub(crate) fn is_apart(slot: u32) -> bool {
    super::is_near() && {
        let mut all = [(0, 0); view_points::PLAYERS_MAX];
        afoot::is_one(slot) || has_owner(view_points::player_sectors(&mut all), slot, super::owner_now)
    }
}

/// `sectors` has the player in `slot`, in a sector `owner` names a player for.
pub(super) fn has_owner(sectors: &[(u32, u64)], slot: u32, owner: impl Fn(u64) -> u32) -> bool {
    sectors.iter().any(|&(own, key)| own == slot && owner(key) != 0)
}

/// Once a step for each player: what is compared of the one in `slot`, whose target has the runtime ID `target`. None:
/// nothing. Else the number every PC knows the target by; 0: there is none.
fn target_of(slot: u32, target: u64) -> Option<u64> {
    if is_apart(slot) {
        note(&LEFT, slot, 0);
        return None;
    }
    if computers::is_to_settle(slot) {
        note(&BEFORE, slot, 0);
        return None;
    }
    if target == 0 || !super::requested() || !leave::only_here(target) {
        return Some(target);
    }
    let key = leave::key_by_all(target);
    note(if key.is_some() { &KEYED } else { &UNKNOWN }, slot, key.unwrap_or(0));
    Some(key.unwrap_or(0))
}

/// Count one.
fn note(counter: &AtomicU64, slot: u32, key: u64) {
    counter.fetch_add(1, Relaxed);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), slot.into(), key, 0, 0), Relaxed);
}

/// The part of the `PERF_FRESH` row: the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_cq_left", LEFT.load(Relaxed));
    row.u64("sown_cq_keyed", KEYED.load(Relaxed));
    row.u64("sown_cq_unknown", UNKNOWN.load(Relaxed));
    row.hex64("sown_cq_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_HANDS` row: the same on every PC.
pub(super) fn player_fields(row: &mut Row<'_>) {
    row.u64("sown_cq_before", BEFORE.load(Relaxed));
}

/// What the receipts of the pilots ask (presentation/ui/replay/ui_replay/ui_replay_kept_lua.h,
/// players/on_foot/pilot_foot_slots/pass.h).
mod to_c {
    use x4::c::slice_mut;

    x4::c_api_function! { [] x4sown player_apart(slot: u32) -> i32 = i32::from(super::is_apart(slot)) }
    x4::c_api_function! {
        [] x4sown compares(slot: u32, target: *mut u64) -> i32 = {
            let target = &mut slice_mut(target, 1)[0];
            let compared = super::target_of(slot, *target);
            *target = compared.unwrap_or(0);
            i32::from(compared.is_some())
        }
    }
}
