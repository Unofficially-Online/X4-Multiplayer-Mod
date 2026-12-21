//! A new schedule entry from a permit, at receive time: checked, written into the ring, and the plan's pilot delay
//! adopted before the first gated step (wire pilot records only).
use x4::CText;

use super::c_api::{
    issued_tick, opred_delay_adopted, own_slot, pearly_ready, pilot_config_valid, pilot_delay_covers_wire,
    pilot_early, pilot_wire_armed, predict_armed, protocol5_on, set_pilot_delay, set_pilot_delay_follows_lag,
    set_window_k,
};
use super::entries_verify::entry_valid;
use super::schedule_resolve::{entry, first_affected, set_entry};
use super::state::STATE;
use super::types::{CLIENTS, EPOCH_MAX, Entry, PILOT_MAX, Permit, STOP_PILOT, STOP_PLAN};

/// Records why a permit or entry was refused (C's adapt_why).
pub fn refuse(why: &'static core::ffi::CStr) {
    STATE.why.set(CText::of(why));
}

/// Arms the pilot modules with the plan's delay (C's adapt_pilot_adopt): true, or false when they cannot take it.
fn pilot_adopt(plan: &Entry) -> bool {
    if !pilot_wire_armed() {
        return true; // no wire pilot records: the delay is not used
    }
    if predict_armed() || issued_tick() != 0 {
        return false; // the prediction horizon is the armed delay
    }
    if plan.pilot < plan.lag.wrapping_add(1) && !pearly_ready() {
        return false; // players/input/pilot_early.h stages stock records only
    }
    if !pilot_config_valid(plan.pilot) || !pilot_delay_covers_wire(plan.pilot, plan.lag.wrapping_sub(1)) {
        return false;
    }
    set_pilot_delay(plan.pilot);
    opred_delay_adopted();
    true
}

/// Takes `e` as the next entry (C's adapt_adopt): 0, or the stop reason. The ring slot is written before the late
/// check and given back only on "entry_late", as C.
pub fn adopt(e: &Entry, completed: u64) -> u32 {
    if !entry_valid(e) {
        refuse(c"entry_refused");
        return STOP_PLAN;
    }
    let epoch = STATE.epoch.get();
    let held = entry(epoch);
    set_entry(epoch, *e); // counted below, once accepted
    if epoch != 0 {
        let follows = e.pilot != entry(epoch - 1).pilot;
        // Ahead of every tick it changes: this client has not sealed one of them.
        let first = first_affected(epoch);
        if first <= completed {
            set_entry(epoch, held);
            refuse(c"entry_late");
            return STOP_PLAN;
        }
        // Wire pilot records keep the plan's delay: a quiet tick would leave an apply tick unrecorded.
        if pilot_wire_armed() && first < e.start && !follows {
            refuse(c"pilot_quiet");
            return STOP_PILOT;
        }
    } else if !pilot_adopt(e) {
        refuse(c"pilot_delay");
        return STOP_PILOT;
    }
    if epoch != 0 && e.pilot != entry(epoch - 1).pilot {
        STATE.follows.set(1);
        set_pilot_delay_follows_lag(); // from here a record's delay is its proposal's lag
    }
    STATE.epoch.set(epoch + 1);
    if epoch + 1 == 1 {
        set_window_k(e.lag.wrapping_sub(1));
    }
    0
}

/// Hot-join (X4MJ JOIN_SEC_ADAPT): snapshot live protocol-5 adaptive state at save tick T (C's adapt_join_snapshot).
#[allow(clippy::too_many_arguments)]
pub fn join_snapshot(
    entry_start: &mut u64,
    cursor: &mut u64,
    kmax: &mut u32,
    epoch: &mut u32,
    lag: &mut u32,
    pilot: &mut u32,
    mask: &mut u32,
    follows: &mut u32,
    forward: &mut u32,
) -> bool {
    let ep = STATE.epoch.get();
    if !protocol5_on() || ep == 0 {
        return false;
    }
    let e = entry(ep - 1);
    *entry_start = e.start;
    *cursor = STATE.cursor.get();
    *kmax = STATE.kmax.get();
    *epoch = ep;
    *lag = e.lag;
    *pilot = e.pilot;
    *mask = STATE.dropped_mask.get();
    *follows = u32::from(STATE.follows.get() != 0);
    *forward = u32::from(STATE.forward.get() != 0);
    true
}

/// Hot-join admission (X4MJ JOIN_SEC_ADAPT): restore live protocol-5 schedule at `base_tick` (C's adapt_join_adopt).
#[allow(clippy::too_many_arguments)]
pub fn join_adopt(
    base_tick: u64,
    entry_start: u64,
    cursor: u64,
    epoch: u32,
    lag: u32,
    pilot: u32,
    mask: u32,
    follows: u32,
) -> bool {
    let min_pilot = if pilot_early() { lag } else { lag.wrapping_add(1) };
    if !protocol5_on()
        || epoch == 0
        || epoch > EPOCH_MAX
        || lag < 1
        || lag > STATE.kmax.get().wrapping_add(1)
        || pilot < min_pilot
        || pilot > PILOT_MAX
        || follows > 1
    {
        refuse(c"join_adapt");
        return false;
    }
    let e = Entry { start: entry_start, lag, pilot };
    if !pilot_adopt(&e) {
        refuse(c"join_pilot_delay");
        return false;
    }
    STATE.entries.with_mut(|all| all.fill(Entry::EMPTY));
    STATE.permits.with_mut(|all| all.fill(Permit::EMPTY));
    set_entry(epoch - 1, e);
    STATE.epoch.set(epoch);
    STATE.cursor.set(cursor);
    let slot = own_slot();
    let clean_mask = if (1..=CLIENTS as u32).contains(&slot) { mask & !(1u32 << (slot - 1)) } else { mask };
    STATE.dropped_mask.set(clean_mask);
    STATE.follows.set(i32::from(follows != 0));
    if follows != 0 {
        set_pilot_delay_follows_lag();
    }
    set_window_k(lag.wrapping_sub(1));
    STATE.final_tick.set(base_tick);
    true
}
