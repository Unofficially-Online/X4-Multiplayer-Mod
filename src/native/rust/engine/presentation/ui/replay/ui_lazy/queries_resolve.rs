//! The decision for each call of a lazy update (ul_ui_query): a UI query in an admitted frame that 'block' and
//! 'key' skip, or a call that runs natively. Every UI query is a row, and so is every call in the row window;
//! the simulation's own calls are counted by call site.
use x4::{Address, os};

use super::c_api;
use super::callers_count::count_caller;
use super::state::{STATE, bump};
use super::types::{
    BOOT_PHASE_FRAMES, CHAIN, FORCE_BYTE, MODE_BLOCK, TARGET_BUILD, TARGET_CARGO, TARGET_MAP, TARGET_NEED,
    TARGET_ORDERS, TARGET_TRADE,
};
use crate::perf::sector_owner::trade::follows;
use crate::perf::sector_owner::{built, local, missing};
use crate::presentation::ui::replay::ui_replay::ui_scope::{self, Fence};

/// X4's menus or their Lua ask before the first step, on the main thread, while the MoveWorker loads the world
/// (ui_guard/c_kept.h). An update they made then would be made on this PC alone. The load's own calls come on the
/// MoveWorker. No row: the identities are being read.
fn held_before_steps(mode: i32) -> bool {
    if mode < MODE_BLOCK
        || c_api::boot_mode() == 0
        || c_api::boot_phase() >= BOOT_PHASE_FRAMES
        || os::thread_id() != c_api::main_thread()
    {
        return false;
    }
    let (lua, display) = c_api::from_lua(&mut [0u32; CHAIN]);
    let is_held = lua || display;
    if is_held {
        STATE.early.bump();
    }
    is_held
}

/// 1 for a UI query that is skipped, also before the first step; 0: run natively (C's order of reads, counters and rows).
pub fn resolve_query(target: u32, container: Address, a1: u64, a2: u64) -> bool {
    let mode = STATE.mode.get();
    if mode == 0 || !(c_api::active() != 0 && c_api::boot_phase() == BOOT_PHASE_FRAMES) {
        return held_before_steps(mode);
    }
    if local::looks_for_us(container) {
        return true;
    }
    let to = STATE.window_to.get();
    // C reads stats.issued once per comparison
    let window =
        to != 0 && c_api::issued() >= STATE.window_from.get() && c_api::issued() <= STATE.window_to.get();
    let t = target as usize;
    if os::thread_id() != c_api::ui_thread() {
        bump(&STATE.other[t]);
        if window {
            let mut off = [0u32; CHAIN];
            c_api::from_lua(&mut off);
            c_api::record(target, container, &off, false, false, a1, a2, c_api::state_of(target, container));
        }
        return false;
    }
    if target == TARGET_CARGO && missing::is_noting() {
        return true;
    }
    let mut chain = [0u32; CHAIN];
    // Even a scoped call needs its image chain for display callers, per-site counts and UI_LAZY_ROW.
    let (stack, display) = c_api::from_lua(&mut chain);
    let lua = ui_scope::decide(Fence::Lazy, || stack, |inside| inside);
    if !lua && display {
        let skip = STATE.mode.get() >= MODE_BLOCK;
        if skip {
            STATE.display_blocked.bump();
            STATE.display_target.bump_at(t);
        } else {
            STATE.display_passed.bump();
        }
        if window {
            c_api::record(target, container, &chain, skip, false, a1, a2, c_api::state_of(target, container));
        }
        return skip;
    }
    if !lua {
        // What is built in an owned sector goes on when its owner says so; and one PC's work for an owned sector looks
        // at a container elsewhere.
        let held = (target == TARGET_BUILD)
            .then(|| built::hold(container, f64::from_bits(a1), a2 & FORCE_BYTE != 0))
            .flatten();
        let passes_supplier = || target == TARGET_CARGO && missing::passes_supplier(container);
        if held.unwrap_or_else(|| local::looks_past(container.value()) || passes_supplier()) {
            return true;
        }
        take_lacks(target, container, a1, a2);
        STATE.sim.bump_at(t);
        count_caller(target, &chain);
        if window {
            c_api::record(
                target,
                container,
                &chain,
                false,
                false,
                a1,
                a2,
                c_api::state_of(target, container),
            );
        }
        return false;
    }
    // A replayed call that forces the update, reaches a container's builds or a ship's trade orders,
    // sets a limit by the table of its needs, or runs nested inside an admitted replayed step (e.g. Container::UpdateTradeOffers
    // calling UpdateProduction/units) is a simulation step. So is all that every PC does behind an owner's record, which is
    // done in a call of the probe's; but what is built goes on only when its owner says so (`built`).
    let is_told = follows::is_told() && target != TARGET_BUILD;
    let depth = if is_told { 1 } else { STATE.replayed_depth.get() };
    if is_replayed_step(target, a1, a2, depth) && (is_told || c_api::replaying() != 0) {
        if is_told {
            follows::passed();
        }
        take_lacks(target, container, a1, a2);
        STATE.replayed.bump();
        if window {
            c_api::record(target, container, &chain, false, true, a1, a2, c_api::state_of(target, container));
        }
        return false;
    }
    STATE.lua.bump_at(t);
    let block = STATE.mode.get() >= MODE_BLOCK;
    if block {
        STATE.blocked.bump();
    }
    c_api::record(target, container, &chain, block, true, a1, a2, c_api::state_of(target, container));
    block
}

