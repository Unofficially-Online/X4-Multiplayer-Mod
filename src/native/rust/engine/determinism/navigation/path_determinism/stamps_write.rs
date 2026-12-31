//! A stamping frame: the walk's controllers refreshed in the stamping order under the step's own game time, the
//! hashes of the order and the stamps (C: path_det_early, path_det_refresh_frame, path_det_frame).
use x4::c::Opaque;
use x4::data::{navigation_controller, pathing_manager, pathing_state, thread_state};
use x4::guard::finally;
use x4::{Address, Ordering};

use super::c_api;
use super::hashes_compute::{FNV_BASIS, mix};
use super::items_compute::{collect, elapsed_us};
use super::state::{STATE, TABLES, stage};
use super::types::Class;
use crate::perf::pipe_path::early as early_pass;

/// A controller refresh as X4's RefreshFromPathingState(controller) (or the hold's trampoline to it).
pub type Refresh = Option<extern "C" fn(Opaque)>;
/// X4's timer sync_thread_game_time(): the calling thread's game time becomes the step's.
pub type Sync = Option<extern "C" fn()>;

/// How far ahead the controllers' lines are prefetched.
const PREFETCH_CONTROLLER: usize = 16;
/// How far ahead the banks' state and transition entries are prefetched.
const PREFETCH_BANK: usize = 8;

/// The refreshed bank of a controller (a plain load, as X4's code reads it).
fn refreshed_bank(controller: Address) -> u32 {
    controller.offset(navigation_controller::REFRESHED_BANK).load_plain::<u32>()
}

/// The controller's refresh time, as the double's bits.
fn refresh_time(controller: Address) -> u64 {
    controller.offset(navigation_controller::proposed::REFRESH_TIME).load_plain::<u64>()
}

/// The test switch: client 1's own early reader refreshes the first controllers at a time one ulp later.
fn early(refresh: Refresh, tls: Address, count: u32, before: f64) {
    let slot = match STATE.early.slot_test.get() {
        Some(slot_test) => c_api::slot_test(slot_test),
        None => c_api::stats_slot(),
    };
    let every = STATE.early.every.get();
    let issued = c_api::stats_issued();
    if every == 0 || slot > 1 || issued == 0 || !issued.is_multiple_of(u64::from(every)) {
        return;
    }
    let at = x4::math::nextafter(before, f64::INFINITY);
    let mut i = 0;
    while i < count && i < STATE.early.count.get() {
        let c = TABLES.items.at(i as usize).controller;
        let cursor = refreshed_bank(c);
        tls.offset(thread_state::GAME_TIME).store_plain::<u64>(at.to_bits());
        refresh.expect("refresh")(Opaque::of_value(c.value()));
        tls.offset(thread_state::GAME_TIME).store_plain::<u64>(before.to_bits());
        STATE.early.calls.bump();
        if refreshed_bank(c) != cursor {
            STATE.early.refreshed.bump();
        }
        i += 1;
    }
}

/// Prefetch the controller 16 ahead, and the bank state and transition entry of the one 8 ahead.
fn prefetch_ahead(i: usize, count: usize, bank: u32) {
    if i + PREFETCH_CONTROLLER < count {
        let ahead = TABLES.items.at(i + PREFETCH_CONTROLLER).controller;
        x4::mem::prefetch(ahead);
        x4::mem::prefetch(ahead.offset(navigation_controller::proposed::REFRESH_TIME));
    }
    if i + PREFETCH_BANK < count {
        let ahead = TABLES.items.at(i + PREFETCH_BANK).controller;
        let state = ahead.offset(navigation_controller::STATE_SLOTS).load_plain::<Address>();
        let entry = ahead.offset(navigation_controller::TRANSITIONS).load_plain::<Address>();
        if !state.is_null() {
            x4::mem::prefetch(state.offset(
                bank as usize * pathing_state::BANK_SIZE as usize + pathing_state::APPROACHING_WAYPOINT_TIME,
            ));
        }
        if !entry.is_null() {
            x4::mem::prefetch(
                entry.offset(bank as usize * navigation_controller::proposed::TRANSITION_ENTRY_SIZE as usize),
            );
        }
    }
}

