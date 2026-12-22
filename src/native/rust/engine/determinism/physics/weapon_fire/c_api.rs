//! What the C unit sees of weapon fire while C code still reads it (gate.c, the join, the tests), the hook X4
//! calls through both slot-998 entries, and what the module asks of its C neighbours.
#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::too_many_arguments, clippy::type_complexity)]
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::weapon;
use x4::{Address, CText};

use super::state::STATE;
use super::types::*;
use super::{
    entries_install, entries_restore, lua_export, module_verify, pins_verify, shot_apply, status_write,
};

/// C's WFIRE_ORDINALS by its C name (an array length).
const WFIRE_ORDINALS: usize = ORDINALS;
/// C's WFIRE_FRAME_SHOTS by its C name (an array length).
const WFIRE_FRAME_SHOTS: usize = FRAME_SHOTS;

/// The address both entries hold while armed: the C shell's `wfire_shot` (the tests and the check compare the
/// entries with `(void *)wfire_shot`, so it is that one address in every use; declared in the card).
pub fn hook_code() -> Address {
    hook_code_c()
}

/// C's srow_done over a Rust buffer: the length to push, 0 for none.
pub fn status_done(name: CText, out: &mut [u8], answer: c_int) -> c_int {
    status_done_c(name, out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}

/// C's wfire_run with a test's original and word.
fn run_c(
    original: Option<ShotFn>,
    rng: *mut u64,
    weapon: Opaque,
    a2: Opaque,
    a3: Opaque,
    shot: u64,
    words: [u64; 8],
) -> f64 {
    shot_apply::shot_run(
        original.expect("wfire_run: original"),
        Word::from_c(rng),
        weapon,
        a2,
        a3,
        shot,
        ShotWords(words),
    )
}

x4::c_api! {
    module "determinism/physics/weapon_fire" prefix x4wf;
    state {
        wfire_installed: c_int = STATE.installed;
        wfire_restored: c_int = STATE.restored;
        wfire_swapped: c_uint = STATE.swapped;
        wfire_keyed: u64 = STATE.keyed;
        wfire_native: u64 = STATE.native;
        wfire_unmapped: u64 = STATE.unmapped;
        wfire_tick: u64 = STATE.tick;
        wfire_frame_keyed: u64 = STATE.frame_keyed;
        wfire_table_full: u64 = STATE.table_full;
        wfire_failures: Volatile<i64> = STATE.failures;
        wfire_stage: CText = STATE.stage;
        wfire_ordinals: [Ordinal; WFIRE_ORDINALS] = STATE.ordinals;
        wfire_frame_shot: [FrameShot; WFIRE_FRAME_SHOTS] = STATE.frame_shots;
        wfire_hold: Volatile<c_long> = STATE.hold;
        wfire_held: Volatile<i64> = STATE.held;
    }
    functions {
        fn wfire_shot(weapon: Opaque, a2: Opaque, a3: Opaque, shot: u64, a5: u64, a6: u64, a7: u64, a8: u64,
            a9: u64, a10: u64, a11: u64, a12: u64) -> f64 =
            shot_apply::shot_hook(weapon, a2, a3, shot, ShotWords([a5, a6, a7, a8, a9, a10, a11, a12]));
        fn wfire_run(original: Option<extern "C" fn(Opaque, Opaque, Opaque, u64, u64, u64, u64, u64, u64, u64, u64,
            u64) -> f64>, rng: *mut u64, weapon: Opaque, a2: Opaque, a3: Opaque, shot: u64, a5: u64, a6: u64,
            a7: u64, a8: u64, a9: u64, a10: u64, a11: u64, a12: u64) -> f64 =
            run_c(original, rng, weapon, a2, a3, shot, [a5, a6, a7, a8, a9, a10, a11, a12]);
        fn wfire_swap(i: c_uint, expected: *mut c_void, value: *mut c_void) -> c_int = flag(
            entries_install::entry_swap(i as usize, Address::new(expected as usize), Address::new(value as usize)));
        fn wfire_pins() -> c_int = flag(pins_verify::pins_verify());
        fn wfire_arm() -> c_int = flag(entries_install::module_arm());
        fn wfire_owned() -> c_int = flag(module_verify::module_owned());
        fn wfire_check() -> c_int = flag(module_verify::module_verify());
        fn wfire_restore() = entries_restore::entries_restore();
        fn wfire_status(out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = x4::Row::begin_c(out, capacity);
            status_write::status_write(&mut row)
        };
    }
    lua {
        lua_weapon_fire_rng = lua_export::weapon_fire_rng;
        lua_weapon_fire_rng_status = lua_export::weapon_fire_rng_status;
    }
    imports {
        fn world_identity_installed() -> c_int = "world_identity_installed";
        fn world_identity_key(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn world_key_none() -> c_uint = "WORLD_KEY_NONE";
        fn hook_code_c() -> Address = "(void *)wfire_shot";
        fn status_done_c(name: CText, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(name, out, capacity, answer)";
    }
    constants {
        WFIRE_DOMAIN = DOMAIN;
        WFIRE_FN = weapon::proposed::function::MAKE_SHOT.rva;
        WFIRE_ENTRIES = ENTRIES;
        WFIRE_STOP_REASON = STOP_REASON;
        WFIRE_ORDINALS = ORDINALS;
        WFIRE_FRAME_SHOTS = FRAME_SHOTS;
        WFIRE_NO_SHOT = NO_SHOT;
        WFIRE_LASTSHOT = weapon::LAST_SHOT_TIME;
    }
    layouts {
        type wfire_ordinal_t = Ordinal { key: key, tick: tick, count: count };
        type wfire_shot_t = FrameShot { key: key, shot: shot };
    }
}
