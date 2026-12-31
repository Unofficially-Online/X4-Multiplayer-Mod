//! The join world's shared state: the switches, counters, capacities, scratch tables and test stand-ins that
//! the status rows, the Lua setters, the tests and the module's own code read and write by their C names.
//! Each is a hub (`x4::hub!`): a Rust static exported under its C name, which the C shell declares `extern`;
//! the module's code reaches it in place through its c_api `c_vars` entry. Grouped by the part that uses it.

use crate::win_ffi::c_long;
use x4::Address;
use x4::c::{c_char, c_int, c_uint, void};
use x4::global::Cell;

use super::c_api;
use super::capture::records::ShgrWait;
use super::poses_restore::{GravdKeep, GravpSettled};
use super::records::*;

/// A C char array holding `text` and zeros after it (C's `char name[N] = "text"`).
const fn c_text<const N: usize>(text: &[u8]) -> [c_char; N] {
    let mut out = [0; N];
    let mut i = 0;
    while i < text.len() {
        out[i] = text[i] as c_char;
        i += 1;
    }
    out
}

// ---- admit/anit.h ----

x4::hub! {
    /// The switch: Lua setter at arming.
    pub static JOIN_ANIT_ON: Cell<c_int> = Cell::new(0) => "join_anit_on";
}
x4::hub! {
    /// ANIT: the count `dropped` (a status field; tests read it by name).
    pub static JOIN_ANIT_DROPPED: Cell<u64> = Cell::new(0) => "join_anit_dropped";
}
x4::hub! {
    /// ANIT: the count `equal` (a status field; tests read it by name).
    pub static JOIN_ANIT_EQUAL: Cell<u64> = Cell::new(0) => "join_anit_equal";
}
x4::hub! {
    /// ANIT: the count `made` (a status field; tests read it by name).
    pub static JOIN_ANIT_MADE: Cell<u64> = Cell::new(0) => "join_anit_made";
}
x4::hub! {
    /// ANIT: the count `other` (a status field; tests read it by name).
    pub static JOIN_ANIT_OTHER: Cell<u64> = Cell::new(0) => "join_anit_other";
}
x4::hub! {
    /// ANIT: the count `removed` (a status field; tests read it by name).
    pub static JOIN_ANIT_REMOVED: Cell<u64> = Cell::new(0) => "join_anit_removed";
}
x4::hub! {
    /// ANIT: the count `sources` (a status field; tests read it by name).
    pub static JOIN_ANIT_SOURCES: Cell<u64> = Cell::new(0) => "join_anit_sources";
}

// ---- admit/attention.h ----

x4::hub! {
    /// ATTN: the count `high` (a status field; tests read it by name).
    pub static JOIN_ATTN_HIGH: Cell<u64> = Cell::new(0) => "join_attn_high";
}
x4::hub! {
    /// ATTN: objects with a view bank whose level was not theirs, set right (the status row's attn_view=).
    pub static JOIN_ATTN_VIEW_LEVELS: Cell<u64> = Cell::new(0) => "join_attn_view_levels";
}
x4::hub! {
    /// ATTN: objects with a view bank whose parent is not theirs, counted only (the status row's attn_view=).
    pub static JOIN_ATTN_VIEW_PARENTS: Cell<u64> = Cell::new(0) => "join_attn_view_parents";
}
x4::hub! {
    /// The ATTN high n (status and tests read it by name).
    pub static JOIN_ATTN_HIGH_N: Cell<c_uint> = Cell::new(0) => "join_attn_high_n";
}
x4::hub! {
    /// The switch: Lua setter at arming.
    pub static JOIN_ATTN_SET_ON: Cell<c_int> = Cell::new(0) => "join_attn_set_on";
}
x4::hub! {
    /// The ATTN switch (its Lua setter at arming).
    pub static JOIN_ATTN_POST_ON: Cell<c_long> = Cell::new(0) => "join_attn_post_on";
}
x4::hub! {
    /// Events destroyed so (Interlocked).
    pub static JOIN_ATTN_SET_POSTED: Cell<i64> = Cell::new(0) => "join_attn_set_posted";
}
x4::hub! {
    /// ATTN: the count `set_calls` (a status field; tests read it by name).
    pub static JOIN_ATTN_SET_CALLS: Cell<u64> = Cell::new(0) => "join_attn_set_calls";
}
x4::hub! {
    /// ATTN: the count `set_dropped` (a status field; tests read it by name).
    pub static JOIN_ATTN_SET_DROPPED: Cell<u64> = Cell::new(0) => "join_attn_set_dropped";
}
x4::hub! {
    /// The ATTN set due (status and tests read it by name).
    pub static JOIN_ATTN_SET_DUE: Cell<[u64; 2]> = Cell::new([0; 2]) => "join_attn_set_due";
}
x4::hub! {
    /// ATTN: the count `set_kept` (a status field; tests read it by name).
    pub static JOIN_ATTN_SET_KEPT: Cell<u64> = Cell::new(0) => "join_attn_set_kept";
}
x4::hub! {
    /// ATTN: the count `set_loaded` (a status field; tests read it by name).
    pub static JOIN_ATTN_SET_LOADED: Cell<u64> = Cell::new(0) => "join_attn_set_loaded";
}
x4::hub! {
    /// ATTN: the count `set_refused` (a status field; tests read it by name).
    pub static JOIN_ATTN_SET_REFUSED: Cell<u64> = Cell::new(0) => "join_attn_set_refused";
}
x4::hub! {
    /// ATTN: the count `states_apart` (a status field; tests read it by name).
    pub static JOIN_ATTN_STATES_APART: Cell<u64> = Cell::new(0) => "join_attn_states_apart";
}
x4::hub! {
    /// ATTN: the count `states_calls` (a status field; tests read it by name).
    pub static JOIN_ATTN_STATES_CALLS: Cell<u64> = Cell::new(0) => "join_attn_states_calls";
}
x4::hub! {
    /// ATTN: the count `states_computed` (a status field; tests read it by name).
    pub static JOIN_ATTN_STATES_COMPUTED: Cell<u64> = Cell::new(0) => "join_attn_states_computed";
}
x4::hub! {
    /// ATTN: the count `states_drift` (a status field; tests read it by name).
    pub static JOIN_ATTN_STATES_DRIFT: Cell<u64> = Cell::new(0) => "join_attn_states_drift";
}
x4::hub! {
    /// ATTN: the count `states_loaded` (a status field; tests read it by name).
    pub static JOIN_ATTN_STATES_LOADED: Cell<u64> = Cell::new(0) => "join_attn_states_loaded";
}
x4::hub! {
    /// ATTN: the count `states_unsettled` (a status field; tests read it by name).
    pub static JOIN_ATTN_STATES_UNSETTLED: Cell<u64> = Cell::new(0) => "join_attn_states_unsettled";
}
x4::hub! {
    /// The ATTN switch (its Lua setter at arming).
    pub static JOIN_ATTN_LEAVE_ON: Cell<c_int> = Cell::new(0) => "join_attn_leave_on";
}
x4::hub! {
    /// ATTN: the count `leave_calls` (a status field; tests read it by name).
    pub static JOIN_ATTN_LEAVE_CALLS: Cell<u64> = Cell::new(0) => "join_attn_leave_calls";
}
x4::hub! {
    /// ATTN: the count `leave_drift` (a status field; tests read it by name).
    pub static JOIN_ATTN_LEAVE_DRIFT: Cell<u64> = Cell::new(0) => "join_attn_leave_drift";
}
x4::hub! {
    /// ATTN: the count `leave_loaded` (a status field; tests read it by name).
    pub static JOIN_ATTN_LEAVE_LOADED: Cell<u64> = Cell::new(0) => "join_attn_leave_loaded";
}
x4::hub! {
    /// The ATTN switch (its Lua setter at arming).
    pub static JOIN_ATTN_ARRIVE_ON: Cell<c_int> = Cell::new(0) => "join_attn_arrive_on";
}
x4::hub! {
    /// ATTN: the count `arrive_calls` (a status field; tests read it by name).
    pub static JOIN_ATTN_ARRIVE_CALLS: Cell<u64> = Cell::new(0) => "join_attn_arrive_calls";
}
x4::hub! {
    /// ATTN: the count `arrive_drift` (a status field; tests read it by name).
    pub static JOIN_ATTN_ARRIVE_DRIFT: Cell<u64> = Cell::new(0) => "join_attn_arrive_drift";
}
x4::hub! {
    /// ATTN: the count `arrive_loaded` (a status field; tests read it by name).
    pub static JOIN_ATTN_ARRIVE_LOADED: Cell<u64> = Cell::new(0) => "join_attn_arrive_loaded";
}

// ---- admit/grav.h ----

x4::hub! {
    /// The admission's scratch (main thread).
    pub static JOIN_GRAV_OUT: Cell<[u64; 65536]> = Cell::new([0; 65536]) => "join_grav_out";
}

// ---- admit/hwcf.h ----

x4::hub! {
    /// The switch: Lua setter at arming.
    pub static JOIN_HWCF_ON: Cell<c_int> = Cell::new(0) => "join_hwcf_on";
}
x4::hub! {
    /// HWCF: the count `built` (a status field; tests read it by name).
    pub static JOIN_HWCF_BUILT: Cell<u64> = Cell::new(0) => "join_hwcf_built";
}
x4::hub! {
    /// HWCF: the count `destroyed` (a status field; tests read it by name).
    pub static JOIN_HWCF_DESTROYED: Cell<u64> = Cell::new(0) => "join_hwcf_destroyed";
}
x4::hub! {
    /// HWCF: the count `equal` (a status field; tests read it by name).
    pub static JOIN_HWCF_EQUAL: Cell<u64> = Cell::new(0) => "join_hwcf_equal";
}
x4::hub! {
    /// HWCF: the count `highways` (a status field; tests read it by name).
    pub static JOIN_HWCF_HIGHWAYS: Cell<u64> = Cell::new(0) => "join_hwcf_highways";
}
x4::hub! {
    /// HWCF: the count `missing` (a status field; tests read it by name).
    pub static JOIN_HWCF_MISSING: Cell<u64> = Cell::new(0) => "join_hwcf_missing";
}
x4::hub! {
    /// HWCF: the count `rewritten` (a status field; tests read it by name).
    pub static JOIN_HWCF_REWRITTEN: Cell<u64> = Cell::new(0) => "join_hwcf_rewritten";
}
x4::hub! {
    /// The saver's capture: highways whose list is not carried.
    pub static JOIN_HWCF_UNREAD: Cell<u32> = Cell::new(0) => "join_hwcf_unread";
}

// ---- admit/path.h ----

x4::hub! {
    /// The PATH parked (status and tests read it by name).
    pub static JOIN_PATH_PARKED: Cell<[usize; 3]> = Cell::new([0; 3]) => "join_path_parked";
}

// ---- admit/steer.h ----

x4::hub! {
    /// The admission's scratch (main thread).
    pub static JOIN_SOLVER_BUFFER: Cell<[u8; 102240]> = Cell::new([0; 102240]) => "join_solver_buffer";
}

// ---- admit/views.h ----

x4::hub! {
    /// The VIEWF keep (status and tests read it by name).
    pub static JOIN_VIEWF_KEEP: Cell<*mut Address> = Cell::new(core::ptr::null_mut()) => "join_viewf_keep";
}
x4::hub! {
    /// The VIEWF capture's record count (its capacity for the admission).
    pub static JOIN_VIEWF_KEEP_CAP: Cell<u32> = Cell::new(0) => "join_viewf_keep_cap";
}
x4::hub! {
    /// VIEWF: the count `nkeep` (a status field; tests read it by name).
    pub static JOIN_VIEWF_NKEEP: Cell<u32> = Cell::new(0) => "join_viewf_nkeep";
}
x4::hub! {
    /// The VIEWF hist n (status and tests read it by name).
    pub static JOIN_VIEWF_HIST_N: Cell<c_uint> = Cell::new(0) => "join_viewf_hist_n";
}
x4::hub! {
    /// VIEWF: the count `hist_other` (a status field; tests read it by name).
    pub static JOIN_VIEWF_HIST_OTHER: Cell<u64> = Cell::new(0) => "join_viewf_hist_other";
}
x4::hub! {
    /// The admission's scratch (main thread).
    pub static JOIN_VIEWK_WANT: Cell<[usize; 65536]> = Cell::new([0; 65536]) => "join_viewk_want";
}
x4::hub! {
    /// The shooters written into a player's list (a status field; tests read it by name).
    pub static JOIN_NOTICED_WRITTEN: Cell<u64> = Cell::new(0) => "join_noticed_written";
}
x4::hub! {
    /// The shooters without a player or a shooter here (a status field; tests read it by name).
    pub static JOIN_NOTICED_MISSING: Cell<u64> = Cell::new(0) => "join_noticed_missing";
}
x4::hub! {
    /// The shooters without a key, on the saver (a status field; tests read it by name).
    pub static JOIN_NOTICED_UNKEYED: Cell<u64> = Cell::new(0) => "join_noticed_unkeyed";
}
x4::hub! {
    /// The call behind `join_noticed_add`: X4's own (join_noticed_add_native) unless a test installed another.
    pub static JOIN_NOTICED_ADD: Cell<Option<extern "C" fn(Address, u64, u64)>> =
        Cell::new(Some(c_api::c_functions::join_noticed_add_native)) => "join_noticed_add";
}
x4::hub! {
    /// GUN: the chosen targets written (a status field; tests read it by name).
    pub static JOIN_GUN_TARGET: Cell<u64> = Cell::new(0) => "join_gun_target";
}
x4::hub! {
    /// GUN: the chosen targets without a gun or a target here (a status field; tests read it by name).
    pub static JOIN_GUN_TARGET_MISSING: Cell<u64> = Cell::new(0) => "join_gun_target_missing";
}
x4::hub! {
    /// GUN: the aim points written (a status field; tests read it by name).
    pub static JOIN_GUN_AIM: Cell<u64> = Cell::new(0) => "join_gun_aim";
}
x4::hub! {
    /// GUN: the aim points without a gun here (a status field; tests read it by name).
    pub static JOIN_GUN_AIM_MISSING: Cell<u64> = Cell::new(0) => "join_gun_aim_missing";
}
x4::hub! {
    /// GUN: the chosen targets without a key, on the saver (a status field; tests read it by name).
    pub static JOIN_GUN_UNKEYED: Cell<u64> = Cell::new(0) => "join_gun_unkeyed";
}
x4::hub! {
    /// GUN: the guns whose barrels were written (a status field; tests read it by name).
    pub static JOIN_BARREL_WRITTEN: Cell<u64> = Cell::new(0) => "join_barrel_written";
}
x4::hub! {
    /// GUN: the barrels without a gun here (a status field; tests read it by name).
    pub static JOIN_BARREL_MISSING: Cell<u64> = Cell::new(0) => "join_barrel_missing";
}
x4::hub! {
    /// GUN: the guns with a barrel number that is none, on the saver (a status field; tests read it by name).
    pub static JOIN_BARREL_REFUSED: Cell<u64> = Cell::new(0) => "join_barrel_refused";
}
x4::hub! {
    /// BUL: the count `apart` (a status field; tests read it by name).
    pub static JOIN_BUL_APART: Cell<u64> = Cell::new(0) => "join_bul_apart";
}
x4::hub! {
    /// BUL: the count `clock` (a status field; tests read it by name).
    pub static JOIN_BUL_CLOCK: Cell<u64> = Cell::new(0) => "join_bul_clock";
}
x4::hub! {
    /// BUL: the count `clock_missing` (a status field; tests read it by name).
    pub static JOIN_BUL_CLOCK_MISSING: Cell<u64> = Cell::new(0) => "join_bul_clock_missing";
}
x4::hub! {
    /// BUL: the count `flight` (a status field; tests read it by name).
    pub static JOIN_BUL_FLIGHT: Cell<u64> = Cell::new(0) => "join_bul_flight";
}
x4::hub! {
    /// BUL: the count `flight_missing` (a status field; tests read it by name).
    pub static JOIN_BUL_FLIGHT_MISSING: Cell<u64> = Cell::new(0) => "join_bul_flight_missing";
}
x4::hub! {
    /// BUL: the count `extra` (a status field; tests read it by name).
    pub static JOIN_BUL_EXTRA: Cell<u64> = Cell::new(0) => "join_bul_extra";
}
x4::hub! {
    /// BUL: the count `missing` (a status field; tests read it by name).
    pub static JOIN_BUL_MISSING: Cell<u64> = Cell::new(0) => "join_bul_missing";
}
x4::hub! {
    /// BUL: the count `own` (a status field; tests read it by name).
    pub static JOIN_BUL_OWN: Cell<u64> = Cell::new(0) => "join_bul_own";
}
x4::hub! {
    /// BUL: the count `paired` (a status field; tests read it by name).
    pub static JOIN_BUL_PAIRED: Cell<u64> = Cell::new(0) => "join_bul_paired";
}
x4::hub! {
    /// BUL: the count `session` (a status field; tests read it by name).
    pub static JOIN_BUL_SESSION: Cell<u64> = Cell::new(0) => "join_bul_session";
}

