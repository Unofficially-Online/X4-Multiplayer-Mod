//! What the C unit sees of map fresh while C code still reads it (tools/dev/rust_shell.py), and the module's calls
//! into X4 and into map_specs' refresh.
use core::ptr;

use x4::Address;
use x4::c::*;

use super::gaps_count::{self, Transform};
use super::state::STATE;
use super::types::{HISTORY_TICKS, OBJECTS_MAX};
use super::{lua_export, places_apply, status_write, wants_write};
use x4::data;

/// map_specs' MSPEC_WANTS: the length of its wants ring.
pub const MAP_WANTS: u32 = 64;
/// map_specs' MSPEC_MAP_FLAGS: the map's own flags (the cached parent and the pose).
pub const MAP_FLAGS: u32 = 9;
/// map_specs' MSPEC_KIND_VIEW: the map behaviours' kind.
pub const KIND_VIEW: u32 = 8;
/// X4's own kind where something came to a thing or left it.
pub const KIND_CHANGED: u32 = 7;
/// map_specs' MSPEC_MAP_TRUNCATION: X4's class 'object' (nothing below an object).
pub const MAP_TRUNCATION: u32 = 0x49;

/// The tests' object lookup (mfresh_object_test): runtime ID -> object.
pub type ObjectTest = Option<extern "C" fn(u64) -> *mut u8>;

/// The tests' object lookup's answer for `runtime`; None when no test set one.
pub fn object_test(runtime: u64) -> Option<Address> {
    STATE.object_test.get().map(|find| Address::new(find(runtime) as usize))
}

/// map_specs' refresh (X4's own function, through its trampoline or the tests' stand-in) of `object`.
pub fn map_refresh(object: Address, kind: u32, flags: &u32, truncation: u32, horizon: f64) {
    let refresh = refresh_function().expect("mspec refresh");
    refresh(object.as_c().cast(), kind, ptr::from_ref(flags), truncation, horizon);
}

/// X4's world transform of `object` relative to `place` into `out` (component.get_world_transform, PTF_HIER).
pub fn world_transform(object: Address, out: &mut Transform, place: Address) {
    let transform: extern "C" fn(*mut void, *mut f32, *mut void, u64) -> *mut void =
        data::component::proposed::function::GET_WORLD_TRANSFORM.as_c_fn();
    transform(object.as_c().cast(), out.0.as_mut_ptr(), place.as_c().cast(), 0);
}

/// X4's transform of `object` relative to `place` at game time `time` into `out` (component.transform_relative_to,
/// PTF_GTR).
pub fn transform_relative_to(object: Address, out: &mut Transform, time: f64, place: Address) {
    let transform: extern "C" fn(*mut void, *mut f32, f64, *mut void, u8) =
        data::component::proposed::pin::TRANSFORM_RELATIVE_TO_WHOLE.as_c_fn();
    transform(object.as_c().cast(), out.0.as_mut_ptr(), time, place.as_c().cast(), 0);
}

x4::c_api! {
    module "presentation/ui/map_fresh" prefix x4mfresh;
    state {
        mfresh_added: Volatile<i64> = STATE.added;
        mfresh_missing: Volatile<i64> = STATE.missing;
        mfresh_faults: Volatile<i64> = STATE.faults;
        mfresh_object_test: Option<extern "C" fn(u64) -> *mut u8> = STATE.object_test;
        mfresh_key_test: Option<extern "C" fn(u64) -> u64> = STATE.key_test;
    }
    functions {
        fn mfresh_add(id: u64) -> c_int = flag(places_apply::add(id));
        fn mfresh_wants(out: *mut c_char, capacity: usize) -> c_int = {
            if capacity == 0 {
                0
            } else {
                // C writes out[0] at once: a NULL buffer faults there.
                assert!(!out.is_null(), "mfresh_wants out");
                flag(wants_write::wants(slice_mut(out.cast::<u8>(), capacity)))
            }
        };
        fn mfresh_row(id: u64, out: *mut c_char, capacity: usize) -> c_int = {
            match gaps_count::measure(id) {
                Some(measure) => row(out, capacity, |r| gaps_count::write(r, &measure)),
                None => 0,
            }
        };
        fn mfresh_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_map_fresh_wants = lua_export::map_fresh_wants;
        lua_map_fresh_add = lua_export::map_fresh_add;
        lua_map_fresh_row = lua_export::map_fresh_row;
        lua_map_fresh_status = lua_export::map_fresh_status;
    }
    imports {
        fn join_object(runtime: u64) -> Address = "join_object(runtime)";
        fn map_class(object: Address) -> c_uint = "mspec_class(object)";
        fn original_test() -> c_int = "mspec_original_test != NULL";
        fn installed() -> c_int = "mspec_installed";
        fn page_set() -> c_int = "mspec_page != NULL";
        fn refresh_function() -> Option<extern "C" fn(*mut void, u32, *const u32, u32, f64)> = "mspec_original_test ? mspec_original_test : (mspec_fn)(void *)(mspec_page + MSPEC_TRAMPOLINE)";
        fn want_runtime(i: c_uint) -> u64 = "mspec_wants[i].runtime";
        fn want_tick(i: c_uint) -> u64 = "mspec_wants[i].tick";
        fn issued() -> u64 = "stats.issued";
        fn world_identity_portable(runtime: u64) -> u64 = "world_identity_portable(runtime)";
        fn is_class(component: Address, class: c_uint) -> c_int = "tz_is_class(component, class)";
        fn asked_sector() -> i64 = "mspec_asked_sector";
        fn asked_highway() -> i64 = "mspec_asked_highway";
        fn asked_other() -> i64 = "mspec_asked_other";
        fn wants_full() -> i64 = "mspec_wants_full";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    constants {
        MFRESH_HISTORY = HISTORY_TICKS;
        MSPEC_WANTS = MAP_WANTS;
        MSPEC_MAP_FLAGS = MAP_FLAGS;
        MSPEC_KIND_VIEW = KIND_VIEW;
        MSPEC_MAP_TRUNCATION = MAP_TRUNCATION;
        MFRESH_OBJECTS = OBJECTS_MAX;
        MFRESH_CONTROLLER = data::positional::MOVEMENT_CONTROLLER;
        MFRESH_BANK = data::component::global::VIEW_CACHE_LATEST_INDEX.rva;
        PTF_HIER = data::component::proposed::function::GET_WORLD_TRANSFORM.rva;
        PTF_HIER_SIZE = data::component::proposed::function::GET_WORLD_TRANSFORM.size;
        PTF_GTR = data::component::proposed::pin::TRANSFORM_RELATIVE_TO_WHOLE.rva;
        PTF_GTR_SIZE = data::component::proposed::pin::TRANSFORM_RELATIVE_TO_WHOLE.size;
        BPOSE_TLS_INIT = data::thread_state::INITIALIZED;
        BPOSE_TLS_TIME = data::thread_state::GAME_TIME;
    }
}
