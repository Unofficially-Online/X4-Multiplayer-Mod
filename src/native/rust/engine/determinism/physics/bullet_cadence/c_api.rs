//! What the C unit sees of bullet cadence while C code still reads it (gate.c, the bullet module's Move wrapper,
//! the tests, the join cues), and what the module asks of its C neighbours.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{bullet, cutscene_manager};
use x4::{Address, CText};

use super::state::STATE;
use super::types::*;
use super::{
    lua_export, module_arm, module_verify, moves_count, patch_restore, pins_verify, site_read, status_write,
};

/// The sample C's Move wrapper hands over (C dereferences it unconditionally).
fn sample_of<'a>(c: *const Sample) -> &'a Sample {
    refer(c).expect("bullet_cadence_sample")
}

x4::c_api! {
    module "determinism/physics/bullet_cadence" prefix x4bc;
    state {
        bullet_cadence_mode: c_int = STATE.mode;
        bullet_cadence_installed: c_int = STATE.installed;
        bullet_cadence_restored: c_int = STATE.restored;
        bullet_cadence_patched: c_int = STATE.patched;
        bullet_cadence_active: Volatile<c_long> = STATE.active;
        bullet_cadence_frame: [Counts; 2] = STATE.frame;
        bullet_cadence_total: [Counts; 2] = STATE.total;
        bullet_cadence_tick: u64 = STATE.tick;
        bullet_cadence_first_later: u64 = STATE.first_later;
        bullet_cadence_unreadable: u64 = STATE.unreadable;
        bullet_cadence_failures: Volatile<i64> = STATE.failures;
        bullet_cadence_stage: CText = STATE.stage;
    }
    functions {
        fn bullet_cadence_block_ok() -> c_int = flag(pins_verify::block_verify());
        fn bullet_cadence_pins() -> c_int = flag(pins_verify::pins_verify());
        fn bullet_cadence_site() -> u16 = site_read::site_read();
        fn bullet_cadence_swap(expected: u16, value: u16) -> c_int = flag(site_read::site_swap(expected, value));
        fn bullet_cadence_enter_tls(bullet: *const c_void, c: *mut Sample, tls: *const u8) =
            moves_count::sample_take_at(
                Address::new(bullet as usize),
                sample_of(c.cast_const()),
                Address::new(tls as usize),
            );
        fn bullet_cadence_enter(bullet: *const c_void, c: *mut Sample) =
            moves_count::sample_take(Address::new(bullet as usize), sample_of(c.cast_const()));
        fn bullet_cadence_leave(bullet: *const c_void, c: *const Sample, other: c_uint) =
            moves_count::sample_count(Address::new(bullet as usize), sample_of(c), other);
        fn bullet_cadence_arm(mode: c_int) -> c_int = flag(module_arm::module_arm(mode));
        fn bullet_cadence_check() -> c_int = flag(module_verify::module_verify());
        fn bullet_cadence_owned() -> c_int = flag(module_verify::module_owned());
        fn bullet_cadence_restore() = patch_restore::patch_restore();
        fn bullet_cadence_status(out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = x4::Row::begin_c(out, capacity);
            status_write::status_write(&mut row)
        };
    }
    lua {
        lua_bullet_cadence = lua_export::bullet_cadence;
        lua_bullet_cadence_status = lua_export::bullet_cadence_status;
    }
    imports {
        fn ui_thread() -> u32 = "ui_thread";
        fn bullet_installed() -> c_int = "bullet_installed";
        fn bullet_owned() -> c_int = "bullet_owned()";
        fn accept_ui() -> c_int = "accept_ui()";
        fn status_done_c(name: CText, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(name, out, capacity, answer)";
    }
    constants {
        BULLET_CADENCE_SITE = bullet::proposed::site::UPDATE_FLIGHT_CADENCE_BRANCH_D50414.rva;
        BULLET_CADENCE_BLOCK = bullet::proposed::pin::UPDATE_FLIGHT_SCHEDULE_BLOCK.rva;
        BULLET_CADENCE_BLOCK_SIZE = bullet::proposed::pin::UPDATE_FLIGHT_SCHEDULE_BLOCK.size;
        BULLET_CADENCE_ORIGINAL = ORIGINAL;
        BULLET_CADENCE_PATCHED = PATCHED;
        BULLET_CADENCE_CUTSCENE = cutscene_manager::global::INSTANCE.rva;
        BULLET_CADENCE_OFF = mode::OFF;
        BULLET_CADENCE_EVERY = mode::EVERY;
        BULLET_CADENCE_OBSERVE = mode::OBSERVE;
    }
    layouts {
        type bullet_cadence_counts = Counts { moves: moves, tested: tested, same_frame: same_frame, later: later };
        type bullet_cadence_sample = Sample { now: now, next: next, last: last, valid: valid };
    }
}

/// C's srow_done over a Rust buffer: the length to push, 0 for none.
pub fn status_done(name: CText, out: &mut [u8], answer: c_int) -> c_int {
    status_done_c(name, out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}
