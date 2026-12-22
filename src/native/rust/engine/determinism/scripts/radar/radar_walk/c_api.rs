//! What the C unit sees of the radar walk while C code still reads it (tools/dev/rust_shell.py): its state for
//! the kept C part and the tests, the scan's entry, and X4's growth and walk (through the tests' stand-ins when
//! set). The pins, the page, the site's swap, check and restore stay C (c_kept*.h).
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::c::{Opaque, Volatile, c_char, c_int};
use crate::win_ffi::c_long;
use x4::data::{component, vector};
use x4::{Address, CText};

use super::scan_find::{Scan, scan_find};
use super::state::STATE;
use super::types::{CHECK_MAX, Descend, GrowFn, Mode, Vector, WalkFn};
use super::{bank_read, children_find, lua_export, status_write, warm};

/// The kept C part's arming (C's rwalk_arm): pins, page, the call; 1 when armed.
pub fn arm(mode: i32) -> bool {
    arm_c(mode) != 0
}

/// Pinned constant answers and the filter's stop bits. Zero means ask the actual filter.
pub fn answers(descend: Address, slots: &mut [usize; 2]) -> i32 {
    answers_c(descend.as_c().cast(), slots.as_mut_ptr())
}

/// X4's growth of the full vector `out` at its end `place` by `object` (the tests' stand-in when set).
pub fn grow(out: Address, place: Address, object: Address) {
    let grow = match STATE.grow_test.get() {
        Some(test) => test,
        None => vector::function::GROW_INSERT.entry().as_c_fn::<GrowFn>().expect("vector growth"),
    };
    let mut value = Opaque::of_value(object.value());
    grow(out.as_c().cast::<Vector>(), place.as_c().cast::<Opaque>(), &mut value);
}

/// X4's walk over the scan's arguments (the tests' stand-in when set).
pub fn walk_native(scan: &Scan) {
    let walk = match STATE.native_test.get() {
        Some(test) => test,
        None => component::function::COLLECT_DESCENDANTS.entry().as_c_fn::<WalkFn>().expect("X4's walk"),
    };
    walk(
        Opaque::of_value(scan.component.value()),
        scan.out.as_c().cast::<Vector>(),
        Opaque::of_value(scan.accept.value()),
        scan.descend.as_c().cast::<Descend>(),
        scan.clear,
    );
}

x4::c_api! {
    module "determinism/scripts/radar/radar_walk" prefix x4rwalk;
    state {
        rwalk_mode: Volatile<c_long> = STATE.mode;
        rwalk_installed: c_int = STATE.installed;
        rwalk_restored: c_int = STATE.restored;
        rwalk_intact: c_int = STATE.intact;
        rwalk_stage: CText = STATE.stage;
        rwalk_walks: Volatile<i64> = STATE.walks;
        rwalk_children: Volatile<i64> = STATE.children;
        rwalk_taken: Volatile<i64> = STATE.taken;
        rwalk_checked: Volatile<i64> = STATE.checked;
        rwalk_bad: Volatile<i64> = STATE.bad;
        rwalk_known_count: Volatile<i64> = STATE.known;
        rwalk_asked: Volatile<i64> = STATE.asked;
        rwalk_lean_pinned: c_int = STATE.lean_pinned;
        rwalk_failures: u64 = STATE.failures;
        rwalk_grow_test: Option<extern "C" fn(*mut Vector, *mut Opaque, *mut Opaque)> = STATE.grow_test;
        rwalk_native_test: Option<extern "C" fn(Opaque, *mut Vector, Opaque, *mut Descend, u8)> = STATE.native_test;
        rwalk_bank_test: c_int = STATE.bank_test;
    }
    functions {
        fn rwalk_entry(component: Opaque, out: *mut Vector, accept: Opaque, descend: *mut Descend, clear: u8) =
            scan_find(&Scan {
                component: Address::new(component.value()),
                out: Address::new(out as usize),
                accept: Address::new(accept.value()),
                descend: Address::new(descend as usize),
                clear,
            });
        fn rwalk_ask(filter: Opaque, object: Opaque) -> u8 =
            children_find::ask(Address::new(filter.value()), Address::new(object.value()));
        fn rwarm_search(worker: Address, objects: Address, n: usize, counts: Address) =
            warm::search(worker, objects, n, counts);
        fn rwalk_bank() -> usize = bank_read::bank_read();
        fn rwalk_status(out: *mut c_char, capacity: usize) -> c_int =
            x4::c::row(out, capacity, status_write::status_write);
    }
    lua {
        lua_radar_walk = lua_export::radar_walk;
        lua_radar_walk_status = lua_export::radar_walk_status;
    }
    imports {
        fn arm_c(mode: c_int) -> c_int = "rwalk_arm(mode)";
        fn answers_c(descend: *mut Descend, answers: *mut usize) -> c_int = "rwalk_answers(descend, answers)";
    }
    constants {
        RWALK_CHECK_MAX = CHECK_MAX;
        RWALK_OFF = Mode::OFF.value();
        RWALK_ON = Mode::ON.value();
        RWALK_CHECK = Mode::CHECK.value();
        RWALK_LEAN = Mode::LEAN.value();
        RWALK_LEAN_CHECK = Mode::LEAN_CHECK.value();
        RWALK_CHILDREN = component::proposed::VIEW_CHILDREN;
    }
    layouts {
        type rwalk_vector = Vector { begin: begin, end: end, room: room };
        type rwalk_descend = Descend { filter: filter, after: after };
    }
    c_includes {
        "determinism/scripts/radar/radar_walk/c_kept_site.h";
        "determinism/scripts/radar/radar_walk/c_kept_copy.h";
        "determinism/scripts/radar/radar_walk/c_kept.h";
    }
}