// ---- agent.h ----

x4::hub! {
    /// AGTT: the count `equal` (a status field; tests read it by name).
    pub static JOIN_AGTT_EQUAL: Cell<u64> = Cell::new(0) => "join_agtt_equal";
}
x4::hub! {
    /// AGTT: the count `missing` (a status field; tests read it by name).
    pub static JOIN_AGTT_MISSING: Cell<u64> = Cell::new(0) => "join_agtt_missing";
}
x4::hub! {
    /// AGTT: the count `written` (a status field; tests read it by name).
    pub static JOIN_AGTT_WRITTEN: Cell<u64> = Cell::new(0) => "join_agtt_written";
}
x4::hub! {
    /// The AGTT capture's record count (its capacity for the admission).
    pub static JOIN_AGTT_CAPN: Cell<u32> = Cell::new(0) => "join_agtt_capn";
}
x4::hub! {
    /// AGCB: the count `equal` (a status field; tests read it by name).
    pub static JOIN_AGCB_EQUAL: Cell<u64> = Cell::new(0) => "join_agcb_equal";
}
x4::hub! {
    /// AGCB: the count `missing` (a status field; tests read it by name).
    pub static JOIN_AGCB_MISSING: Cell<u64> = Cell::new(0) => "join_agcb_missing";
}
x4::hub! {
    /// AGCB: the count `written` (a status field; tests read it by name).
    pub static JOIN_AGCB_WRITTEN: Cell<u64> = Cell::new(0) => "join_agcb_written";
}
x4::hub! {
    /// The AGCB capture's record count (its capacity for the admission).
    pub static JOIN_AGCB_CAPN: Cell<u32> = Cell::new(0) => "join_agcb_capn";
}
x4::hub! {
    /// The AGCB switch (its Lua setter at arming).
    pub static JOIN_AGCB_NAV_ON: Cell<c_int> = Cell::new(0) => "join_agcb_nav_on";
}
x4::hub! {
    /// AGCB's probe banks by role, native_gate_join_probe_roles bit 0 (its Lua setter at arming).
    pub static JOIN_PROBE_ROLES_ON: Cell<c_int> = Cell::new(0) => "join_probe_roles_on";
}
x4::hub! {
    /// The JOIN_AVDC_PROBE rows, native_gate_join_probe_roles bit 1 (its Lua setter at arming).
    pub static JOIN_PROBE_TRACE: Cell<c_int> = Cell::new(0) => "join_probe_trace";
}
x4::hub! {
    /// PBNK: the count `equal` (a status field; tests read it by name).
    pub static JOIN_PBNK_EQUAL: Cell<u64> = Cell::new(0) => "join_pbnk_equal";
}
x4::hub! {
    /// PBNK: the count `missing` (a status field; tests read it by name).
    pub static JOIN_PBNK_MISSING: Cell<u64> = Cell::new(0) => "join_pbnk_missing";
}
x4::hub! {
    /// PBNK: the count `unmapped` (a status field; tests read it by name).
    pub static JOIN_PBNK_UNMAPPED: Cell<u64> = Cell::new(0) => "join_pbnk_unmapped";
}
x4::hub! {
    /// PBNK: the count `written` (a status field; tests read it by name).
    pub static JOIN_PBNK_WRITTEN: Cell<u64> = Cell::new(0) => "join_pbnk_written";
}
x4::hub! {
    /// The PBNK capture's record count (its capacity for the admission).
    pub static JOIN_PBNK_CAPN: Cell<u32> = Cell::new(0) => "join_pbnk_capn";
}
x4::hub! {
    /// The PEND switch (its Lua setter at arming).
    pub static JOIN_PEND_ON: Cell<c_int> = Cell::new(0) => "join_pend_on";
}
x4::hub! {
    /// PEND: the count `equal` (a status field; tests read it by name).
    pub static JOIN_PEND_EQUAL: Cell<u64> = Cell::new(0) => "join_pend_equal";
}
x4::hub! {
    /// PEND: the count `missing` (a status field; tests read it by name).
    pub static JOIN_PEND_MISSING: Cell<u64> = Cell::new(0) => "join_pend_missing";
}
x4::hub! {
    /// PEND: the count `unposed` (a status field; tests read it by name).
    pub static JOIN_PEND_UNPOSED: Cell<u64> = Cell::new(0) => "join_pend_unposed";
}
x4::hub! {
    /// PEND: the count `written` (a status field; tests read it by name).
    pub static JOIN_PEND_WRITTEN: Cell<u64> = Cell::new(0) => "join_pend_written";
}
x4::hub! {
    /// The PEND capture's record count (its capacity for the admission).
    pub static JOIN_PEND_CAPN: Cell<u32> = Cell::new(0) => "join_pend_capn";
}
x4::hub! {
    /// The ARES switch (its Lua setter at arming).
    pub static JOIN_ARES_ON: Cell<c_int> = Cell::new(0) => "join_ares_on";
}
x4::hub! {
    /// ARES: the count `equal` (a status field; tests read it by name).
    pub static JOIN_ARES_EQUAL: Cell<u64> = Cell::new(0) => "join_ares_equal";
}
x4::hub! {
    /// ARES: the count `missing` (a status field; tests read it by name).
    pub static JOIN_ARES_MISSING: Cell<u64> = Cell::new(0) => "join_ares_missing";
}
x4::hub! {
    /// ARES: the count `unmapped` (a status field; tests read it by name).
    pub static JOIN_ARES_UNMAPPED: Cell<u64> = Cell::new(0) => "join_ares_unmapped";
}
x4::hub! {
    /// ARES: the count `written` (a status field; tests read it by name).
    pub static JOIN_ARES_WRITTEN: Cell<u64> = Cell::new(0) => "join_ares_written";
}
x4::hub! {
    /// The ARES capture's record count (its capacity for the admission).
    pub static JOIN_ARES_CAPN: Cell<u32> = Cell::new(0) => "join_ares_capn";
}

// ---- capture/animation.h ----

x4::hub! {
    /// IKV: the count `equal` (a status field; tests read it by name).
    pub static JOIN_IKV_EQUAL: Cell<u64> = Cell::new(0) => "join_ikv_equal";
}
x4::hub! {
    /// IKV: the count `missing` (a status field; tests read it by name).
    pub static JOIN_IKV_MISSING: Cell<u64> = Cell::new(0) => "join_ikv_missing";
}
x4::hub! {
    /// IKV: the count `shape` (a status field; tests read it by name).
    pub static JOIN_IKV_SHAPE: Cell<u64> = Cell::new(0) => "join_ikv_shape";
}
x4::hub! {
    /// IKV: the count `written` (a status field; tests read it by name).
    pub static JOIN_IKV_WRITTEN: Cell<u64> = Cell::new(0) => "join_ikv_written";
}
x4::hub! {
    /// IKV: the count `why` (a status field; tests read it by name).
    pub static JOIN_IKV_WHY: Cell<c_uint> = Cell::new(0) => "join_ikv_why";
}
x4::hub! {
    /// The IKV seen (status and tests read it by name).
    pub static JOIN_IKV_SEEN: Cell<usize> = Cell::new(0) => "join_ikv_seen";
}
x4::hub! {
    /// The IKV refused (status and tests read it by name).
    pub static JOIN_IKV_REFUSED: Cell<[c_char; 320]> = Cell::new(c_text(b"-")) => "join_ikv_refused";
}
x4::hub! {
    /// The ANIS switch (its Lua setter at arming).
    pub static JOIN_ANIS_ON: Cell<c_int> = Cell::new(0) => "join_anis_on";
}
x4::hub! {
    /// ANIS: the count `absent` (a status field; tests read it by name).
    pub static JOIN_ANIS_ABSENT: Cell<u64> = Cell::new(0) => "join_anis_absent";
}
x4::hub! {
    /// ANIS: the count `apart` (a status field; tests read it by name).
    pub static JOIN_ANIS_APART: Cell<u64> = Cell::new(0) => "join_anis_apart";
}
x4::hub! {
    /// ANIS: the count `equal` (a status field; tests read it by name).
    pub static JOIN_ANIS_EQUAL: Cell<u64> = Cell::new(0) => "join_anis_equal";
}
x4::hub! {
    /// The ANIS kind (status and tests read it by name).
    pub static JOIN_ANIS_KIND: Cell<[u64; 5]> = Cell::new([0; 5]) => "join_anis_kind";
}
x4::hub! {
    /// ANIS: the count `missing` (a status field; tests read it by name).
    pub static JOIN_ANIS_MISSING: Cell<u64> = Cell::new(0) => "join_anis_missing";
}
x4::hub! {
    /// ANIS: the count `shape` (a status field; tests read it by name).
    pub static JOIN_ANIS_SHAPE: Cell<u64> = Cell::new(0) => "join_anis_shape";
}
x4::hub! {
    /// ANIS: the count `written` (a status field; tests read it by name).
    pub static JOIN_ANIS_WRITTEN: Cell<u64> = Cell::new(0) => "join_anis_written";
}
x4::hub! {
    /// The ANIS refused (status and tests read it by name).
    pub static JOIN_ANIS_REFUSED: Cell<[c_char; 448]> = Cell::new(c_text(b"-")) => "join_anis_refused";
}
x4::hub! {
    /// The ANIS switch (its Lua setter at arming).
    pub static JOIN_ANIS_STATE_ON: Cell<c_int> = Cell::new(0) => "join_anis_state_on";
}
x4::hub! {
    /// ANIL: the count `conflict` (a status field; tests read it by name).
    pub static JOIN_ANIL_CONFLICT: Cell<u64> = Cell::new(0) => "join_anil_conflict";
}
x4::hub! {
    /// ANIL: the count `equal` (a status field; tests read it by name).
    pub static JOIN_ANIL_EQUAL: Cell<u64> = Cell::new(0) => "join_anil_equal";
}
x4::hub! {
    /// ANIL: the count `made` (a status field; tests read it by name).
    pub static JOIN_ANIL_MADE: Cell<u64> = Cell::new(0) => "join_anil_made";
}
x4::hub! {
    /// ANIL: the count `unknown` (a status field; tests read it by name).
    pub static JOIN_ANIL_UNKNOWN: Cell<u64> = Cell::new(0) => "join_anil_unknown";
}
x4::hub! {
    /// ANIS: the count `drift` (a status field; tests read it by name).
    pub static JOIN_ANIS_DRIFT: Cell<u64> = Cell::new(0) => "join_anis_drift";
}
x4::hub! {
    /// ANIS: the count `ids` (a status field; tests read it by name).
    pub static JOIN_ANIS_IDS: Cell<u64> = Cell::new(0) => "join_anis_ids";
}
x4::hub! {
    /// ANIS: the count `requeued` (a status field; tests read it by name).
    pub static JOIN_ANIS_REQUEUED: Cell<u64> = Cell::new(0) => "join_anis_requeued";
}
x4::hub! {
    /// ANIS: the count `restated` (a status field; tests read it by name).
    pub static JOIN_ANIS_RESTATED: Cell<u64> = Cell::new(0) => "join_anis_restated";
}
x4::hub! {
    /// ANIS: the count `unplaced` (a status field; tests read it by name).
    pub static JOIN_ANIS_UNPLACED: Cell<u64> = Cell::new(0) => "join_anis_unplaced";
}
x4::hub! {
    /// The ANIS why (status and tests read it by name).
    pub static JOIN_ANIS_WHY: Cell<[u64; 5]> = Cell::new([0; 5]) => "join_anis_why";
}

// ---- capture/bodies_agents.h ----

x4::hub! {
    /// BUPD: the count `equal` (a status field; tests read it by name).
    pub static JOIN_BUPD_EQUAL: Cell<u64> = Cell::new(0) => "join_bupd_equal";
}
x4::hub! {
    /// BUPD: the count `missing` (a status field; tests read it by name).
    pub static JOIN_BUPD_MISSING: Cell<u64> = Cell::new(0) => "join_bupd_missing";
}
x4::hub! {
    /// BUPD: the count `shape` (a status field; tests read it by name).
    pub static JOIN_BUPD_SHAPE: Cell<u64> = Cell::new(0) => "join_bupd_shape";
}
x4::hub! {
    /// BUPD: the count `written` (a status field; tests read it by name).
    pub static JOIN_BUPD_WRITTEN: Cell<u64> = Cell::new(0) => "join_bupd_written";
}
x4::hub! {
    /// LDC: the count `equal` (a status field; tests read it by name).
    pub static JOIN_LDC_EQUAL: Cell<u64> = Cell::new(0) => "join_ldc_equal";
}
x4::hub! {
    /// LDC: the count `missing` (a status field; tests read it by name).
    pub static JOIN_LDC_MISSING: Cell<u64> = Cell::new(0) => "join_ldc_missing";
}
x4::hub! {
    /// LDC: the count `shape` (a status field; tests read it by name).
    pub static JOIN_LDC_SHAPE: Cell<u64> = Cell::new(0) => "join_ldc_shape";
}
x4::hub! {
    /// LDC: the count `written` (a status field; tests read it by name).
    pub static JOIN_LDC_WRITTEN: Cell<u64> = Cell::new(0) => "join_ldc_written";
}

// ---- capture/containers_1.h ----

