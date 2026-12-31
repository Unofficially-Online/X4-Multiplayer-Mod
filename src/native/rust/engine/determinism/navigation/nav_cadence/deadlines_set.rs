//! The loaded deadlines re-based to "due now" before each admitted upkeep call: a loaded ship's obstacle-probe and
//! parameter refresh deadlines came from unkeyed draws while loading, so each client had its own. A block that is
//! off has its deadline pinned to the frame's time - dt; a block that is on gets it once, at the first call per
//! portable ID. Upkeep thread (the UI thread).
use x4::CText;
use x4::data::{component, navigation_controller, navigation_probe};
use x4::{Address, gate, math};

use super::c_api;
use super::state::{Deadlines, STATE, fail};
use super::types::{
    CREATED_TICK_LIMIT, CREATED_TICK_SHIFT, PROBE_TABLE, TABLE_FILL, TABLE_HASH, TABLE_HASH_SHIFT, world_key,
};

/// Insert-only ID table: 1 when `key` was new (now recorded), 0 when known, -1 when the table is full (C's
/// nav_first_call; the join's created-ID admission calls it too).
pub fn first_call(table: &mut [u64], count: &mut u32, key: u64) -> i32 {
    let mask = (PROBE_TABLE - 1) as u32;
    let mut h = ((key.wrapping_mul(TABLE_HASH) >> TABLE_HASH_SHIFT) as u32) & mask;
    for _ in 0..PROBE_TABLE {
        let slot = &mut table[h as usize];
        if *slot == key {
            return 0;
        }
        if *slot == 0 {
            if *count >= TABLE_FILL {
                return -1;
            }
            *slot = key;
            *count += 1;
            return 1;
        }
        h = (h + 1) & mask;
    }
    -1
}

/// `key` is in `table`: its first call is over.
pub fn had_call(table: &[u64], key: u64) -> bool {
    let mask = (PROBE_TABLE - 1) as u32;
    let from = (key.wrapping_mul(TABLE_HASH) >> TABLE_HASH_SHIFT) as u32;
    let slots = (0..PROBE_TABLE as u32).map(|n| table[(from.wrapping_add(n) & mask) as usize]);
    slots.take_while(|&slot| slot != 0).any(|slot| slot == key)
}

/// first_call on one kind's own table and count.
fn first_call_in(d: &Deadlines, key: u64) -> i32 {
    let mut count = d.count.get();
    let first = d.table.with_mut(|table| first_call(table, &mut count, key));
    d.count.set(count);
    first
}

/// first_call on the probe table (C's nav_probe_first_call).
pub fn probe_first_call(key: u64) -> i32 {
    first_call_in(&STATE.probe, key)
}

/// The runtime ID of the controller's ship; None when unreadable, absent or 0.
fn ship_runtime(controller: Address) -> Option<u64> {
    let ship = controller.offset(navigation_controller::OWNER).read::<usize>()?;
    if ship == 0 {
        return None;
    }
    let runtime = Address::new(ship).offset(component::RUNTIME_ID.offset).read::<u64>()?;
    (runtime != 0).then_some(runtime)
}

/// The portable key of the controller's ship, 0 when unmapped; its kind into `klass` (C's nav_controller_key).
fn controller_key(controller: Address, klass: &mut u32) -> u64 {
    *klass = world_key::NONE;
    match ship_runtime(controller) {
        Some(runtime) => c_api::world_identity_key(runtime, klass),
        None => 0,
    }
}

/// Every PC in the same step: somebody set when the probe of the ship that `controller` steers looks next, so its first call is
/// over (`set_probe`), on a PC that never had this ship near as well. Else that one makes it due at once when it comes near.
pub fn probe_is_set(controller: Address) {
    let key = controller_key(controller, &mut 0);
    if key != 0 {
        probe_first_call(key);
    }
}

/// The creation tick a created ID carries (0: created while loading). C's nav_created_tick.
pub fn created_tick(key: u64) -> u64 {
    (key >> CREATED_TICK_SHIFT) & CREATED_TICK_LIMIT
}

/// The frame counts of one kind back to zero when the tick changed.
fn roll_frame(d: &Deadlines) {
    if d.tick.get() != gate::tick() {
        d.tick.set(gate::tick());
        d.frame_pins.set(0);
        d.frame_inits.set(0);
    }
}

/// `due` pinned to `now` (a block that is off), counted when it changed.
fn pin_due(d: &Deadlines, at: Address, due: f64, now: f64) {
    if due.to_bits() != now.to_bits() {
        at.store_plain::<f64>(now);
        d.pins.set(d.pins.get() + 1);
        d.frame_pins.set(d.frame_pins.get() + 1);
    }
}

/// `now` set at an ID's first call (a block that is on), counted.
fn init_due(d: &Deadlines, at: Address, now: f64) {
    at.store_plain::<f64>(now);
    d.inits.set(d.inits.get() + 1);
    d.frame_inits.set(d.frame_inits.get() + 1);
    if d.first.get() == 0 {
        d.first.set(gate::tick());
    }
}

/// The obstacle-probe deadline of one upkeep call at frame time `time` (C's nav_probe_apply).
pub fn set_probe(controller: Address, time: f64) {
    let now = time - c_api::step_dt();
    if !math::isfinite(time) {
        return;
    }
    let Some(probe) = controller.offset(navigation_controller::PROBE).read::<usize>() else {
        return;
    };
    if probe == 0 {
        return;
    }
    let probe = Address::new(probe);
    let Some(on) = probe.offset(navigation_probe::ENABLED).read::<u8>() else {
        return;
    };
    let Some(due) = probe.offset(navigation_probe::DUE).read::<f64>() else {
        return;
    };
    let d = &STATE.probe;
    roll_frame(d);
    let mut klass = 0u32;
    let key = ship_runtime(controller).map_or(0, |runtime| c_api::world_identity_key(runtime, &mut klass));
    let first = if key != 0 { first_call_in(d, key) } else { 0 };
    if first < 0 {
        fail(CText::of(c"probe_table"));
        return;
    }
    if key == 0 {
        d.unmapped.set(d.unmapped.get() + 1);
    }
    let due_at = probe.offset(navigation_probe::DUE);
    if on == 0 {
        pin_due(d, due_at, due, now);
        return;
    }
    if first == 1 {
        init_due(d, due_at, now);
    }
}

/// The parameter refresh deadline of one upkeep call at frame time `time`; a ship created in an admitted frame
/// keeps the deadline that frame gave it (C's nav_params_apply).
pub fn set_params(controller: Address, time: f64) {
    let now = time - c_api::step_dt();
    if !math::isfinite(time) {
        return;
    }
    let Some(on) = controller.offset(navigation_controller::PARAMS_ENABLED).read::<u8>() else {
        return;
    };
    let Some(due) = controller.offset(navigation_controller::PARAMS_DUE).read::<f64>() else {
        return;
    };
    let d = &STATE.params;
    roll_frame(d);
    let mut klass = 0u32;
    let key = controller_key(controller, &mut klass);
    if key != 0 && klass == world_key::CREATED && created_tick(key) != 0 {
        d.created.set(d.created.get() + 1);
        return;
    }
    let first = if key != 0 { first_call_in(d, key) } else { 0 };
    if first < 0 {
        fail(CText::of(c"params_table"));
        return;
    }
    if key == 0 {
        d.unmapped.set(d.unmapped.get() + 1);
    }
    let due_at = controller.offset(navigation_controller::PARAMS_DUE);
    if on == 0 {
        pin_due(d, due_at, due, now);
        return;
    }
    if first == 1 {
        init_due(d, due_at, now);
    }
}
