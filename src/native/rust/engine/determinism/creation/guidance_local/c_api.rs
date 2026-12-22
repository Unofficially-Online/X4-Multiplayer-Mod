//! What the C unit sees of guidance local while C code still reads it (tools/dev/rust_shell.py).
use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{galaxy, guidance};
use x4::{Address, CText};

use super::state::STATE;
use super::types::{RULE_MD, RULE_NONE, RULE_ROUTE};
use super::{frames_verify, lua_export, pins_verify, routes_resolve, session_arm, status_write};

/// The script RNG's frame kind of an MD scope (C's SCRIPT_RNG_MD, also its mask bit).
pub const FRAME_KIND_MD: u32 = 2;
/// The script RNG's frame state of a scope of the same cue as its owner (C's SR_SAME).
pub const FRAME_STATE_SAME: u32 = 3;
/// The MD timed RNG's site count (C's MD_TIMED_SITES).
pub const MD_TIMED_SITE_COUNT: u32 = 3;
/// The runtime IDs' set mode (C's RID_SET).
pub const RUNTIME_IDS_SET: i32 = 2;

x4::c_api! {
    module "determinism/creation/guidance_local" prefix x4glocal;
    state {
        glocal_on: Volatile<c_long> = STATE.on;
        glocal_armed: c_int = STATE.armed;
        glocal_stage: *const c_char = STATE.stage;
        glocal_md: Volatile<i64> = STATE.md;
        glocal_route: Volatile<i64> = STATE.route;
        glocal_unnamed: Volatile<i64> = STATE.unnamed;
    }
    functions {
        fn glocal_pins() -> c_int = flag(pins_verify::pins_verify());
        fn glocal_route_of(frames: *const u32, count: c_uint) -> c_uint =
            routes_resolve::route_of(refer_slice(frames, count as usize));
        fn glocal_arm() -> c_int = flag(session_arm::arm());
        fn glocal_frame() -> c_int = flag(frames_verify::frames_verify());
        fn glocal_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status_write);
    }
    lua {
        lua_guidance_local = lua_export::guidance_local;
        lua_guidance_local_status = lua_export::guidance_local_status;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn ui_thread() -> c_uint = "ui_thread";
        fn stats_active() -> c_int = "stats.active";
        fn rid_mode() -> c_int = "rid_mode";
        fn rid_sealed() -> c_int = "rid_sealed";
        fn rid_local_on() -> c_long = "InterlockedCompareExchange(&rid_local_on, 0, 0)";
        fn script_rng_armed() -> c_int = "script_rng_armed";
        fn script_rng_mask() -> c_uint = "script_rng_mask";
        fn script_rng_cue_installed() -> c_int = "script_rng_cue_installed";
        fn md_timed_armed() -> c_int = "md_timed_armed";
        fn md_timed_sites_installed() -> c_uint = "md_timed_sites_installed()";
        fn script_rng_active() -> c_long = "InterlockedCompareExchange(&script_rng_active, 0, 0)";
        fn script_rng_owned() -> c_int = "script_rng_owned()";
        fn md_timed_owned() -> c_int = "md_timed_owned()";
        fn current_frame() -> Address = "(unsigned char *)script_rng_current";
        fn frame_parent(frame: Address) -> Address = "(unsigned char *)((const script_rng_frame *)frame)->parent";
        fn frame_kind(frame: Address) -> c_uint = "((const script_rng_frame *)frame)->id.kind";
        fn frame_name_starts(frame: Address, prefix: CText, length: usize) -> c_int =
            "!strncmp(((const script_rng_frame *)frame)->id.name, prefix, length)";
        fn frame_name_empty(frame: Address) -> c_int = "!((const script_rng_frame *)frame)->id.name[0]";
        fn frame_state(frame: Address) -> c_uint = "((const script_rng_frame *)frame)->state";
    }
    constants {
        GLOCAL_ROUTE_FN = guidance::proposed::function::ROUTE.rva;
        GLOCAL_ROUTE_SIZE = guidance::proposed::function::ROUTE.size;
        GLOCAL_ROUTE_CALL = guidance::proposed::ROUTE_SEARCH_CALL;
        GLOCAL_ROUTE_RET = guidance::proposed::ROUTE_RETURN;
        GLOCAL_ROUTE_SEARCH = galaxy::proposed::function::ROUTE_SEARCH.rva;
        GLOCAL_NONE = RULE_NONE;
        GLOCAL_MD = RULE_MD;
        GLOCAL_ROUTE = RULE_ROUTE;
        SCRIPT_RNG_MD = FRAME_KIND_MD;
        SR_SAME = FRAME_STATE_SAME;
        MD_TIMED_SITES = MD_TIMED_SITE_COUNT;
        RID_SET = RUNTIME_IDS_SET;
    }
}