x4::hub! {
    /// The ACCT switch (its Lua setter at arming).
    pub static JOIN_ACCT_ON: Cell<c_int> = Cell::new(0) => "join_acct_on";
}
x4::hub! {
    /// ACCT: the count `equal` (a status field; tests read it by name).
    pub static JOIN_ACCT_EQUAL: Cell<u64> = Cell::new(0) => "join_acct_equal";
}
x4::hub! {
    /// ACCT: the count `missing` (a status field; tests read it by name).
    pub static JOIN_ACCT_MISSING: Cell<u64> = Cell::new(0) => "join_acct_missing";
}
x4::hub! {
    /// ACCT: the count `unknown` (a status field; tests read it by name).
    pub static JOIN_ACCT_UNKNOWN: Cell<u64> = Cell::new(0) => "join_acct_unknown";
}
x4::hub! {
    /// ACCT: the count `written` (a status field; tests read it by name).
    pub static JOIN_ACCT_WRITTEN: Cell<u64> = Cell::new(0) => "join_acct_written";
}
x4::hub! {
    /// The KIDS switch (its Lua setter at arming).
    pub static JOIN_KIDS_ON: Cell<c_int> = Cell::new(0) => "join_kids_on";
}
x4::hub! {
    /// KIDS: the count `apart` (a status field; tests read it by name).
    pub static JOIN_KIDS_APART: Cell<u64> = Cell::new(0) => "join_kids_apart";
}
x4::hub! {
    /// KIDS: the count `equal` (a status field; tests read it by name).
    pub static JOIN_KIDS_EQUAL: Cell<u64> = Cell::new(0) => "join_kids_equal";
}
x4::hub! {
    /// KIDS: the count `missing` (a status field; tests read it by name).
    pub static JOIN_KIDS_MISSING: Cell<u64> = Cell::new(0) => "join_kids_missing";
}
x4::hub! {
    /// KIDS: the count `written` (a status field; tests read it by name).
    pub static JOIN_KIDS_WRITTEN: Cell<u64> = Cell::new(0) => "join_kids_written";
}
x4::hub! {
    /// The DOOR switch (its Lua setter at arming).
    pub static JOIN_DOOR_ON: Cell<c_int> = Cell::new(0) => "join_door_on";
}
x4::hub! {
    /// DOOR: the count `equal` (a status field; tests read it by name).
    pub static JOIN_DOOR_EQUAL: Cell<u64> = Cell::new(0) => "join_door_equal";
}
x4::hub! {
    /// DOOR: the count `missing` (a status field; tests read it by name).
    pub static JOIN_DOOR_MISSING: Cell<u64> = Cell::new(0) => "join_door_missing";
}
x4::hub! {
    /// DOOR: the count `written` (a status field; tests read it by name).
    pub static JOIN_DOOR_WRITTEN: Cell<u64> = Cell::new(0) => "join_door_written";
}

// ---- capture/containers_2.h ----

x4::hub! {
    /// DKEY: the count `equal` (a status field; tests read it by name).
    pub static JOIN_DKEY_EQUAL: Cell<u64> = Cell::new(0) => "join_dkey_equal";
}
x4::hub! {
    /// DKEY: the count `lacking` (a status field; tests read it by name).
    pub static JOIN_DKEY_LACKING: Cell<u64> = Cell::new(0) => "join_dkey_lacking";
}
x4::hub! {
    /// DKEY: the count `missing` (a status field; tests read it by name).
    pub static JOIN_DKEY_MISSING: Cell<u64> = Cell::new(0) => "join_dkey_missing";
}
x4::hub! {
    /// DKEY: the count `removed` (a status field; tests read it by name).
    pub static JOIN_DKEY_REMOVED: Cell<u64> = Cell::new(0) => "join_dkey_removed";
}
x4::hub! {
    /// The DRON switch (its Lua setter at arming).
    pub static JOIN_DRON_ON: Cell<c_int> = Cell::new(0) => "join_dron_on";
}
x4::hub! {
    /// DRON: the count `equal` (a status field; tests read it by name).
    pub static JOIN_DRON_EQUAL: Cell<u64> = Cell::new(0) => "join_dron_equal";
}
x4::hub! {
    /// DRON: the count `missing` (a status field; tests read it by name).
    pub static JOIN_DRON_MISSING: Cell<u64> = Cell::new(0) => "join_dron_missing";
}
x4::hub! {
    /// DRON: the count `written` (a status field; tests read it by name).
    pub static JOIN_DRON_WRITTEN: Cell<u64> = Cell::new(0) => "join_dron_written";
}
x4::hub! {
    /// The REFP switch (its Lua setter at arming).
    pub static JOIN_REFP_ON: Cell<c_int> = Cell::new(0) => "join_refp_on";
}
x4::hub! {
    /// REFP: the count `apart` (a status field; tests read it by name).
    pub static JOIN_REFP_APART: Cell<u64> = Cell::new(0) => "join_refp_apart";
}
x4::hub! {
    /// REFP: the count `equal` (a status field; tests read it by name).
    pub static JOIN_REFP_EQUAL: Cell<u64> = Cell::new(0) => "join_refp_equal";
}
x4::hub! {
    /// REFP: the count `missing` (a status field; tests read it by name).
    pub static JOIN_REFP_MISSING: Cell<u64> = Cell::new(0) => "join_refp_missing";
}
x4::hub! {
    /// REFP: the count `written` (a status field; tests read it by name).
    pub static JOIN_REFP_WRITTEN: Cell<u64> = Cell::new(0) => "join_refp_written";
}
x4::hub! {
    /// The SPWN area vt (status and tests read it by name).
    pub static JOIN_SPWN_AREA_VT: Cell<usize> = Cell::new(0) => "join_spwn_area_vt";
}
x4::hub! {
    /// The SPWN vt (status and tests read it by name).
    pub static JOIN_SPWN_VT: Cell<usize> = Cell::new(0) => "join_spwn_vt";
}
x4::hub! {
    /// The SPWN switch (its Lua setter at arming).
    pub static JOIN_SPWN_ON: Cell<c_int> = Cell::new(0) => "join_spwn_on";
}
x4::hub! {
    /// SPWN: the count `apart` (a status field; tests read it by name).
    pub static JOIN_SPWN_APART: Cell<u64> = Cell::new(0) => "join_spwn_apart";
}
x4::hub! {
    /// SPWN: the count `equal` (a status field; tests read it by name).
    pub static JOIN_SPWN_EQUAL: Cell<u64> = Cell::new(0) => "join_spwn_equal";
}
x4::hub! {
    /// SPWN: the count `missing` (a status field; tests read it by name).
    pub static JOIN_SPWN_MISSING: Cell<u64> = Cell::new(0) => "join_spwn_missing";
}
x4::hub! {
    /// SPWN: the count `written` (a status field; tests read it by name).
    pub static JOIN_SPWN_WRITTEN: Cell<u64> = Cell::new(0) => "join_spwn_written";
}
x4::hub! {
    /// The BNDS switch (its Lua setter at arming).
    pub static JOIN_BNDS_ON: Cell<c_int> = Cell::new(0) => "join_bnds_on";
}
x4::hub! {
    /// BNDS: the count `equal` (a status field; tests read it by name).
    pub static JOIN_BNDS_EQUAL: Cell<u64> = Cell::new(0) => "join_bnds_equal";
}
x4::hub! {
    /// BNDS: the count `missing` (a status field; tests read it by name).
    pub static JOIN_BNDS_MISSING: Cell<u64> = Cell::new(0) => "join_bnds_missing";
}
x4::hub! {
    /// BNDS: the count `written` (a status field; tests read it by name).
    pub static JOIN_BNDS_WRITTEN: Cell<u64> = Cell::new(0) => "join_bnds_written";
}

// ---- capture/deferred_events.h ----

x4::hub! {
    /// The BCLK switch (its Lua setter at arming).
    pub static JOIN_BCLK_ON: Cell<c_int> = Cell::new(0) => "join_bclk_on";
}
x4::hub! {
    /// BCLK: the count `own` (a status field; tests read it by name).
    pub static JOIN_BCLK_OWN: Cell<u64> = Cell::new(0) => "join_bclk_own";
}
x4::hub! {
    /// BCLK: the count `written` (a status field; tests read it by name).
    pub static JOIN_BCLK_WRITTEN: Cell<u64> = Cell::new(0) => "join_bclk_written";
}
x4::hub! {
    /// The DEFR switch (its Lua setter at arming).
    pub static JOIN_DEFR_ON: Cell<c_int> = Cell::new(0) => "join_defr_on";
}
x4::hub! {
    /// DEFR: the count `alloc` (a status field; tests read it by name).
    pub static JOIN_DEFR_ALLOC: Cell<u64> = Cell::new(0) => "join_defr_alloc";
}
x4::hub! {
    /// DEFR: the count `missing` (a status field; tests read it by name).
    pub static JOIN_DEFR_MISSING: Cell<u64> = Cell::new(0) => "join_defr_missing";
}
x4::hub! {
    /// DEFR: the count `posted` (a status field; tests read it by name).
    pub static JOIN_DEFR_POSTED: Cell<u64> = Cell::new(0) => "join_defr_posted";
}
x4::hub! {
    /// DEFR: the count `unmatched` (a status field; tests read it by name).
    pub static JOIN_DEFR_UNMATCHED: Cell<u64> = Cell::new(0) => "join_defr_unmatched";
}
x4::hub! {
    /// DEFR: the count `cap_class` (a status field; tests read it by name).
    pub static JOIN_DEFR_CAP_CLASS: Cell<u32> = Cell::new(0) => "join_defr_cap_class";
}
x4::hub! {
    /// DEFR: the count `cap_other` (a status field; tests read it by name).
    pub static JOIN_DEFR_CAP_OTHER: Cell<u32> = Cell::new(0) => "join_defr_cap_other";
}
x4::hub! {
    /// DEFR: the count `cap_unkeyed` (a status field; tests read it by name).
    pub static JOIN_DEFR_CAP_UNKEYED: Cell<u32> = Cell::new(0) => "join_defr_cap_unkeyed";
}
x4::hub! {
    /// Tests: the DEFR list test stand-in (0 in the game).
    pub static JOIN_DEFR_LIST_TEST: Cell<Address> = Cell::new(Address::NULL) => "join_defr_list_test";
}
x4::hub! {
    /// Tests: the DEFR registry test stand-in (0 in the game).
    pub static JOIN_DEFR_REGISTRY_TEST: Cell<Address> = Cell::new(Address::NULL) => "join_defr_registry_test";
}
x4::hub! {
    /// Tests: synthetic arrival, return and trade vtables.
    pub static JOIN_DEFR_VT_TEST: Cell<[usize; 3]> = Cell::new([0; 3]) => "join_defr_vt_test";
}

// ---- capture/economy.h ----

x4::hub! {
    /// The FOBJ switch (its Lua setter at arming).
    pub static JOIN_FOBJ_ON: Cell<c_int> = Cell::new(0) => "join_fobj_on";
}
x4::hub! {
    /// FOBJ: the count `conflict` (a status field; tests read it by name).
    pub static JOIN_FOBJ_CONFLICT: Cell<u64> = Cell::new(0) => "join_fobj_conflict";
}
x4::hub! {
    /// FOBJ: the count `equal` (a status field; tests read it by name).
    pub static JOIN_FOBJ_EQUAL: Cell<u64> = Cell::new(0) => "join_fobj_equal";
}
x4::hub! {
    /// FOBJ: the count `groups` (a status field; tests read it by name).
    pub static JOIN_FOBJ_GROUPS: Cell<u64> = Cell::new(0) => "join_fobj_groups";
}
x4::hub! {
    /// FOBJ: the count `inserted` (a status field; tests read it by name).
    pub static JOIN_FOBJ_INSERTED: Cell<u64> = Cell::new(0) => "join_fobj_inserted";
}
x4::hub! {
    /// FOBJ: the count `missing` (a status field; tests read it by name).
    pub static JOIN_FOBJ_MISSING: Cell<u64> = Cell::new(0) => "join_fobj_missing";
}
x4::hub! {
    /// FOBJ: the count `written` (a status field; tests read it by name).
    pub static JOIN_FOBJ_WRITTEN: Cell<u64> = Cell::new(0) => "join_fobj_written";
}
x4::hub! {
    /// Tests: a synthetic region vtable (0: the image's U::Region).
    pub static JOIN_FOBJ_REGION_VT: Cell<usize> = Cell::new(0) => "join_fobj_region_vt";
}
x4::hub! {
    /// The FOBJ objs (status and tests read it by name).
    pub static JOIN_FOBJ_OBJS: Cell<[Address; 4096]> = Cell::new([Address::NULL; 4096]) => "join_fobj_objs";
}
x4::hub! {
    /// The FOBJ want (status and tests read it by name).
    pub static JOIN_FOBJ_WANT: Cell<[Address; 4096]> = Cell::new([Address::NULL; 4096]) => "join_fobj_want";
}
x4::hub! {
    /// The PMOD switch (its Lua setter at arming).
    pub static JOIN_PMOD_ON: Cell<c_int> = Cell::new(0) => "join_pmod_on";
}
x4::hub! {
    /// PMOD: the count `equal` (a status field; tests read it by name).
    pub static JOIN_PMOD_EQUAL: Cell<u64> = Cell::new(0) => "join_pmod_equal";
}
x4::hub! {
    /// PMOD: the count `missing` (a status field; tests read it by name).
    pub static JOIN_PMOD_MISSING: Cell<u64> = Cell::new(0) => "join_pmod_missing";
}
x4::hub! {
    /// PMOD: the count `written` (a status field; tests read it by name).
    pub static JOIN_PMOD_WRITTEN: Cell<u64> = Cell::new(0) => "join_pmod_written";
}
x4::hub! {
    /// Tests: a synthetic vtable (0: the image's U::ProcessingModule).
    pub static JOIN_PMOD_VT: Cell<usize> = Cell::new(0) => "join_pmod_vt";
}
x4::hub! {
    /// The NEED switch (its Lua setter at arming).
    pub static JOIN_NEED_ON: Cell<c_int> = Cell::new(0) => "join_need_on";
}
x4::hub! {
    /// NEED: the count `apart` (a status field; tests read it by name).
    pub static JOIN_NEED_APART: Cell<u64> = Cell::new(0) => "join_need_apart";
}
x4::hub! {
    /// NEED: the count `equal` (a status field; tests read it by name).
    pub static JOIN_NEED_EQUAL: Cell<u64> = Cell::new(0) => "join_need_equal";
}
x4::hub! {
    /// NEED: the count `filled` (a status field; tests read it by name).
    pub static JOIN_NEED_FILLED: Cell<u64> = Cell::new(0) => "join_need_filled";
}
x4::hub! {
    /// NEED: the count `missing` (a status field; tests read it by name).
    pub static JOIN_NEED_MISSING: Cell<u64> = Cell::new(0) => "join_need_missing";
}
x4::hub! {
    /// NEED: the count `patched` (a status field; tests read it by name).
    pub static JOIN_NEED_PATCHED: Cell<u64> = Cell::new(0) => "join_need_patched";
}
x4::hub! {
    /// NEED: the count `seen` (a status field; tests read it by name).
    pub static JOIN_NEED_SEEN: Cell<u64> = Cell::new(0) => "join_need_seen";
}
x4::hub! {
    /// Tests: a synthetic vtable (0: the image's container classes).
    pub static JOIN_NEED_VT: Cell<usize> = Cell::new(0) => "join_need_vt";
}

// ---- capture/flight_models.h ----