/// What one stamping pass counted and hashed.
#[derive(Default)]
struct Pass {
    /// The order hash.
    order: u64,
    /// The stamp hash.
    stamp: u64,
    /// Controllers refreshed onto `now`.
    stamped: u64,
    /// Controllers already current.
    current: u64,
    /// Controllers neither.
    stale: u64,
    /// Controllers restamped.
    restamped: u64,
}

/// Refresh every controller of the stamping order and hash the order and the stamps relative to the live bank.
fn controllers_refresh(refresh: Refresh, count: u32, bank: u32, now: f64) -> Pass {
    let none = x4::data::navigation_controller::proposed::REFRESHED_BANK_NONE;
    let mut pass = Pass { order: FNV_BASIS, stamp: FNV_BASIS, ..Pass::default() };
    for i in 0..count as usize {
        prefetch_ahead(i, count as usize, bank);
        let item = TABLES.items.at(i);
        let c = item.controller;
        let cursor = refreshed_bank(c);
        refresh.expect("refresh")(Opaque::of_value(c.value()));
        if cursor == bank && STATE.switches.restamp.load(Ordering::Relaxed) != 0 {
            // Current before the walk: the reader's stamp becomes the walk's.
            if refresh_time(c) != now.to_bits() {
                c.offset(navigation_controller::proposed::REFRESH_TIME).store_plain::<u64>(now.to_bits());
                pass.restamped += 1;
            }
        }
        let when = refresh_time(c);
        let after = refreshed_bank(c);
        let t = f64::from_bits(when);
        if cursor == bank {
            pass.current += 1;
        } else if after == bank && t == now {
            pass.stamped += 1;
        } else {
            pass.stale += 1;
        }
        if TABLES.items.at(i).klass != Class::LOCAL {
            // Only portable keys are comparable across clients.
            pass.order = mix(pass.order, TABLES.items.at(i).id);
            let relation: u32 = if after == bank {
                0
            } else if after == none {
                none
            } else {
                1
            };
            pass.stamp = mix(mix(mix(pass.stamp, TABLES.items.at(i).id), when), u64::from(relation));
        }
    }
    pass
}

/// The last walk's riding ships are stamped in this frame.
pub(crate) fn riders_add() {
    let total = &STATE.stamping.riders_total;
    total.set(total.get().wrapping_add(u64::from(STATE.walk.riders.get())));
}

