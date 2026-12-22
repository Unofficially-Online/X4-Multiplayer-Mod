//! What the C unit sees of the gate sweep while C code still reads it (tools/dev/rust_shell.py): its state for the
//! kept C part, the gate and the tests; the two gate entries X4 calls through its vtable; the tick, arming and
//! status. X4's functions are called through the table gsw_fn (set by the kept C pins, or a test). X4's functions,
//! the pins and the vtable swaps stay C (c_kept_fns.h, c_kept.h).
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::c::{CRITICAL_SECTION, Opaque, Volatile, c_char, c_int, c_uint};
use crate::win_ffi::c_long;
use x4::{Address, CText};

use super::crossings_hand::hand_over;
use super::entries_update::{trigger, update};
use super::lua_export;
use super::state::STATE;
use super::status_write::status_write;
use super::sweep_arm::arm;
use super::types::{DELAY, ENTRIES, Entry, Fns, GAP, STOP_REASON};

/// The value C's `void *` parameters carry.
fn opaque(at: Address) -> Opaque {
    Opaque::of_value(at.value())
}

/// X4's gate update (gsw_fn.update).
pub fn update_native(gate: Address) {
    let update = STATE.fns.update.get().expect("gate sweep: X4's update");
    update(opaque(gate));
}

/// X4's gate trigger (gsw_fn.trigger).
pub fn trigger_native(gate: Address, object: Address) {
    let trigger = STATE.fns.trigger.get().expect("gate sweep: X4's trigger");
    trigger(opaque(gate), opaque(object));
}

/// The gate's trigger disc (radius, half thickness), None when unknown (gsw_fn.disc).
pub fn disc(gate: Address) -> Option<(f32, f32)> {
    let disc = STATE.fns.disc.get().expect("gate sweep: disc");
    let (mut radius, mut half) = (0.0f32, 0.0f32);
    (disc(opaque(gate), &mut radius, &mut half) != 0).then_some((radius, half))
}

/// The thread's game time's address, None before X4 set the thread up (gsw_fn.now).
pub fn now() -> Option<Address> {
    let now = STATE.fns.now.get().expect("gate sweep: game time");
    let at = Address::new(now() as usize);
    (!at.is_null()).then_some(at)
}

/// The gate tick (gsw_fn.tick).
pub fn tick() -> u64 {
    let tick = STATE.fns.tick.get().expect("gate sweep: tick");
    tick()
}

/// IsClass of `component` (gsw_fn.is_class).
pub fn is_class(component: Address, class: u32) -> bool {
    let is_class = STATE.fns.is_class.get().expect("gate sweep: is_class");
    is_class(opaque(component), class as c_int) != 0
}

/// GetTransformRelativeTo of `ship` to `gate` at `time`, the matrix in and out (gsw_fn.gtr).
pub fn transform(ship: Address, matrix: &mut [f32; 16], time: f64, gate: Address) {
    let gtr = STATE.fns.gtr.get().expect("gate sweep: transform");
    gtr(opaque(ship), matrix.as_mut_ptr(), time, opaque(gate), 0);
}

/// View point `i`'s ship (NULL: none).
pub fn view_ship(i: u32) -> Address {
    view_ship_c(i)
}

x4::c_api! {
    module "determinism/navigation/gate_sweep" prefix x4gsw;
    state {
        gsw_entries: [Entry; 64] = STATE.entries;
        gsw_lock: CRITICAL_SECTION = STATE.lock;
        gsw_lock_ready: Volatile<c_long> = STATE.lock_ready;
        gsw_armed: c_int = STATE.armed;
        gsw_installed: c_int = STATE.installed;
        gsw_why: CText = STATE.why;
        gsw_check_why: CText = STATE.check_why;
        gsw_updates: Volatile<i64> = STATE.updates;
        gsw_crossings: Volatile<i64> = STATE.crossings;
        gsw_taken: Volatile<i64> = STATE.taken;
        gsw_fired: Volatile<i64> = STATE.fired;
        gsw_left: Volatile<i64> = STATE.left;
        gsw_fn: Fns = STATE.fns;
    }
    functions {
        #[hook] fn gsw_update(gate: Opaque) = update(Address::new(gate.value()));
        #[hook] fn gsw_trigger(gate: Opaque, object: Opaque) =
            trigger(Address::new(gate.value()), Address::new(object.value()));
        fn gsw_tick() = hand_over();
        fn gsw_arm() -> c_int = c_int::from(arm());
        fn gsw_status(out: *mut c_char, capacity: usize) -> c_int = x4::c::row(out, capacity, status_write);
    }
    lua {
        lua_gate_sweep = lua_export::gate_sweep;
        lua_gate_sweep_status = lua_export::gate_sweep_status;
    }
    imports {
        fn pins() -> c_int = "gsw_pins()";
        fn install() -> c_int = "gsw_install()";
        fn view_players_active() -> c_int = "view_mode == VIEW_PLAYERS && InterlockedCompareExchange(&view_active, 0, 0)";
        fn view_point_count() -> c_uint = "view_count < VIEW_MAX ? view_count : VIEW_MAX";
        fn view_ship_c(i: c_uint) -> Address = "(unsigned char *)x4_component_pointer(view_points[i])";
        fn view_id(i: c_uint) -> u64 = "view_ids[i]";
    }
    constants {
        GSW_STOP_REASON = STOP_REASON;
        GSW_ENTRIES = ENTRIES;
        GSW_DELAY = DELAY;
        GSW_GAP = GAP;
    }
    layouts {
        type gsw_entry = Entry {
            gate_id: gate_id, ship_id: ship_id, tick: tick, noted: noted, gate: gate, ship: ship, x: x, y: y, z: z,
            side: side, used: used, pending: pending, taken: taken, touched: touched,
        };
        type gsw_fns = Fns {
            update: update, trigger: trigger, gtr: gtr, now: now, tick: tick, is_class: is_class, disc: disc,
        };
    }
    c_includes {
        "determinism/navigation/gate_sweep/c_kept_fns.h";
        "determinism/navigation/gate_sweep/c_kept_pins.h";
        "determinism/navigation/gate_sweep/c_kept.h";
    }
}