x4::hub! {
    /// The SPLM segs (status and tests read it by name).
    pub static JOIN_SPLM_SEGS: Cell<[u8; 10240]> = Cell::new([0; 10240]) => "join_splm_segs";
}
x4::hub! {
    /// The SPLM pairs (status and tests read it by name).
    pub static JOIN_SPLM_PAIRS: Cell<[u64; 128]> = Cell::new([0; 128]) => "join_splm_pairs";
}
x4::hub! {
    /// SPLM: the count `ecap` (a status field; tests read it by name).
    pub static JOIN_SPLM_ECAP: Cell<u32> = Cell::new(0) => "join_splm_ecap";
}
x4::hub! {
    /// SPLM: the count `mcap` (a status field; tests read it by name).
    pub static JOIN_SPLM_MCAP: Cell<u32> = Cell::new(0) => "join_splm_mcap";
}
x4::hub! {
    /// SPLM: the count `scap` (a status field; tests read it by name).
    pub static JOIN_SPLM_SCAP: Cell<u32> = Cell::new(0) => "join_splm_scap";
}

// ---- capture/listeners_1.h ----

x4::hub! {
    /// The CONN switch (its Lua setter at arming).
    pub static JOIN_CONN_ON: Cell<c_int> = Cell::new(0) => "join_conn_on";
}
x4::hub! {
    /// CONN: the count `conflict` (a status field; tests read it by name).
    pub static JOIN_CONN_CONFLICT: Cell<u64> = Cell::new(0) => "join_conn_conflict";
}
x4::hub! {
    /// CONN: the count `equal` (a status field; tests read it by name).
    pub static JOIN_CONN_EQUAL: Cell<u64> = Cell::new(0) => "join_conn_equal";
}
x4::hub! {
    /// CONN: the count `left` (a status field; tests read it by name).
    pub static JOIN_CONN_LEFT: Cell<u64> = Cell::new(0) => "join_conn_left";
}
x4::hub! {
    /// CONN: the count `missing` (a status field; tests read it by name).
    pub static JOIN_CONN_MISSING: Cell<u64> = Cell::new(0) => "join_conn_missing";
}
x4::hub! {
    /// CONN: the count `written` (a status field; tests read it by name).
    pub static JOIN_CONN_WRITTEN: Cell<u64> = Cell::new(0) => "join_conn_written";
}
x4::hub! {
    /// The WARP switch (its Lua setter at arming).
    pub static JOIN_WARP_ON: Cell<c_int> = Cell::new(0) => "join_warp_on";
}
x4::hub! {
    /// WARP: the count `equal` (a status field; tests read it by name).
    pub static JOIN_WARP_EQUAL: Cell<u64> = Cell::new(0) => "join_warp_equal";
}
x4::hub! {
    /// WARP: the count `extra` (a status field; tests read it by name).
    pub static JOIN_WARP_EXTRA: Cell<u64> = Cell::new(0) => "join_warp_extra";
}
x4::hub! {
    /// WARP: the count `missing` (a status field; tests read it by name).
    pub static JOIN_WARP_MISSING: Cell<u64> = Cell::new(0) => "join_warp_missing";
}
x4::hub! {
    /// WARP: the count `written` (a status field; tests read it by name).
    pub static JOIN_WARP_WRITTEN: Cell<u64> = Cell::new(0) => "join_warp_written";
}
x4::hub! {
    /// The LSTN switch (its Lua setter at arming).
    pub static JOIN_LSTN_ON: Cell<c_int> = Cell::new(0) => "join_lstn_on";
}
x4::hub! {
    /// LSTN: the count `dup` (a status field; tests read it by name).
    pub static JOIN_LSTN_DUP: Cell<u64> = Cell::new(0) => "join_lstn_dup";
}
x4::hub! {
    /// LSTN: the count `equal` (a status field; tests read it by name).
    pub static JOIN_LSTN_EQUAL: Cell<u64> = Cell::new(0) => "join_lstn_equal";
}
x4::hub! {
    /// LSTN: the count `groups` (a status field; tests read it by name).
    pub static JOIN_LSTN_GROUPS: Cell<u64> = Cell::new(0) => "join_lstn_groups";
}
x4::hub! {
    /// LSTN: the count `missing` (a status field; tests read it by name).
    pub static JOIN_LSTN_MISSING: Cell<u64> = Cell::new(0) => "join_lstn_missing";
}
x4::hub! {
    /// LSTN: the count `partial` (a status field; tests read it by name).
    pub static JOIN_LSTN_PARTIAL: Cell<u64> = Cell::new(0) => "join_lstn_partial";
}
x4::hub! {
    /// LSTN: the count `written` (a status field; tests read it by name).
    pub static JOIN_LSTN_WRITTEN: Cell<u64> = Cell::new(0) => "join_lstn_written";
}
x4::hub! {
    /// LSTN: the count `cues`, the cue lists written (a status field; tests read it by name).
    pub static JOIN_LSTN_CUES: Cell<u64> = Cell::new(0) => "join_lstn_cues";
}
x4::hub! {
    /// LSTN: the count `over`, the vectors too long to read (a status field; tests read it by name).
    pub static JOIN_LSTN_OVER: Cell<u64> = Cell::new(0) => "join_lstn_over";
}

// ---- capture/listeners_2.h ----

x4::hub! {
    /// The SRCS switch (its Lua setter at arming).
    pub static JOIN_SRCS_ON: Cell<c_int> = Cell::new(0) => "join_srcs_on";
}
x4::hub! {
    /// SRCS: the count `added` (a status field; tests read it by name).
    pub static JOIN_SRCS_ADDED: Cell<u64> = Cell::new(0) => "join_srcs_added";
}
x4::hub! {
    /// SRCS: the count `contexts` (a status field; tests read it by name).
    pub static JOIN_SRCS_CONTEXTS: Cell<u64> = Cell::new(0) => "join_srcs_contexts";
}
x4::hub! {
    /// SRCS: the count `dup` (a status field; tests read it by name).
    pub static JOIN_SRCS_DUP: Cell<u64> = Cell::new(0) => "join_srcs_dup";
}
x4::hub! {
    /// SRCS: the count `equal` (a status field; tests read it by name).
    pub static JOIN_SRCS_EQUAL: Cell<u64> = Cell::new(0) => "join_srcs_equal";
}
x4::hub! {
    /// SRCS: the count `missing` (a status field; tests read it by name).
    pub static JOIN_SRCS_MISSING: Cell<u64> = Cell::new(0) => "join_srcs_missing";
}
x4::hub! {
    /// SRCS: the count `removed` (a status field; tests read it by name).
    pub static JOIN_SRCS_REMOVED: Cell<u64> = Cell::new(0) => "join_srcs_removed";
}
x4::hub! {
    /// SRCS: the count `unmapped` (a status field; tests read it by name).
    pub static JOIN_SRCS_UNMAPPED: Cell<u64> = Cell::new(0) => "join_srcs_unmapped";
}
x4::hub! {
    /// SRCS: the stored sources that a move changed too (a status field; tests read it by name).
    pub static JOIN_SRCS_VALUES: Cell<u64> = Cell::new(0) => "join_srcs_values";
}
x4::hub! {
    /// SRCS: the moved contexts without such a value (a status field; tests read it by name).
    pub static JOIN_SRCS_VALUELESS: Cell<u64> = Cell::new(0) => "join_srcs_valueless";
}
x4::hub! {
    /// The SRCS capture's record count (its capacity for the admission).
    pub static JOIN_SRCS_CAPN: Cell<u32> = Cell::new(0) => "join_srcs_capn";
}

// ---- capture/objects_1.h ----

x4::hub! {
    /// The RCNT switch (its Lua setter at arming).
    pub static JOIN_RCNT_ON: Cell<c_int> = Cell::new(0) => "join_rcnt_on";
}
x4::hub! {
    /// RCNT: the count `equal` (a status field; tests read it by name).
    pub static JOIN_RCNT_EQUAL: Cell<u64> = Cell::new(0) => "join_rcnt_equal";
}
x4::hub! {
    /// RCNT: the count `kept` (a status field; tests read it by name).
    pub static JOIN_RCNT_KEPT: Cell<u64> = Cell::new(0) => "join_rcnt_kept";
}
x4::hub! {
    /// RCNT: the count `higher` (a status field; tests read it by name).
    pub static JOIN_RCNT_HIGHER: Cell<u64> = Cell::new(0) => "join_rcnt_higher";
}
x4::hub! {
    /// RCNT: the count `missing` (a status field; tests read it by name).
    pub static JOIN_RCNT_MISSING: Cell<u64> = Cell::new(0) => "join_rcnt_missing";
}
x4::hub! {
    /// The ECOS switch (its Lua setter at arming).
    pub static JOIN_ECOS_ON: Cell<c_int> = Cell::new(0) => "join_ecos_on";
}
x4::hub! {
    /// ECOS: the count `equal` (a status field; tests read it by name).
    pub static JOIN_ECOS_EQUAL: Cell<u64> = Cell::new(0) => "join_ecos_equal";
}
x4::hub! {
    /// ECOS: the count `missing` (a status field; tests read it by name).
    pub static JOIN_ECOS_MISSING: Cell<u64> = Cell::new(0) => "join_ecos_missing";
}
x4::hub! {
    /// ECOS: the count `written` (a status field; tests read it by name).
    pub static JOIN_ECOS_WRITTEN: Cell<u64> = Cell::new(0) => "join_ecos_written";
}
x4::hub! {
    /// The TRDN switch (its Lua setter at arming).
    pub static JOIN_TRDN_ON: Cell<c_int> = Cell::new(0) => "join_trdn_on";
}
x4::hub! {
    /// TRDN: the count `equal` (a status field; tests read it by name).
    pub static JOIN_TRDN_EQUAL: Cell<u64> = Cell::new(0) => "join_trdn_equal";
}
x4::hub! {
    /// TRDN: the count `missing` (a status field; tests read it by name).
    pub static JOIN_TRDN_MISSING: Cell<u64> = Cell::new(0) => "join_trdn_missing";
}
x4::hub! {
    /// TRDN: the count `written` (a status field; tests read it by name).
    pub static JOIN_TRDN_WRITTEN: Cell<u64> = Cell::new(0) => "join_trdn_written";
}
x4::hub! {
    /// The NPCA switch (its Lua setter at arming).
    pub static JOIN_NPCA_ON: Cell<c_int> = Cell::new(0) => "join_npca_on";
}
x4::hub! {
    /// NPCA: the count `equal` (a status field; tests read it by name).
    pub static JOIN_NPCA_EQUAL: Cell<u64> = Cell::new(0) => "join_npca_equal";
}
x4::hub! {
    /// NPCA: the count `failed` (a status field; tests read it by name).
    pub static JOIN_NPCA_FAILED: Cell<u64> = Cell::new(0) => "join_npca_failed";
}
x4::hub! {
    /// NPCA: the count `index_differs` (a status field; tests read it by name).
    pub static JOIN_NPCA_INDEX_DIFFERS: Cell<u64> = Cell::new(0) => "join_npca_index_differs";
}
x4::hub! {
    /// NPCA: the count `missing` (a status field; tests read it by name).
    pub static JOIN_NPCA_MISSING: Cell<u64> = Cell::new(0) => "join_npca_missing";
}
x4::hub! {
    /// NPCA: the count `started` (a status field; tests read it by name).
    pub static JOIN_NPCA_STARTED: Cell<u64> = Cell::new(0) => "join_npca_started";
}
x4::hub! {
    /// NPCA: the count `written` (a status field; tests read it by name).
    pub static JOIN_NPCA_WRITTEN: Cell<u64> = Cell::new(0) => "join_npca_written";
}
x4::hub! {
    /// The CODE switch (its Lua setter at arming).
    pub static JOIN_CODE_ON: Cell<c_int> = Cell::new(0) => "join_code_on";
}
x4::hub! {
    /// CODE: the count `own_counter` (a status field; tests read it by name).
    pub static JOIN_CODE_OWN_COUNTER: Cell<u32> = Cell::new(0) => "join_code_own_counter";
}
x4::hub! {
    /// CODE: the count `own_seed` (a status field; tests read it by name).
    pub static JOIN_CODE_OWN_SEED: Cell<u32> = Cell::new(0) => "join_code_own_seed";
}
x4::hub! {
    /// CODE: the count `session_counter` (a status field; tests read it by name).
    pub static JOIN_CODE_SESSION_COUNTER: Cell<u32> = Cell::new(0) => "join_code_session_counter";
}
x4::hub! {
    /// CODE: the count `session_seed` (a status field; tests read it by name).
    pub static JOIN_CODE_SESSION_SEED: Cell<u32> = Cell::new(0) => "join_code_session_seed";
}
x4::hub! {
    /// CODE: the count `written` (a status field; tests read it by name).
    pub static JOIN_CODE_WRITTEN: Cell<u32> = Cell::new(0) => "join_code_written";
}
x4::hub! {
    /// CODE: the count `resume_draws` (a status field; tests read it by name).
    pub static JOIN_CODE_RESUME_DRAWS: Cell<u32> = Cell::new(0) => "join_code_resume_draws";
}
x4::hub! {
    /// CODE: the count `resume_held` (a status field; tests read it by name).
    pub static JOIN_CODE_RESUME_HELD: Cell<u32> = Cell::new(0) => "join_code_resume_held";
}
x4::hub! {
    /// The CODE resume open (status and tests read it by name).
    pub static JOIN_CODE_RESUME_OPEN: Cell<c_int> = Cell::new(0) => "join_code_resume_open";
}
x4::hub! {
    /// The ENGR switch (its Lua setter at arming).
    pub static JOIN_ENGR_ON: Cell<c_int> = Cell::new(0) => "join_engr_on";
}
x4::hub! {
    /// ENGR: the count `equal` (a status field; tests read it by name).
    pub static JOIN_ENGR_EQUAL: Cell<u64> = Cell::new(0) => "join_engr_equal";
}
x4::hub! {
    /// ENGR: the count `missing` (a status field; tests read it by name).
    pub static JOIN_ENGR_MISSING: Cell<u64> = Cell::new(0) => "join_engr_missing";
}
x4::hub! {
    /// ENGR: the count `written` (a status field; tests read it by name).
    pub static JOIN_ENGR_WRITTEN: Cell<u64> = Cell::new(0) => "join_engr_written";
}
x4::hub! {
    /// TURT: the count `equal` (a status field; tests read it by name).
    pub static JOIN_TURT_EQUAL: Cell<u64> = Cell::new(0) => "join_turt_equal";
}
x4::hub! {
    /// TURT: the count `missing` (a status field; tests read it by name).
    pub static JOIN_TURT_MISSING: Cell<u64> = Cell::new(0) => "join_turt_missing";
}
x4::hub! {
    /// TURT: the count `written` (a status field; tests read it by name).
    pub static JOIN_TURT_WRITTEN: Cell<u64> = Cell::new(0) => "join_turt_written";
}
x4::hub! {
    /// BAYF: the count `equal` (a status field; tests read it by name).
    pub static JOIN_BAYF_EQUAL: Cell<u64> = Cell::new(0) => "join_bayf_equal";
}
x4::hub! {
    /// BAYF: the count `missing` (a status field; tests read it by name).
    pub static JOIN_BAYF_MISSING: Cell<u64> = Cell::new(0) => "join_bayf_missing";
}
x4::hub! {
    /// BAYF: the count `written` (a status field; tests read it by name).
    pub static JOIN_BAYF_WRITTEN: Cell<u64> = Cell::new(0) => "join_bayf_written";
}

// ---- capture/objects_2.h ----