/// One stamping frame. The thread's game time words are restored whatever happens inside (C's __finally).
#[allow(clippy::too_many_arguments)]
pub fn refresh_frame(
    refresh: Refresh,
    sync: Sync,
    manager: Address,
    tls: Address,
    nav_vtable: Address,
    read_bank: Address,
) -> bool {
    let mut count = 0u32;
    let mut skipped = 0u64;
    let t0 = x4::os::performance_counter();
    stage(c"collect");
    if manager.is_null() || tls.is_null() {
        return false;
    }
    let collected = collect(manager, nav_vtable, &mut count, &mut skipped);
    let t1 = x4::os::performance_counter();
    STATE.timings.collect_us.set(elapsed_us(t0, t1));
    let walk_only = if STATE.timings.collect_us.get() > STATE.timings.sort_us.get() {
        STATE.timings.collect_us.get() - STATE.timings.sort_us.get()
    } else {
        0
    };
    STATE.timings.collect_us.set(walk_only);
    if collected == 0 {
        return false;
    }
    stage(c"duplicate");
    if collected == 2 {
        return false;
    }
    let time_word = tls.offset(thread_state::GAME_TIME);
    let previous_word = tls.offset(thread_state::PREVIOUS_TIME);
    let saved_time = time_word.load_plain::<u64>();
    let saved_previous = previous_word.load_plain::<u64>();
    let ok = finally(
        || {
            let before = f64::from_bits(saved_time);
            if STATE.early.every.get() != 0 {
                early(refresh, tls, count, before); // the test switch: client 1's own early reader
            }
            sync.expect("sync")();
            let now = f64::from_bits(time_word.load_plain::<u64>());
            let bank = read_bank.load_plain::<u32>();
            stage(c"time");
            if !(x4::math::isfinite(now) && now > before && bank <= 1) {
                return false;
            }
            stage(c"refresh");
            let pass = controllers_refresh(refresh, count, bank, now);
            STATE.stamping.stamped.set(STATE.stamping.stamped.get().wrapping_add(pass.stamped));
            STATE.stamping.current.set(STATE.stamping.current.get().wrapping_add(pass.current));
            STATE.stamping.stale.set(STATE.stamping.stale.get().wrapping_add(pass.stale));
            STATE.stamping.skipped.set(STATE.stamping.skipped.get().wrapping_add(skipped));
            STATE.stamping.restamped.set(STATE.stamping.restamped.get().wrapping_add(pass.restamped));
            STATE.stamping.players_last.set(STATE.walk.players.get());
            STATE
                .stamping
                .players_total
                .set(STATE.stamping.players_total.get().wrapping_add(u64::from(STATE.walk.players.get())));
            riders_add();
            STATE.stamping.order_hash.set(pass.order);
            STATE.stamping.stamp_hash.set(pass.stamp);
            STATE.stamping.last_time.set(now.to_bits());
            STATE.stamping.last_count.set(count);
            STATE.stamping.last_bank.set(bank);
            STATE.stamping.frames.bump();
            stage(c"done");
            true
        },
        || {
            time_word.store_plain::<u64>(saved_time);
            previous_word.store_plain::<u64>(saved_previous);
        },
    );
    let t2 = x4::os::performance_counter();
    STATE.timings.refresh_us.set(elapsed_us(t1, t2));
    STATE.timings.total_us.set(elapsed_us(t0, t2));
    if STATE.timings.total_us.get() > STATE.timings.max_total_us.get() {
        STATE.timings.max_total_us.set(STATE.timings.total_us.get());
    }
    ok
}

/// The frame on MoveWorker: X4's thread state, the refresh (through the hold's trampoline when it would run
/// X4's original unchanged), the sync, the manager's read bank.
pub fn frame(manager: Address) -> bool {
    let slots = x4::tls::slot_array();
    if slots.is_null() || slots.load_plain::<Address>().is_null() {
        stage(c"tls");
        return false;
    }
    STATE.walk.thread.store(x4::os::thread_id(), Ordering::Relaxed);
    STATE.walk.inside.swap(1, Ordering::SeqCst);
    let mut refresh: Refresh =
        Some(navigation_controller::function::REFRESH_FROM_PATHING_STATE.as_c_fn::<extern "C" fn(Opaque)>());
    let direct =
        if STATE.switches.fast.load(Ordering::Relaxed) != 0 { c_api::nrw_walk_refresh() } else { None };
    if direct.is_some() {
        if STATE.switches.fast.load(Ordering::Relaxed) == 2 {
            STATE.stamping.direct_would.bump();
        } else {
            refresh = direct;
            STATE.stamping.direct.bump();
        }
    }
    let ok = refresh_frame(
        refresh,
        Some(early_pass::sync_fn()),
        manager,
        slots.load_plain::<Address>(),
        x4::image::address(navigation_controller::global::VTABLE.rva),
        x4::image::address(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva),
    );
    if direct.is_some() && c_api::nrw_walk_refresh().is_none() {
        STATE.stamping.scope_changed.bump(); // a phase of the hold opened during the walk
    }
    STATE.walk.inside.swap(0, Ordering::SeqCst);
    ok
}