/// X4 goes on with this call, as every PC does in this step: what a container lacks for its builds follows from its slots.
fn take_lacks(target: u32, container: Address, a1: u64, a2: u64) {
    if target == TARGET_CARGO {
        missing::slots(container, f64::from_bits(a1), a2 & FORCE_BYTE != 0);
    }
}

/// Whether a replayed UI call is a simulation step rather than a passive UI query.
/// Nested calls inside an already-admitted replayed step (`depth > 0`, e.g. unforced cargo or unit
/// queries inside replayed `Container::UpdateTradeOffers`) belong to that step too.
fn is_replayed_step(target: u32, a1: u64, a2: u64, depth: u32) -> bool {
    (target == TARGET_CARGO && a2 & FORCE_BYTE != 0)
        || (target == TARGET_TRADE && a1 & FORCE_BYTE != 0)
        || target == TARGET_BUILD
        || target == TARGET_ORDERS
        || (target == TARGET_NEED && a2 & FORCE_BYTE != 0)
        || (depth > 0 && target != TARGET_MAP)
}

/// Return the cached capacity only when X4 considers it current. The kept detour computes
/// an uncached value with an exclusion that cannot match any of the ship's storage modules.
pub fn units_cached(container: Address) -> u64 {
    use x4::data::defensible::{UNIT_TOTAL, UNITS_PENDING};

    let dirty = container.offset(UNITS_PENDING).read::<u8>();
    cached_capacity(dirty, || container.offset(UNIT_TOTAL).read::<u32>())
}

/// All valid capacities fit in a 32-bit word. An unreadable cache also needs recomputing.
fn cached_capacity(dirty: Option<u8>, total: impl FnOnce() -> Option<u32>) -> u64 {
    if dirty == Some(0) {
        return total().map_or(u64::MAX, u64::from);
    }
    u64::MAX
}

/// Cases in which a zero on the refit screen would hide available storage.
#[cfg(test)]
mod capacity_tests {
    use super::super::types::{
        TARGET_CARGO_AFTER, TARGET_MONEY, TARGET_NOTE, TARGET_RESERVED, TARGET_RESERVED_ALL,
    };
    use super::*;

    /// Dirty caches are never consulted, even when the old value would be zero.
    #[test]
    fn recompute_when_dirty_or_unreadable() {
        assert_eq!(cached_capacity(Some(1), || unreachable!()), u64::MAX);
        assert_eq!(cached_capacity(None, || unreachable!()), u64::MAX);
        assert_eq!(cached_capacity(Some(0), || None), u64::MAX);
        for value in [0, 17, u32::MAX] {
            assert_eq!(cached_capacity(Some(0), || Some(value)), u64::from(value));
        }
    }

    /// Replayed forced cargo/trade updates and build updates run as simulation steps; unforced ones stay blocked
    /// at depth 0, while nested lazy updates inside an admitted replayed step (`depth > 0`) run too.
    #[test]
    fn replayed_step_targets_and_force_flags() {
        assert!(is_replayed_step(TARGET_CARGO, 0, 1, 0));
        assert!(!is_replayed_step(TARGET_CARGO, 1, 0, 0));
        assert!(!is_replayed_step(TARGET_CARGO, 0, 0x100, 0));

        assert!(is_replayed_step(TARGET_TRADE, 1, 0, 0));
        assert!(!is_replayed_step(TARGET_TRADE, 0, 1, 0));
        assert!(!is_replayed_step(TARGET_TRADE, 0x100, 0, 0));

        assert!(is_replayed_step(TARGET_BUILD, 0, 0, 0));
        assert!(is_replayed_step(TARGET_BUILD, 0, 1, 0));

        // Units (2) and map (4) are never top-level replayed steps.
        assert!(!is_replayed_step(2, 1, 1, 0));
        assert!(!is_replayed_step(4, 1, 1, 0));

        // A price asked by a replayed click notes nothing; one inside a replayed trade update does.
        assert!(!is_replayed_step(TARGET_NOTE, 1, 1, 0));
        assert!(is_replayed_step(TARGET_NOTE, 0, 0, 1));

        // The table of a container's needs: a replayed question leaves it alone; an order that cuts its limit to the
        // table (a2) fills it, and so does a replayed trade update.
        assert!(!is_replayed_step(TARGET_NEED, u64::MAX, 0, 0));
        assert!(is_replayed_step(TARGET_NEED, 0, 1, 0));
        assert!(is_replayed_step(TARGET_NEED, 0, 0, 1));

        // The money for a container's production: only a replayed trade update has it worked out and kept.
        assert!(!is_replayed_step(TARGET_MONEY, 1, 1, 0));
        assert!(is_replayed_step(TARGET_MONEY, 0, 0, 1));

        // A ship's orders: a replayed click prunes them on every client, as X4 does.
        assert!(is_replayed_step(TARGET_ORDERS, 0, 0, 0));
        // Reservations that are over: a replayed question leaves them; a replayed trade update takes them off.
        for target in [TARGET_RESERVED, TARGET_RESERVED_ALL, TARGET_CARGO_AFTER] {
            assert!(!is_replayed_step(target, 1, 1, 0));
            assert!(is_replayed_step(target, 0, 0, 1));
        }

        // Nested inside an admitted replayed step (e.g. UpdateTradeOffers calling unforced cargo/units):
        // cargo, trade, units, and build run; map (4) never does.
        assert!(is_replayed_step(TARGET_CARGO, 0, 0, 1));
        assert!(is_replayed_step(TARGET_TRADE, 0, 0, 1));
        assert!(is_replayed_step(2, 0, 0, 1));
        assert!(is_replayed_step(TARGET_BUILD, 0, 0, 1));
        assert!(!is_replayed_step(4, 1, 1, 1));
    }
}