x4::hub! {
    /// SMOV: the count `created` (a status field; tests read it by name).
    pub static JOIN_SMOV_CREATED: Cell<u64> = Cell::new(0) => "join_smov_created";
}
x4::hub! {
    /// SMOV: the count `equal` (a status field; tests read it by name).
    pub static JOIN_SMOV_EQUAL: Cell<u64> = Cell::new(0) => "join_smov_equal";
}
x4::hub! {
    /// SMOV: the count `missing` (a status field; tests read it by name).
    pub static JOIN_SMOV_MISSING: Cell<u64> = Cell::new(0) => "join_smov_missing";
}
x4::hub! {
    /// SMOV: the count `other` (a status field; tests read it by name).
    pub static JOIN_SMOV_OTHER: Cell<u64> = Cell::new(0) => "join_smov_other";
}
x4::hub! {
    /// SMOV: the count `written` (a status field; tests read it by name).
    pub static JOIN_SMOV_WRITTEN: Cell<u64> = Cell::new(0) => "join_smov_written";
}
x4::hub! {
    /// The SMOV why text (status and tests read it by name).
    pub static JOIN_SMOV_WHY_TEXT: Cell<[c_char; 48]> = Cell::new([0; 48]) => "join_smov_why_text";
}
x4::hub! {
    /// OMGS: the count `nmask` (a status field; tests read it by name).
    pub static JOIN_OMGS_NMASK: Cell<c_uint> = Cell::new(0) => "join_omgs_nmask";
}
x4::hub! {
    /// Object offsets of the vectors' begin.
    pub static JOIN_OMGS_VEC: Cell<[u16; 6]> = Cell::new([0; 6]) => "join_omgs_vec";
}
x4::hub! {
    /// OMGS: the count `vec_cleared` (a status field; tests read it by name).
    pub static JOIN_OMGS_VEC_CLEARED: Cell<u64> = Cell::new(0) => "join_omgs_vec_cleared";
}
x4::hub! {
    /// OMGS: the count `vec_differs` (a status field; tests read it by name).
    pub static JOIN_OMGS_VEC_DIFFERS: Cell<u64> = Cell::new(0) => "join_omgs_vec_differs";
}
x4::hub! {
    /// OMGS: the count `vec_equal` (a status field; tests read it by name).
    pub static JOIN_OMGS_VEC_EQUAL: Cell<u64> = Cell::new(0) => "join_omgs_vec_equal";
}
x4::hub! {
    /// OMGS: the count `vec_kept` (a status field; tests read it by name).
    pub static JOIN_OMGS_VEC_KEPT: Cell<u64> = Cell::new(0) => "join_omgs_vec_kept";
}
x4::hub! {
    /// The OMGS switch (its Lua setter at arming).
    pub static JOIN_OMGS_ON: Cell<c_int> = Cell::new(0) => "join_omgs_on";
}
x4::hub! {
    /// OMGS: the count `equal` (a status field; tests read it by name).
    pub static JOIN_OMGS_EQUAL: Cell<u64> = Cell::new(0) => "join_omgs_equal";
}
x4::hub! {
    /// OMGS: the count `missing` (a status field; tests read it by name).
    pub static JOIN_OMGS_MISSING: Cell<u64> = Cell::new(0) => "join_omgs_missing";
}
x4::hub! {
    /// OMGS: the count `written` (a status field; tests read it by name).
    pub static JOIN_OMGS_WRITTEN: Cell<u64> = Cell::new(0) => "join_omgs_written";
}
x4::hub! {
    /// The FLIGHT walk's OMGS capacity (reset with each new table).
    pub static JOIN_OMGS_CAP: Cell<u32> = Cell::new(0) => "join_omgs_cap";
}

// ---- capture/pool.h ----

x4::hub! {
    /// The JCW jcw_now (status and tests read it by name).
    pub static JCW_NOW: Cell<f64> = Cell::new(0.0) => "jcw_now";
}
x4::hub! {
    /// The BULLET capture's record count (its capacity for the admission).
    pub static JCW_BULLET_CAP: Cell<u32> = Cell::new(0) => "jcw_bullet_cap";
}
x4::hub! {
    /// The POOL n (status and tests read it by name).
    pub static JCW_POOL_N: Cell<c_uint> = Cell::new(0) => "jcw_pool_n";
}
x4::hub! {
    /// JCW: the count `jcw_next` (a status field; tests read it by name).
    pub static JCW_NEXT: Cell<c_long> = Cell::new(0) => "jcw_next";
}
x4::hub! {
    /// JCW: the count `jcw_out` (a status field; tests read it by name).
    pub static JCW_OUT: Cell<c_long> = Cell::new(0) => "jcw_out";
}

// ---- capture/ship_state.h ----

x4::hub! {
    /// The SHGR switch (its Lua setter at arming).
    pub static JOIN_SHGR_ON: Cell<c_int> = Cell::new(0) => "join_shgr_on";
}
x4::hub! {
    /// SHGR: the count `equal` (a status field; tests read it by name).
    pub static JOIN_SHGR_EQUAL: Cell<u64> = Cell::new(0) => "join_shgr_equal";
}
x4::hub! {
    /// SHGR: the count `expired` (a status field; tests read it by name).
    pub static JOIN_SHGR_EXPIRED: Cell<u64> = Cell::new(0) => "join_shgr_expired";
}
x4::hub! {
    /// SHGR: the count `late_left` (a status field; tests read it by name).
    pub static JOIN_SHGR_LATE_LEFT: Cell<u64> = Cell::new(0) => "join_shgr_late_left";
}
x4::hub! {
    /// SHGR: the count `late_written` (a status field; tests read it by name).
    pub static JOIN_SHGR_LATE_WRITTEN: Cell<u64> = Cell::new(0) => "join_shgr_late_written";
}
x4::hub! {
    /// SHGR: the count `missing` (a status field; tests read it by name).
    pub static JOIN_SHGR_MISSING: Cell<u64> = Cell::new(0) => "join_shgr_missing";
}
x4::hub! {
    /// SHGR: the count `written` (a status field; tests read it by name).
    pub static JOIN_SHGR_WRITTEN: Cell<u64> = Cell::new(0) => "join_shgr_written";
}
x4::hub! {
    /// SHGR: the count `nwait` (a status field; tests read it by name).
    pub static JOIN_SHGR_NWAIT: Cell<u32> = Cell::new(0) => "join_shgr_nwait";
}
x4::hub! {
    /// SHGR: the count `wait_until` (a status field; tests read it by name).
    pub static JOIN_SHGR_WAIT_UNTIL: Cell<u64> = Cell::new(0) => "join_shgr_wait_until";
}
x4::hub! {
    /// The SHPW switch (its Lua setter at arming).
    pub static JOIN_SHPW_ON: Cell<c_int> = Cell::new(0) => "join_shpw_on";
}
x4::hub! {
    /// SHPW: the count `equal` (a status field; tests read it by name).
    pub static JOIN_SHPW_EQUAL: Cell<u64> = Cell::new(0) => "join_shpw_equal";
}
x4::hub! {
    /// SHPW: the count `missing` (a status field; tests read it by name).
    pub static JOIN_SHPW_MISSING: Cell<u64> = Cell::new(0) => "join_shpw_missing";
}
x4::hub! {
    /// SHPW: the count `written` (a status field; tests read it by name).
    pub static JOIN_SHPW_WRITTEN: Cell<u64> = Cell::new(0) => "join_shpw_written";
}
x4::hub! {
    /// STNW: the count `written` (a status field; tests read it by name).
    pub static JOIN_STNW_WRITTEN: Cell<u64> = Cell::new(0) => "join_stnw_written";
}
x4::hub! {
    /// STNW: the count `equal` (a status field; tests read it by name).
    pub static JOIN_STNW_EQUAL: Cell<u64> = Cell::new(0) => "join_stnw_equal";
}
x4::hub! {
    /// STNW: the count `missing` (a status field; tests read it by name).
    pub static JOIN_STNW_MISSING: Cell<u64> = Cell::new(0) => "join_stnw_missing";
}
x4::hub! {
    /// RCNT: the count `held_objects` (a status field; tests read it by name).
    pub static JOIN_RCNT_HELD_OBJECTS: Cell<u64> = Cell::new(0) => "join_rcnt_held_objects";
}
x4::hub! {
    /// RCNT: the count `held_refs` (a status field; tests read it by name).
    pub static JOIN_RCNT_HELD_REFS: Cell<u64> = Cell::new(0) => "join_rcnt_held_refs";
}
x4::hub! {
    /// RCNT: the count `event_objects` (a status field; tests read it by name).
    pub static JOIN_RCNT_EVENT_OBJECTS: Cell<u64> = Cell::new(0) => "join_rcnt_event_objects";
}
x4::hub! {
    /// RCNT: the count `event_refs` (a status field; tests read it by name).
    pub static JOIN_RCNT_EVENT_REFS: Cell<u64> = Cell::new(0) => "join_rcnt_event_refs";
}
x4::hub! {
    /// RCNT: the count `event_alone` (a status field; tests read it by name).
    pub static JOIN_RCNT_EVENT_ALONE: Cell<u64> = Cell::new(0) => "join_rcnt_event_alone";
}

// ---- capture/views_grav.h ----

x4::hub! {
    /// VIEWM: the count `written` (its JOIN_VIEWM row; tests read it by name).
    pub static JOIN_VIEWM_WRITTEN: Cell<u64> = Cell::new(0) => "join_viewm_written";
}
x4::hub! {
    /// VIEWM: the count `equal` (its JOIN_VIEWM row; tests read it by name).
    pub static JOIN_VIEWM_EQUAL: Cell<u64> = Cell::new(0) => "join_viewm_equal";
}
x4::hub! {
    /// VIEWM: the count `zeroed` (its JOIN_VIEWM row; tests read it by name).
    pub static JOIN_VIEWM_ZEROED: Cell<u64> = Cell::new(0) => "join_viewm_zeroed";
}
x4::hub! {
    /// VIEWM: the count `missing` (its JOIN_VIEWM row; tests read it by name).
    pub static JOIN_VIEWM_MISSING: Cell<u64> = Cell::new(0) => "join_viewm_missing";
}

// ---- capture/views_weapons.h ----

x4::hub! {
    /// The SHOOT switch (its Lua setter at arming).
    pub static JOIN_SHOOT_FAR_ON: Cell<c_int> = Cell::new(0) => "join_shoot_far_on";
}
x4::hub! {
    /// SHOOT: the count `far_written` (a status field; tests read it by name).
    pub static JOIN_SHOOT_FAR_WRITTEN: Cell<u64> = Cell::new(0) => "join_shoot_far_written";
}
x4::hub! {
    /// SHOOT: the count `latecap` (a status field; tests read it by name).
    pub static JOIN_SHOOT_LATECAP: Cell<u32> = Cell::new(0) => "join_shoot_latecap";
}
x4::hub! {
    /// SHOOT: the count `nlate` (a status field; tests read it by name).
    pub static JOIN_SHOOT_NLATE: Cell<u32> = Cell::new(0) => "join_shoot_nlate";
}

// ---- capture/walk.h ----

x4::hub! {
    /// The JCW jcw_us (status and tests read it by name).
    pub static JCW_US: Cell<[u64; 96]> = Cell::new([0; 96]) => "jcw_us";
}
x4::hub! {
    /// The JCW jcw_n (status and tests read it by name).
    pub static JCW_N: Cell<c_uint> = Cell::new(0) => "jcw_n";
}
x4::hub! {
    /// The BUPD seen n (status and tests read it by name).
    pub static JOIN_BUPD_SEEN_N: Cell<c_uint> = Cell::new(0) => "join_bupd_seen_n";
}

// ---- capture/zone_tables.h ----

x4::hub! {
    /// The RESV switch (its Lua setter at arming).
    pub static JOIN_RESV_ON: Cell<c_int> = Cell::new(0) => "join_resv_on";
}
x4::hub! {
    /// RESV: the count `equal` (a status field; tests read it by name).
    pub static JOIN_RESV_EQUAL: Cell<u64> = Cell::new(0) => "join_resv_equal";
}
x4::hub! {
    /// RESV: the count `extra` (a status field; tests read it by name).
    pub static JOIN_RESV_EXTRA: Cell<u64> = Cell::new(0) => "join_resv_extra";
}
x4::hub! {
    /// RESV: the count `missing` (a status field; tests read it by name).
    pub static JOIN_RESV_MISSING: Cell<u64> = Cell::new(0) => "join_resv_missing";
}
x4::hub! {
    /// RESV: the count `written` (a status field; tests read it by name).
    pub static JOIN_RESV_WRITTEN: Cell<u64> = Cell::new(0) => "join_resv_written";
}
x4::hub! {
    /// The ZREF switch (its Lua setter at arming).
    pub static JOIN_ZREF_ON: Cell<c_int> = Cell::new(0) => "join_zref_on";
}
x4::hub! {
    /// ZREF: the count `equal` (a status field; tests read it by name).
    pub static JOIN_ZREF_EQUAL: Cell<u64> = Cell::new(0) => "join_zref_equal";
}
x4::hub! {
    /// ZREF: the count `extra` (a status field; tests read it by name).
    pub static JOIN_ZREF_EXTRA: Cell<u64> = Cell::new(0) => "join_zref_extra";
}
x4::hub! {
    /// ZREF: the count `higher` (a status field; tests read it by name).
    pub static JOIN_ZREF_HIGHER: Cell<u64> = Cell::new(0) => "join_zref_higher";
}
x4::hub! {
    /// ZREF: the count `made` (a status field; tests read it by name).
    pub static JOIN_ZREF_MADE: Cell<u64> = Cell::new(0) => "join_zref_made";
}
x4::hub! {
    /// ZREF: the count `missing` (a status field; tests read it by name).
    pub static JOIN_ZREF_MISSING: Cell<u64> = Cell::new(0) => "join_zref_missing";
}
x4::hub! {
    /// ZREF: the count `written` (a status field; tests read it by name).
    pub static JOIN_ZREF_WRITTEN: Cell<u64> = Cell::new(0) => "join_zref_written";
}
x4::hub! {
    /// Tests: the table's header.
    pub static JOIN_ZREF_HEAD_TEST: Cell<Address> = Cell::new(Address::NULL) => "join_zref_head_test";
}

// ---- events.h ----

x4::hub! {
    /// The fence tick switch, native_gate_join_fence_ticks (its Lua setter at arming).
    pub static JOIN_FENCE_TICKS_ON: Cell<c_int> = Cell::new(0) => "join_fence_ticks_on";
}

x4::hub! {
    /// The storage tick switch, native_gate_join_storage_ticks (its Lua setter at arming).
    pub static JOIN_STORAGE_TICKS_ON: Cell<c_int> = Cell::new(0) => "join_storage_ticks_on";
}

// ---- capture/pool.h, admit/world.h: own snap's scoped capture and narrow admission ----

x4::hub! {
    /// 1 around one capture by own snap: the object walk, its sorts and PATH only (a join's saver never sees it set).
    pub static JOIN_WORLD_WALK_ONLY: Cell<c_int> = Cell::new(0) => "join_world_walk_only";
}

x4::hub! {
    /// 1 around one capture by own snap: no PATH either (its index hashes the per-object sections only).
    pub static JOIN_WORLD_SKIP_PATH: Cell<c_int> = Cell::new(0) => "join_world_skip_path";
}

x4::hub! {
    /// 1 around own snap's admission: the per-object sections only. Every other step stays off, because its section
    /// is empty in such a package and a step such as EVQT reads an empty section as the session's word.
    pub static JOIN_WORLD_NARROW: Cell<c_int> = Cell::new(0) => "join_world_narrow";
}

x4::hub! {
    /// Tests: a synthetic switch.
    pub static JOIN_JOBE_SWITCH_TEST: Cell<Address> = Cell::new(Address::NULL) => "join_jobe_switch_test";
}
x4::hub! {
    /// Tests: a synthetic engine.
    pub static JOIN_JOBE_ENGINE_TEST: Cell<Address> = Cell::new(Address::NULL) => "join_jobe_engine_test";
}
x4::hub! {
    /// Tests: a synthetic header (root +0, leftmost +0x18, count +0x20).
    pub static JOIN_EVQ_HEAD_TEST: Cell<Address> = Cell::new(Address::NULL) => "join_evq_head_test";
}
x4::hub! {
    /// The PORD saver (status and tests read it by name).
    pub static JOIN_PORD_SAVER: Cell<i64> = Cell::new(0) => "join_pord_saver";
}
x4::hub! {
    /// The PORD svt (status and tests read it by name).
    pub static JOIN_PORD_SVT: Cell<[u32; 4]> = Cell::new([0; 4]) => "join_pord_svt";
}
x4::hub! {
    /// The PORD svtn (status and tests read it by name).
    pub static JOIN_PORD_SVTN: Cell<[u32; 4]> = Cell::new([0; 4]) => "join_pord_svtn";
}

// ---- flight_2.h ----

x4::hub! {
    /// The forced reference switch, native_gate_join_forced_ref (its Lua setter at arming).
    pub static JOIN_FORCED_REF_ON: Cell<c_int> = Cell::new(0) => "join_forced_ref_on";
}

// ---- health.h ----

x4::hub! {
    /// Native_gate_join_attn_states (ATTN set).
    pub static JOIN_ATTN_STATES_ON: Cell<c_int> = Cell::new(0) => "join_attn_states_on";
}

// ---- keep_stamps_hook.h ----

x4::hub! {
    /// The KS switch (its Lua setter at arming).
    pub static JOIN_KS_ON: Cell<c_int> = Cell::new(0) => "join_ks_on";
}
x4::hub! {
    /// The KS controller (status and tests read it by name).
    pub static JOIN_KS_CONTROLLER: Cell<[Address; 1024]> =
        Cell::new([Address::NULL; 1024]) => "join_ks_controller";
}
x4::hub! {
    /// The KS n (status and tests read it by name).
    pub static JOIN_KS_N: Cell<u32> = Cell::new(0) => "join_ks_n";
}
x4::hub! {
    /// KS: the count `kept` (a status field; tests read it by name).
    pub static JOIN_KS_KEPT: Cell<i64> = Cell::new(0) => "join_ks_kept";
}
x4::hub! {
    /// KS: the count `seen` (a status field; tests read it by name).
    pub static JOIN_KS_SEEN: Cell<i64> = Cell::new(0) => "join_ks_seen";
}
x4::hub! {
    /// KS: the count `tick` (a status field; tests read it by name).
    pub static JOIN_KS_TICK: Cell<i64> = Cell::new(0) => "join_ks_tick";
}
x4::hub! {
    /// KS: the count `listed` (a status field; tests read it by name).
    pub static JOIN_KS_LISTED: Cell<u64> = Cell::new(0) => "join_ks_listed";
}
x4::hub! {
    /// KS: the count `missing` (a status field; tests read it by name).
    pub static JOIN_KS_MISSING: Cell<u64> = Cell::new(0) => "join_ks_missing";
}
x4::hub! {
    /// KS: the count `over` (a status field; tests read it by name).
    pub static JOIN_KS_OVER: Cell<u64> = Cell::new(0) => "join_ks_over";
}
x4::hub! {
    /// KS: the count `pending` (a status field; tests read it by name).
    pub static JOIN_KS_PENDING: Cell<u64> = Cell::new(0) => "join_ks_pending";
}
x4::hub! {
    /// KS: the count `spec` (a status field; tests read it by name).
    pub static JOIN_KS_SPEC: Cell<u64> = Cell::new(0) => "join_ks_spec";
}
x4::hub! {
    /// PCF: the count `calls` (a status field; tests read it by name).
    pub static JOIN_PCF_CALLS: Cell<i64> = Cell::new(0) => "join_pcf_calls";
}
x4::hub! {
    /// PCF: the count `dropped` (a status field; tests read it by name).
    pub static JOIN_PCF_DROPPED: Cell<i64> = Cell::new(0) => "join_pcf_dropped";
}

// ---- navigation.h ----

x4::hub! {
    /// NAVT: the count `equal` (a status field; tests read it by name).
    pub static JOIN_NAVT_EQUAL: Cell<u64> = Cell::new(0) => "join_navt_equal";
}
x4::hub! {
    /// NAVT: the count `missing` (a status field; tests read it by name).
    pub static JOIN_NAVT_MISSING: Cell<u64> = Cell::new(0) => "join_navt_missing";
}
x4::hub! {
    /// NAVT: the count `written` (a status field; tests read it by name).
    pub static JOIN_NAVT_WRITTEN: Cell<u64> = Cell::new(0) => "join_navt_written";
}

// ---- pathing.h ----

x4::hub! {
    /// The FLIGHT segments (status and tests read it by name).
    pub static JOIN_FLIGHT_SEGMENTS: Cell<[u8; 10240]> = Cell::new([0; 10240]) => "join_flight_segments";
}
x4::hub! {
    /// The FLIGHT pairs (status and tests read it by name).
    pub static JOIN_FLIGHT_PAIRS: Cell<[u8; 1024]> = Cell::new([0; 1024]) => "join_flight_pairs";
}

// ---- poses.h ----

x4::hub! {
    /// GRAVP: the count `nset` (a status field; tests read it by name).
    pub static JOIN_GRAVP_NSET: Cell<u32> = Cell::new(0) => "join_gravp_nset";
}
x4::hub! {
    /// GRAVP: the count `setcap` (a status field; tests read it by name).
    pub static JOIN_GRAVP_SETCAP: Cell<u32> = Cell::new(0) => "join_gravp_setcap";
}
x4::hub! {
    /// GRAVP: the count `checked` (a status field; tests read it by name).
    pub static JOIN_GRAVP_CHECKED: Cell<u64> = Cell::new(0) => "join_gravp_checked";
}
x4::hub! {
    /// GRAVP: the count `gone` (a status field; tests read it by name).
    pub static JOIN_GRAVP_GONE: Cell<u64> = Cell::new(0) => "join_gravp_gone";
}
x4::hub! {
    /// GRAVP: the count `moved` (a status field; tests read it by name).
    pub static JOIN_GRAVP_MOVED: Cell<u64> = Cell::new(0) => "join_gravp_moved";
}
x4::hub! {
    /// GRAVP: the count `moved_pose` (a status field; tests read it by name).
    pub static JOIN_GRAVP_MOVED_POSE: Cell<u64> = Cell::new(0) => "join_gravp_moved_pose";
}
x4::hub! {
    /// GRAVP: the count `restored` (a status field; tests read it by name).
    pub static JOIN_GRAVP_RESTORED: Cell<u64> = Cell::new(0) => "join_gravp_restored";
}
x4::hub! {
    /// The GRAVP first (status and tests read it by name).
    pub static JOIN_GRAVP_FIRST: Cell<[u64; 5]> = Cell::new([0; 5]) => "join_gravp_first";
}
x4::hub! {
    /// The restore's boundary: steps after T (0: tests, every entry).
    pub static JOIN_GRAVP_STEP: Cell<u32> = Cell::new(0) => "join_gravp_step";
}
x4::hub! {
    /// Status gravp_late=: views published anew at T+3 .. T+10, left.
    pub static JOIN_GRAVP_LATE: Cell<u64> = Cell::new(0) => "join_gravp_late";
}
x4::hub! {
    /// The GRAVP switch (its Lua setter at arming).
    pub static JOIN_GRAVP_SETTLED_ON: Cell<c_int> = Cell::new(0) => "join_gravp_settled_on";
}
x4::hub! {
    /// GRAVP: the count `settled_extra` (a status field; tests read it by name).
    pub static JOIN_GRAVP_SETTLED_EXTRA: Cell<u64> = Cell::new(0) => "join_gravp_settled_extra";
}
x4::hub! {
    /// GRAVP: the count `stale` (a status field; tests read it by name).
    pub static JOIN_GRAVP_STALE: Cell<u64> = Cell::new(0) => "join_gravp_stale";
}
x4::hub! {
    /// GRAVP: the count `progress` (a status field; tests read it by name).
    pub static JOIN_GRAVP_PROGRESS: Cell<u64> = Cell::new(0) => "join_gravp_progress";
}
x4::hub! {
    /// VIEW: the count `skip` (a status field; tests read it by name).
    pub static JOIN_VIEW_SKIP: Cell<c_uint> = Cell::new(0) => "join_view_skip";
}
x4::hub! {
    /// The VIEWF write (status and tests read it by name).
    pub static JOIN_VIEWF_WRITE: Cell<c_int> = Cell::new(0) => "join_viewf_write";
}
x4::hub! {
    /// VIEWF: the count `bits` (a status field; tests read it by name).
    pub static JOIN_VIEWF_BITS: Cell<u32> = Cell::new(0) => "join_viewf_bits";
}
x4::hub! {
    /// PARENT: the count `last` (a status field; tests read it by name).
    pub static JOIN_PARENT_LAST: Cell<u64> = Cell::new(0) => "join_parent_last";
}
x4::hub! {
    /// VIEWK: references given back for children cut out of a view (a status field; tests read it by name).
    pub static JOIN_VIEWK_GIVEN: Cell<u64> = Cell::new(0) => "join_viewk_given";
}
x4::hub! {
    /// VIEWK: the ones left, a child's last reference or one that does not read.
    pub static JOIN_VIEWK_LAST: Cell<u64> = Cell::new(0) => "join_viewk_last";
}
x4::hub! {
    /// GRAVD: the count `keepcap` (a status field; tests read it by name).
    pub static JOIN_GRAVD_KEEPCAP: Cell<u32> = Cell::new(0) => "join_gravd_keepcap";
}
x4::hub! {
    /// GRAVD: the count `nkeep` (a status field; tests read it by name).
    pub static JOIN_GRAVD_NKEEP: Cell<u32> = Cell::new(0) => "join_gravd_nkeep";
}
x4::hub! {
    /// GRAVD: the count `keep_dropped` (a status field; tests read it by name).
    pub static JOIN_GRAVD_KEEP_DROPPED: Cell<u64> = Cell::new(0) => "join_gravd_keep_dropped";
}
x4::hub! {
    /// GRAVD: the count `kept` (a status field; tests read it by name).
    pub static JOIN_GRAVD_KEPT: Cell<u64> = Cell::new(0) => "join_gravd_kept";
}

// ---- radar.h ----

x4::hub! {
    /// Tests: a synthetic worker.
    pub static JOIN_GRAV_WORKER_TEST: Cell<Address> = Cell::new(Address::NULL) => "join_grav_worker_test";
}
x4::hub! {
    /// The GRAV switch (its Lua setter at arming).
    pub static JOIN_GRAV_DEAD_ON: Cell<c_int> = Cell::new(0) => "join_grav_dead_on";
}
x4::hub! {
    /// The GRAV ids (status and tests read it by name).
    pub static JOIN_GRAV_IDS: Cell<[u64; 65536]> = Cell::new([0; 65536]) => "join_grav_ids";
}
x4::hub! {
    /// GRAV: the count `ccap` (a status field; tests read it by name).
    pub static JOIN_GRAV_CCAP: Cell<u32> = Cell::new(0) => "join_grav_ccap";
}
x4::hub! {
    /// GRAV: the count `cap_units` (a status field; tests read it by name).
    pub static JOIN_GRAV_CAP_UNITS: Cell<u32> = Cell::new(0) => "join_grav_cap_units";
}
x4::hub! {
    /// The GRAVP objects (status and tests read it by name).
    pub static JOIN_GRAVP_OBJECTS: Cell<*mut Address> =
        Cell::new(core::ptr::null_mut()) => "join_gravp_objects";
}
x4::hub! {
    /// The GRAVP capture's record count (its capacity for the admission).
    pub static JOIN_GRAVP_CAP: Cell<u32> = Cell::new(0) => "join_gravp_cap";
}
x4::hub! {
    /// GRAVP: the count `nobjects` (a status field; tests read it by name).
    pub static JOIN_GRAVP_NOBJECTS: Cell<u32> = Cell::new(0) => "join_gravp_nobjects";
}
x4::hub! {
    /// GRAVP: the count `ocap` (a status field; tests read it by name).
    pub static JOIN_GRAVP_OCAP: Cell<u32> = Cell::new(0) => "join_gravp_ocap";
}

// ---- radar_units.h ----

x4::hub! {
    /// The GRAVN capture's record count (its capacity for the admission).
    pub static JOIN_GRAVN_CAP: Cell<u32> = Cell::new(0) => "join_gravn_cap";
}
x4::hub! {
    /// The GRAVN switch (its Lua setter at arming).
    pub static JOIN_GRAVN_EXTRA_ON: Cell<c_int> = Cell::new(0) => "join_gravn_extra_on";
}
x4::hub! {
    /// GRAVN: the count `kept` (a status field; tests read it by name).
    pub static JOIN_GRAVN_KEPT: Cell<u64> = Cell::new(0) => "join_gravn_kept";
}
x4::hub! {
    /// The GRAVQ capture's record count (its capacity for the admission).
    pub static JOIN_GRAVQ_CAP: Cell<u32> = Cell::new(0) => "join_gravq_cap";
}

// ---- radar_views.h ----

x4::hub! {
    /// GRAVB: the count `equal` (a status field; tests read it by name).
    pub static JOIN_GRAVB_EQUAL: Cell<u64> = Cell::new(0) => "join_gravb_equal";
}
x4::hub! {
    /// GRAVB: the count `missing` (a status field; tests read it by name).
    pub static JOIN_GRAVB_MISSING: Cell<u64> = Cell::new(0) => "join_gravb_missing";
}
x4::hub! {
    /// GRAVB: the count `unmapped` (a status field; tests read it by name).
    pub static JOIN_GRAVB_UNMAPPED: Cell<u64> = Cell::new(0) => "join_gravb_unmapped";
}
x4::hub! {
    /// GRAVB: the count `written` (a status field; tests read it by name).
    pub static JOIN_GRAVB_WRITTEN: Cell<u64> = Cell::new(0) => "join_gravb_written";
}
x4::hub! {
    /// The VIEWL switch (its Lua setter at arming).
    pub static JOIN_VIEWL_ON: Cell<c_int> = Cell::new(0) => "join_viewl_on";
}
x4::hub! {
    /// VIEWL: the count `entered` (a status field; tests read it by name).
    pub static JOIN_VIEWL_ENTERED: Cell<u64> = Cell::new(0) => "join_viewl_entered";
}
x4::hub! {
    /// VIEWL: the count `equal` (a status field; tests read it by name).
    pub static JOIN_VIEWL_EQUAL: Cell<u64> = Cell::new(0) => "join_viewl_equal";
}
x4::hub! {
    /// VIEWL: the count `left` (a status field; tests read it by name).
    pub static JOIN_VIEWL_LEFT: Cell<u64> = Cell::new(0) => "join_viewl_left";
}
x4::hub! {
    /// VIEWL: the count `missing` (a status field; tests read it by name).
    pub static JOIN_VIEWL_MISSING: Cell<u64> = Cell::new(0) => "join_viewl_missing";
}
x4::hub! {
    /// VIEWL: the count `other` (a status field; tests read it by name).
    pub static JOIN_VIEWL_OTHER: Cell<u64> = Cell::new(0) => "join_viewl_other";
}

// ---- solver.h ----

x4::hub! {
    /// SOLVER: the count `dormant` (a status field; tests read it by name).
    pub static JOIN_SOLVER_DORMANT: Cell<u32> = Cell::new(0) => "join_solver_dormant";
}
x4::hub! {
    /// MAPPED: the count `hi` (a status field; tests read it by name).
    pub static JOIN_MAPPED_HI: Cell<u64> = Cell::new(0) => "join_mapped_hi";
}
x4::hub! {
    /// MAPPED: the count `lo` (a status field; tests read it by name).
    pub static JOIN_MAPPED_LO: Cell<u64> = Cell::new(0) => "join_mapped_lo";
}
x4::hub! {
    /// The LOW heap (status and tests read it by name).
    pub static JOIN_LOW_HEAP: Cell<c_int> = Cell::new(-1) => "join_low_heap";
}
x4::hub! {
    /// PRIVATE: the count `hi` (a status field; tests read it by name).
    pub static JOIN_PRIVATE_HI: Cell<u64> = Cell::new(0) => "join_private_hi";
}
x4::hub! {
    /// PRIVATE: the count `lo` (a status field; tests read it by name).
    pub static JOIN_PRIVATE_LO: Cell<u64> = Cell::new(0) => "join_private_lo";
}
x4::hub! {
    /// The PCSV switch (its Lua setter at arming).
    pub static JOIN_PCSV_ON: Cell<c_int> = Cell::new(0) => "join_pcsv_on";
}
x4::hub! {
    /// The PCSV capture's record count (its capacity for the admission).
    pub static JOIN_PCSV_CAPN: Cell<u32> = Cell::new(0) => "join_pcsv_capn";
}
x4::hub! {
    /// PCSV: the count `equal` (a status field; tests read it by name).
    pub static JOIN_PCSV_EQUAL: Cell<u64> = Cell::new(0) => "join_pcsv_equal";
}
x4::hub! {
    /// PCSV: the count `missing` (a status field; tests read it by name).
    pub static JOIN_PCSV_MISSING: Cell<u64> = Cell::new(0) => "join_pcsv_missing";
}
x4::hub! {
    /// PCSV: the count `shape` (a status field; tests read it by name).
    pub static JOIN_PCSV_SHAPE: Cell<u64> = Cell::new(0) => "join_pcsv_shape";
}
x4::hub! {
    /// PCSV: the count `written` (a status field; tests read it by name).
    pub static JOIN_PCSV_WRITTEN: Cell<u64> = Cell::new(0) => "join_pcsv_written";
}
x4::hub! {
    /// Tests: a synthetic registry; NULL: the engine's.
    pub static JOIN_BULLET_REGISTRY: Cell<Address> = Cell::new(Address::NULL) => "join_bullet_registry";
}
x4::hub! {
    /// Tests shrink it.
    pub static JOIN_BULLET_BLOCK_SLOTS: Cell<u32> = Cell::new(0x100000) => "join_bullet_block_slots";
}

// ---- steering.h ----

x4::hub! {
    /// The UNDK switch (its Lua setter at arming).
    pub static JOIN_UNDK_ON: Cell<c_int> = Cell::new(0) => "join_undk_on";
}
x4::hub! {
    /// UNDK: the count `equal` (a status field; tests read it by name).
    pub static JOIN_UNDK_EQUAL: Cell<u64> = Cell::new(0) => "join_undk_equal";
}
x4::hub! {
    /// UNDK: the count `missing` (a status field; tests read it by name).
    pub static JOIN_UNDK_MISSING: Cell<u64> = Cell::new(0) => "join_undk_missing";
}
x4::hub! {
    /// UNDK: the count `unmapped` (a status field; tests read it by name).
    pub static JOIN_UNDK_UNMAPPED: Cell<u64> = Cell::new(0) => "join_undk_unmapped";
}
x4::hub! {
    /// UNDK: the count `written` (a status field; tests read it by name).
    pub static JOIN_UNDK_WRITTEN: Cell<u64> = Cell::new(0) => "join_undk_written";
}
x4::hub! {
    /// The UNDK capture's record count (its capacity for the admission).
    pub static JOIN_UNDK_CAPN: Cell<u32> = Cell::new(0) => "join_undk_capn";
}

// ---- the calls tests replace (X4's own by default) ----

x4::hub! {
    /// The call behind `join_anit_make`: X4's own (join_anit_make_native) unless a test installed another.
    pub static JOIN_ANIT_MAKE: Cell<Option<extern "C" fn(u32, Address, c_uint) -> Address>> =
        Cell::new(Some(c_api::c_functions::join_anit_make_native)) => "join_anit_make";
}
x4::hub! {
    /// The call behind `join_anit_delete`: X4's own (join_anit_delete_native) unless a test installed
    /// another.
    pub static JOIN_ANIT_DELETE: Cell<Option<extern "C" fn(Address)>> =
        Cell::new(Some(c_api::c_functions::join_anit_delete_native)) => "join_anit_delete";
}
x4::hub! {
    /// The call behind `join_anit_key`: X4's own (join_anit_key_native) unless a test installed another.
    pub static JOIN_ANIT_KEY: Cell<Option<extern "C" fn(Address) -> u64>> =
        Cell::new(Some(c_api::c_functions::join_anit_key_native)) => "join_anit_key";
}
x4::hub! {
    /// The call behind `join_anit_name`: X4's own (join_anit_name_native) unless a test installed another.
    pub static JOIN_ANIT_NAME: Cell<Option<extern "C" fn(Address, Address)>> =
        Cell::new(Some(c_api::c_functions::join_anit_name_native)) => "join_anit_name";
}
x4::hub! {
    /// The call behind `join_event_destroy`: X4's own (join_event_destroy_native) unless a test installed
    /// another.
    pub static JOIN_EVENT_DESTROY: Cell<Option<extern "C" fn(Address)>> =
        Cell::new(Some(c_api::c_functions::join_event_destroy_native)) => "join_event_destroy";
}
x4::hub! {
    /// The call behind `join_attn_flag`: X4's own (join_attn_flag_native) unless a test installed another.
    pub static JOIN_ATTN_FLAG: Cell<Option<extern "C" fn(Address, u32, c_int) -> u8>> =
        Cell::new(Some(c_api::c_functions::join_attn_flag_native)) => "join_attn_flag";
}
x4::hub! {
    /// The call behind `join_set_attention`: X4's own (join_set_attention_native) unless a test installed
    /// another.
    pub static JOIN_SET_ATTENTION: Cell<Option<extern "C" fn(Address, u32)>> =
        Cell::new(Some(c_api::c_functions::join_set_attention_native)) => "join_set_attention";
}
x4::hub! {
    /// The call behind `join_attn_compute`: X4's own (join_attn_compute_native) unless a test installed
    /// another.
    pub static JOIN_ATTN_COMPUTE: Cell<Option<extern "C" fn(Address) -> u32>> =
        Cell::new(Some(c_api::c_functions::join_attn_compute_native)) => "join_attn_compute";
}
x4::hub! {
    /// The call behind `join_flight_alloc`: X4's own (join_flight_alloc_native) unless a test installed
    /// another.
    pub static JOIN_FLIGHT_ALLOC: Cell<Option<extern "C" fn(usize) -> *mut void>> =
        Cell::new(Some(c_api::c_functions::join_flight_alloc_native)) => "join_flight_alloc";
}
x4::hub! {
    /// The call behind `join_grav_passive_new`: X4's own (join_grav_passive_native) unless a test installed
    /// another.
    pub static JOIN_GRAV_PASSIVE_NEW: Cell<Option<extern "C" fn(*mut void, *mut void) -> *mut void>> =
        Cell::new(Some(c_api::c_functions::join_grav_passive_native)) => "join_grav_passive_new";
}
x4::hub! {
    /// The call behind `join_path_prime`: X4's own (join_path_prime_native) unless a test installed another.
    pub static JOIN_PATH_PRIME: Cell<Option<extern "C" fn(Address, *mut c_char, usize) -> c_int>> =
        Cell::new(Some(c_api::c_functions::join_path_prime_native)) => "join_path_prime";
}
x4::hub! {
    /// The call behind `join_route_clear`: X4's own (join_route_clear_native) unless a test installed
    /// another.
    pub static JOIN_ROUTE_CLEAR: Cell<Option<extern "C" fn(*mut void)>> =
        Cell::new(Some(c_api::c_functions::join_route_clear_native)) => "join_route_clear";
}
x4::hub! {
    /// The call behind `join_route_push`: X4's own (join_route_push_native) unless a test installed another.
    pub static JOIN_ROUTE_PUSH: Cell<Option<extern "C" fn(*mut void, *const void)>> =
        Cell::new(Some(c_api::c_functions::join_route_push_native)) => "join_route_push";
}
x4::hub! {
    /// The call behind `join_solver_prepare`: X4's own (join_solver_prepare_native) unless a test installed
    /// another.
    pub static JOIN_SOLVER_PREPARE: Cell<Option<extern "C" fn(*mut void) -> *mut void>> =
        Cell::new(Some(c_api::c_functions::join_solver_prepare_native)) => "join_solver_prepare";
}
x4::hub! {
    /// The call behind `join_ks_isa`: X4's own (join_ks_isa_native) unless a test installed another.
    pub static JOIN_KS_ISA: Cell<Option<extern "C" fn(Address, u32) -> c_int>> =
        Cell::new(Some(c_api::c_functions::join_ks_isa_native)) => "join_ks_isa";
}
x4::hub! {
    /// The call behind `join_read_selector`: X4's own (join_read_selector_native) unless a test installed
    /// another.
    pub static JOIN_READ_SELECTOR: Cell<Option<extern "C" fn() -> u32>> =
        Cell::new(Some(c_api::c_functions::join_read_selector_native)) => "join_read_selector";
}
x4::hub! {
    /// The call behind `join_anis_set`: X4's own (join_anis_set_native) unless a test installed another.
    pub static JOIN_ANIS_SET: Cell<Option<extern "C" fn(Address, Address, Address)>> =
        Cell::new(Some(c_api::c_functions::join_anis_set_native)) => "join_anis_set";
}
x4::hub! {
    /// The call behind `join_anis_push`: X4's own (join_anis_push_native) unless a test installed another.
    pub static JOIN_ANIS_PUSH: Cell<Option<extern "C" fn(Address, usize)>> =
        Cell::new(Some(c_api::c_functions::join_anis_push_native)) => "join_anis_push";
}
x4::hub! {
    /// The call behind `join_anil_make`: X4's own (join_anil_make_native) unless a test installed another.
    pub static JOIN_ANIL_MAKE: Cell<Option<extern "C" fn(Address, u32, Address, c_uint) -> c_int>> =
        Cell::new(Some(c_api::c_functions::join_anil_make_native)) => "join_anil_make";
}
x4::hub! {
    /// The call behind `join_acct_known`: X4's own (join_acct_known_native) unless a test installed another.
    pub static JOIN_ACCT_KNOWN: Cell<Option<extern "C" fn(u64) -> c_int>> =
        Cell::new(Some(c_api::c_functions::join_acct_known_native)) => "join_acct_known";
}
x4::hub! {
    /// The call behind `join_door_free`: X4's own (join_door_free_native) unless a test installed another.
    pub static JOIN_DOOR_FREE: Cell<Option<extern "C" fn(*mut void, usize)>> =
        Cell::new(Some(c_api::c_functions::join_door_free_native)) => "join_door_free";
}
x4::hub! {
    /// The call behind `join_dkey_remove`: X4's own (join_dkey_remove_native) unless a test installed
    /// another.
    pub static JOIN_DKEY_REMOVE: Cell<Option<extern "C" fn(*mut u8, u64)>> =
        Cell::new(Some(c_api::c_functions::join_dkey_remove_native)) => "join_dkey_remove";
}
x4::hub! {
    /// The call behind `join_defr_post`: X4's own (join_defr_post_native) unless a test installed another.
    pub static JOIN_DEFR_POST: Cell<Option<extern "C" fn(*mut void, *mut void, f64)>> =
        Cell::new(Some(c_api::c_functions::join_defr_post_native)) => "join_defr_post";
}
x4::hub! {
    /// The call behind `join_fobj_alloc`: X4's own (join_fobj_alloc_native) unless a test installed another.
    pub static JOIN_FOBJ_ALLOC: Cell<Option<extern "C" fn(usize) -> *mut void>> =
        Cell::new(Some(c_api::c_functions::join_fobj_alloc_native)) => "join_fobj_alloc";
}
x4::hub! {
    /// The call behind `join_need_fill`: X4's own (join_need_fill_native) unless a test installed another.
    pub static JOIN_NEED_FILL: Cell<Option<extern "C" fn(*mut void)>> =
        Cell::new(Some(c_api::c_functions::join_need_fill_native)) => "join_need_fill";
}
x4::hub! {
    /// The call behind `join_srcs_register`: X4's own (join_srcs_register_native) unless a test installed
    /// another.
    pub static JOIN_SRCS_REGISTER: Cell<Option<extern "C" fn(Address, u32, Address) -> c_int>> =
        Cell::new(Some(c_api::c_functions::join_srcs_register_native)) => "join_srcs_register";
}
x4::hub! {
    /// The call behind `join_srcs_drop`: X4's own (join_srcs_drop_native) unless a test installed another.
    pub static JOIN_SRCS_DROP: Cell<Option<extern "C" fn(Address, Address)>> =
        Cell::new(Some(c_api::c_functions::join_srcs_drop_native)) => "join_srcs_drop";
}
x4::hub! {
    /// The call behind `join_npca_start`: X4's own (join_npca_start_native) unless a test installed another.
    pub static JOIN_NPCA_START: Cell<Option<extern "C" fn(*mut void)>> =
        Cell::new(Some(c_api::c_functions::join_npca_start_native)) => "join_npca_start";
}
x4::hub! {
    /// The call behind `join_spec_add`: X4's own (join_spec_add_native) unless a test installed another.
    pub static JOIN_SPEC_ADD: Cell<Option<extern "C" fn(Address, *const SpecRecord)>> =
        Cell::new(Some(c_api::c_functions::join_spec_add_native)) => "join_spec_add";
}
x4::hub! {
    /// The call behind `join_zref_lock`: X4's own (join_zref_lock_native) unless a test installed another.
    pub static JOIN_ZREF_LOCK: Cell<Option<extern "C" fn(c_int)>> =
        Cell::new(Some(c_api::c_functions::join_zref_lock_native)) => "join_zref_lock";
}
x4::hub! {
    /// The call behind `join_zref_add`: X4's own (join_zref_add_native) unless a test installed another.
    pub static JOIN_ZREF_ADD: Cell<Option<extern "C" fn(Address)>> =
        Cell::new(Some(c_api::c_functions::join_zref_add_native)) => "join_zref_add";
}
x4::hub! {
    /// The call behind `join_jobe_assign`: X4's own (join_jobe_assign_native) unless a test installed
    /// another.
    pub static JOIN_JOBE_ASSIGN: Cell<Option<extern "C" fn(*mut void, *const c_char, usize) -> *mut void>> =
        Cell::new(Some(c_api::c_functions::join_jobe_assign_native)) => "join_jobe_assign";
}
x4::hub! {
    /// The call behind `join_evqt_type`: X4's own (join_evqt_type_native) unless a test installed another.
    pub static JOIN_EVQT_TYPE: Cell<Option<extern "C" fn(u32) -> u32>> =
        Cell::new(Some(c_api::c_functions::join_evqt_type_native)) => "join_evqt_type";
}
x4::hub! {
    /// The call behind `join_evqt_post`: X4's own (join_evqt_post_native) unless a test installed another.
    pub static JOIN_EVQT_POST: Cell<Option<extern "C" fn(*mut void, *mut void, f64, c_char)>> =
        Cell::new(Some(c_api::c_functions::join_evqt_post_native)) => "join_evqt_post";
}
x4::hub! {
    /// The call behind `join_evqt_remove`: X4's own (join_evqt_remove_native) unless a test installed
    /// another.
    pub static JOIN_EVQT_REMOVE: Cell<Option<extern "C" fn(*mut void, c_int, f64)>> =
        Cell::new(Some(c_api::c_functions::join_evqt_remove_native)) => "join_evqt_remove";
}
x4::hub! {
    /// The call behind `join_world_find`: none (X4's registry) unless a test installed another.
    pub static JOIN_WORLD_FIND: Cell<Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void>> =
        Cell::new(None) => "join_world_find";
}
x4::hub! {
    /// The call behind `join_pcf_call`: X4's own (join_pcf_native) unless a test installed another.
    pub static JOIN_PCF_CALL: Cell<Option<extern "C" fn(*mut void, u32, *const u32)>> =
        Cell::new(Some(c_api::c_functions::join_pcf_native)) => "join_pcf_call";
}
x4::hub! {
    /// The call behind `join_grav_lock`: X4's own (join_grav_lock_native) unless a test installed another.
    pub static JOIN_GRAV_LOCK: Cell<Option<extern "C" fn(*mut void, c_int)>> =
        Cell::new(Some(c_api::c_functions::join_grav_lock_native)) => "join_grav_lock";
}
x4::hub! {
    /// The call behind `join_grav_lookup`: X4's own (join_grav_lookup_native) unless a test installed
    /// another.
    pub static JOIN_GRAV_LOOKUP: Cell<Option<extern "C" fn(*mut void, u64) -> *mut void>> =
        Cell::new(Some(c_api::c_functions::join_grav_lookup_native)) => "join_grav_lookup";
}
x4::hub! {
    /// The call behind `join_gravq_cs`: X4's own (join_gravq_cs_native) unless a test installed another.
    pub static JOIN_GRAVQ_CS: Cell<Option<extern "C" fn(*mut void, c_int)>> =
        Cell::new(Some(c_api::c_functions::join_gravq_cs_native)) => "join_gravq_cs";
}
x4::hub! {
    /// The call behind `join_gravb_insert`: X4's own (join_gravb_insert_native) unless a test installed
    /// another.
    pub static JOIN_GRAVB_INSERT: Cell<Option<extern "C" fn(*mut void, *mut u64) -> *mut void>> =
        Cell::new(Some(c_api::c_functions::join_gravb_insert_native)) => "join_gravb_insert";
}
x4::hub! {
    /// The call behind `join_mapped`: X4's own (join_mapped_os) unless a test installed another.
    pub static JOIN_MAPPED: Cell<Option<extern "C" fn(u64) -> c_int>> =
        Cell::new(Some(c_api::c_functions::join_mapped_os)) => "join_mapped";
}
x4::hub! {
    /// The call behind `join_mapped_low`: X4's own (join_mapped_private_os) unless a test installed another.
    pub static JOIN_MAPPED_LOW: Cell<Option<extern "C" fn(u64) -> c_int>> =
        Cell::new(Some(c_api::c_functions::join_mapped_private_os)) => "join_mapped_low";
}

// ---- switches with a default, the capture pool's handles, the test registry's map ----

x4::hub! {
    /// The listener kinds SRCS records, a bit per listener key kind (the script contexts).
    pub static JOIN_SRCS_KINDS: Cell<c_uint> = Cell::new((1 << 1) | (1 << 2)) => "join_srcs_kinds";
}
x4::hub! {
    /// The most capture worker threads (at most half the processors; 0: all on the main thread).
    pub static JCW_POOL_WANT: Cell<c_uint> = Cell::new(8) => "jcw_pool_want";
}
x4::hub! {
    /// Which of the six ship words the SHPW admission writes, a bit per word (an experiment; default all).
    pub static JOIN_SHPW_MASK: Cell<c_uint> = Cell::new(0x3f) => "join_shpw_mask";
}
x4::hub! {
    /// The containers whose float +0xa14 the STNW admission writes: bit 1 stations, bit 2 ships (default both).
    pub static JOIN_STNW_MASK: Cell<c_uint> = Cell::new(3) => "join_stnw_mask";
}
x4::hub! {
    /// The VIEWM switch: the views' published motion rides the package and the joiner takes it (default on).
    pub static JOIN_VIEWM_ON: Cell<c_int> = Cell::new(1) => "join_viewm_on";
}
x4::hub! {
    /// The capture workers' go events, one per worker.
    pub static JCW_GO: Cell<[*mut void; 8]> = Cell::new([core::ptr::null_mut(); 8]) => "jcw_go";
}
x4::hub! {
    /// The event the last capture worker sets when the tasks are done.
    pub static JCW_DONE: Cell<*mut void> = Cell::new(core::ptr::null_mut()) => "jcw_done";
}
x4::hub! {
    /// The test registry's map (NULL in the game, where X4's registry answers).
    pub static JOIN_WORLD_MAP: Cell<*mut void> = Cell::new(core::ptr::null_mut()) => "join_world_map";
}
x4::hub! {
    /// The tables the capture workers fill (published before the workers start).
    pub static JCW_T: Cell<*mut c_api::JoinTables> = Cell::new(core::ptr::null_mut()) => "jcw_t";
}
x4::hub! {
    /// Each capture task's time in microseconds, one per task of the capture's task table.
    pub static JCW_TASK_US: Cell<[u64; 50]> = Cell::new([0; 50]) => "jcw_task_us";
}
x4::hub! {
    /// The performance counter at the capture walk's last timing mark.
    pub static JCW_LAST: Cell<i64> = Cell::new(0) => "jcw_last";
}

// ---- the records the capture and the admission use as scratch (main thread) ----

/// A SOLVER record of zeros (C's static record before its first use).
const SOLVER_ZERO: SolverRecord = SolverRecord {
    portable: 0,
    flags: 0,
    kind: 0,
    pointers: 0,
    reserved: 0,
    pointer: [0; SOLVER_POINTERS],
    data: [0; SOLVER_BYTES],
};
/// A BULLET record of zeros.
const BULLET_ZERO: BulletRecord = BulletRecord {
    zone: 0,
    shooter: 0,
    position: 0,
    index: 0,
    flags: 0,
    motion_kind: 0,
    macro_name: [0; BULLET_MACRO],
    bullet: [0; BULLET_BYTES],
    motion: [0; BULLET_MOTION],
};
/// A ROUTE record of zeros.
const ROUTE_ZERO: RouteRecord = RouteRecord {
    portable: 0,
    kind: 0,
    list: 0,
    index: 0,
    flags: 0,
    reserved: 0,
    refs: [0; ROUTE_REFS],
    data: [0; ROUTE_DATA],
};
/// A SHGR retry of zeros.
const SHGR_ZERO: ShgrWait = ShgrWait { container: 0, child: 0, key: 0, pad: 0, value: 0.0, changed: 0.0 };
/// The route points one capture or admission handles at most (C's JOIN_ROUTE_POINTS).
const ROUTE_POINTS: usize = 256;
/// The SHGR retries the admission keeps at most (C's JOIN_SHGR_PENDING).
const SHGR_PENDING: usize = 4096;

x4::hub! {
    /// The SOLVER capture's and admission's record scratch.
    pub static JOIN_SOLVER_SCRATCH: Cell<SolverRecord> = Cell::new(SOLVER_ZERO) => "join_solver_scratch";
}
x4::hub! {
    /// The BULLET capture's record scratch.
    pub static JOIN_BULLET_SCRATCH: Cell<BulletRecord> = Cell::new(BULLET_ZERO) => "join_bullet_scratch";
}
x4::hub! {
    /// The ROUTE capture's points, both lists.
    pub static JOIN_ROUTE_POINTS: Cell<[RouteRecord; 2 * ROUTE_POINTS]> =
        Cell::new([ROUTE_ZERO; 2 * ROUTE_POINTS]) => "join_route_points";
}
x4::hub! {
    /// The STEER capture's points.
    pub static JOIN_STEER_POINTS: Cell<[RouteRecord; ROUTE_POINTS]> =
        Cell::new([ROUTE_ZERO; ROUTE_POINTS]) => "join_steer_points";
}
x4::hub! {
    /// The SHGR admission's retries (a shield group read later than the admission).
    pub static JOIN_SHGR_WAIT: Cell<[ShgrWait; SHGR_PENDING]> =
        Cell::new([SHGR_ZERO; SHGR_PENDING]) => "join_shgr_wait";
}
x4::hub! {
    /// The settled poses the admission restores after T+1 (a C-heap list; NULL when none).
    pub static JOIN_GRAVP_SET: Cell<*mut GravpSettled> = Cell::new(core::ptr::null_mut()) => "join_gravp_set";
}
x4::hub! {
    /// The radar view entries the admission keeps (a C-heap list; NULL when none).
    pub static JOIN_GRAVD_KEEP: Cell<*mut GravdKeep> = Cell::new(core::ptr::null_mut()) => "join_gravd_keep";
}

// ---- the state whose records C declared without a name (join_world/types.h names them) ----

/// The level fixes at level 7 or more the admission keeps (C's JOIN_ATTN_HIGH_IDS).
const ATTN_HIGH_IDS: usize = 8;
/// VIEWF's histogram lines (C's JOIN_VIEWF_HIST).
const VIEWF_HIST: usize = 32;
/// The vtables BUPD's class test remembers in one capture.
const BUPD_SEEN: usize = 512;
/// OMGS's masks at most.
const OMGS_MASKS: usize = 64;
/// The capture's timed parts at most (C's JCW_MAX).
const JCW_MAX: usize = 96;

x4::hub! {
    /// The first level fixes at level 7 or more (diagnostic, the JOIN status row's attn_high=).
    pub static JOIN_ATTN_HIGH_IDS: Cell<[AttnHighId; ATTN_HIGH_IDS]> =
        Cell::new([AttnHighId { portable: 0, from: 0, to: 0 }; ATTN_HIGH_IDS]) => "join_attn_high_ids";
}
x4::hub! {
    /// VIEWF's most common rewrites (diagnostic).
    pub static JOIN_VIEWF_HIST: Cell<[ViewfHist; VIEWF_HIST]> =
        Cell::new([ViewfHist { rel: 0, have: 0, want: 0, n: 0 }; VIEWF_HIST]) => "join_viewf_hist";
}
x4::hub! {
    /// The T+1 probe's linear models and counts (tests read them by name).
    pub static JOIN_T1: Cell<T1Probe> = Cell::new(T1Probe {
        items: core::ptr::null_mut(),
        n: 0,
        cap: 0,
        listed: 0,
        armed: 0,
        tick: 0,
        probed: 0,
        stepped: 0,
        newleg: 0,
        pending: 0,
        retarget: 0,
        missing: 0,
    }) => "join_t1";
}
x4::hub! {
    /// The T+1 probe's steering and spline Agents and their rows (tests read them by name).
    pub static JOIN_T1X: Cell<T1Rows> = Cell::new(T1Rows {
        runtime: [0; T1X],
        portable: [0; T1X],
        n: 0,
        nrows: 0,
        rows: [[0; T1X_ROW]; T1X],
    }) => "join_t1x";
}
x4::hub! {
    /// X4's Junction calls HWCF uses (the pins at the first admission, or a test's).
    pub static JOIN_HWCF_FN: Cell<HwcfCalls> =
        Cell::new(HwcfCalls { ctor: None, insert: None, dtor: None, pinned: 0 }) => "join_hwcf_fn";
}
x4::hub! {
    /// HWCF's refusal for the JOIN status row ("-" when none).
    pub static JOIN_HWCF_WHY: Cell<*const c_char> = Cell::new(c"-".as_ptr()) => "join_hwcf_why";
}
x4::hub! {
    /// X4's allocator SMOV builds a movement with (the pin, or a test's).
    pub static JOIN_SMOV_FN: Cell<SmovCalls> =
        Cell::new(SmovCalls { alloc: None, pinned: 0 }) => "join_smov_fn";
}
x4::hub! {
    /// SMOV's refusal for the JOIN status row ("-" when none).
    pub static JOIN_SMOV_WHY: Cell<*const c_char> = Cell::new(c"-".as_ptr()) => "join_smov_why";
}
x4::hub! {
    /// OMGS's masks: the controller ranges the capture zeroes.
    pub static JOIN_OMGS_MASK: Cell<[OmgsMask; OMGS_MASKS]> =
        Cell::new([OmgsMask { at: 0, len: 0 }; OMGS_MASKS]) => "join_omgs_mask";
}
x4::hub! {
    /// BUPD's class test per vtable, once a capture (the main thread's walk only).
    pub static JOIN_BUPD_SEEN: Cell<[BupdSeen; BUPD_SEEN]> =
        Cell::new([BupdSeen { vtable: 0, bupd: 0 }; BUPD_SEEN]) => "join_bupd_seen";
}
x4::hub! {
    /// SHOOT's records whose controller the joiner lacked at the admission (a C-heap list; NULL when none).
    pub static JOIN_SHOOT_LATE: Cell<*mut ShootLate> = Cell::new(core::ptr::null_mut()) => "join_shoot_late";
}
x4::hub! {
    /// The capture's timed parts' names (the JOIN status row's cap_world=).
    pub static JCW_NAME: Cell<[*const c_char; JCW_MAX]> =
        Cell::new([core::ptr::null(); JCW_MAX]) => "jcw_name";
}

// ---- the calls tests replace whose defaults are a neighbour's (None: that neighbour's call) ----

x4::hub! {
    /// The EVQT diff's line writer: crash_note_write (diagnostics/crash_note) unless a test installed one.
    pub static JOIN_EVQT_DIFF_WRITE: Cell<Option<extern "C" fn(*const c_char, c_int)>> =
        Cell::new(None) => "join_evqt_diff_write";
}
x4::hub! {
    /// SetAttention's PostEvent swap: the join's join_attn_post_swap_native unless a test installed another.
    pub static JOIN_ATTN_POST_SWAP: Cell<Option<extern "C" fn(c_int) -> c_int>> =
        Cell::new(None) => "join_attn_post_swap";
}
x4::hub! {
    /// The joiner's own identities: the join's join_capture_ids unless a test installed another.
    pub static JOIN_WORLD_IDS: Cell<Option<extern "C" fn(*mut c_api::JoinTables) -> c_int>> =
        Cell::new(None) => "join_world_ids";
}

/// A snapshot of the joiner's solver block at the admission (main thread; C's join_solver_own scratch).
pub static JOIN_SOLVER_OWN: Cell<[u8; 102240]> = Cell::new([0; 102240]);
