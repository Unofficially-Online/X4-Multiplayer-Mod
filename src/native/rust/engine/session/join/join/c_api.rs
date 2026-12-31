//! What the C unit sees of the join while C code still reads it (tools/dev/rust_shell.py), and what the join's Rust
//! takes from its kept C and its neighbours (the join's reader, the thread block, the fixture holders, the region
//! camera's keys, the traffic restart, crash notes, the refusal note, the test seams). The parts not in Rust stay C
//! (session/join/join/*.h, included through session/join/join_parts.h after the switch; the refusal notes of
//! keys.h, variadic, in both builds; the Lua methods in session/join/lua/join_kept_lua.h).
use crate::win_ffi::c_long;
use core::ffi::c_void;
use x4::c::*;
use x4::crt::CBlock;
use x4::data::{
    ai_director, ai_script_context, ai_wake_tree, body, cue, event, event_system, image, job_engine,
    md_scheduler, pathing_manager, return_unit_event, script_value_table, trade_cargo_arrived_event,
};
use x4::{Address, CText, Row};

use super::orders_walk::CLASSES;
use super::portables_digest::PORTABLE_BYTES;
use super::records::*;
use super::state::STATE;
use super::types::{
    CtxRecord, CueiRecord, GoneRecord, IdRecord, KeyCache, MdRecord, ROOTS, VecRecord, WakeRecord,
};
use super::{
    Classes, attention_filter, contexts_admit, contexts_capture, contexts_list, cues_admit, cues_capture,
    cues_name, cues_ordinal, dues_find, events_hold, events_repost, files_hash, files_read, files_write,
    handover_mark, identities_capture, ids_map, imports_observe, jobs_write, keys_cache, levels_set,
    modules_audit, packages_build, packages_read, packages_refuse, patches_install, portables_digest,
    probe_keep, raws_delete, saves_compress, shapes_hold, shapes_reset, walk_orders, write_classes,
};

/// The first byte of X4's `call rel32` (the call patches check it before a swap).
pub const CALL_OPCODE: u8 = 0xe8;

/// The join's reader (C's join_read: the guarded copy unless a test set another).
pub fn reader() -> Reader {
    Reader(reader_c())
}

/// A package's tables as C hands them over.
#[derive(Clone, Copy)]
pub struct Tables(*const JoinTables);

impl Tables {
    /// The GATE record's step T (C's t->gate.tick).
    pub fn tick(self) -> u64 {
        tables_tick_c(self.0)
    }

    /// The GATE record's game time at T, as its bits (t->gate.game).
    pub fn game_bits(self) -> u64 {
        tables_game_c(self.0)
    }

    /// The package's version (t->version).
    pub fn version(self) -> u32 {
        tables_version_c(self.0)
    }

    /// The ID records (t->nids).
    pub fn id_count(self) -> u32 {
        tables_nids_c(self.0)
    }

    /// ID record `i`'s class (t->ids[i].klass).
    pub fn id_class(self, i: u32) -> u32 {
        tables_id_klass_c(self.0, i)
    }

    /// ID record `i`'s portable key (t->ids[i].portable).
    pub fn id_portable(self, i: u32) -> u64 {
        tables_id_portable_c(self.0, i)
    }

    /// Whether the GATE record holds the session's view of any fixture actor (join_fixture_any(&t->gate)).
    pub fn fixture_any(self) -> bool {
        fixture_any_c(self.0) != 0
    }

    /// The session's view of fixture actor `a` at T (t->gate.fixture[a]).
    pub fn fixture_view(self, a: u32) -> u32 {
        fixture_view_c(self.0, a)
    }
}

/// A record table the portable digest hashes whole (its count and the SHA-256 of its records' bytes).
#[derive(Clone, Copy)]
pub enum Section {
    /// t->health (the world side table's HEALTH records).
    Health,
    /// t->pose (POSE records).
    Pose,
    /// t->shield (SHIELD records).
    Shield,
    /// t->nav (NAV records).
    Nav,
    /// t->attn (ATTN records).
    Attn,
    /// t->keys (KEYS records).
    Keys,
    /// t->path (PATH records).
    Path,
    /// t->region (REGION records).
    Region,
    /// t->flight (FLIGHT records).
    Flight,
    /// t->spline (SPLINE records).
    Spline,
    /// t->agent (AGENT records).
    Agent,
    /// t->route (ROUTE records).
    Route,
    /// t->param (PARAM records).
    Param,
    /// t->dock (DOCK records).
    Dock,
    /// t->steer (STEER records).
    Steer,
    /// t->steerpt (STEERPT records).
    Steerpt,
    /// t->gravn (GRAVN records).
    Gravn,
    /// t->jobe (JOBE records).
    Jobe,
}

/// A record table as C holds it: its count and its records' bytes (count * sizeof record).
pub struct Records<'a> {
    /// The records (t->n<name>).
    pub count: u32,
    /// Their bytes (empty while none).
    pub bytes: &'a [u8],
}

/// The bytes C hashes of a GRAVQ record's head: portable, index, kind, flags, event (C's 24).
pub const GRAVQ_HEAD_BYTES: usize = 24;

/// The bytes C hashes of a SPLM record's entries, segments and pairs each (two u32: C's 8).
pub const SPLM_PAIR_BYTES: usize = 8;

/// The bytes C hashes from a GRAVP record's view (rel and flags: C's &rel, 8).
pub const GRAVP_VIEW_BYTES: usize = 8;

/// A copy of t's MD records in join_md_order (malloc, memcpy and qsort with state.h's comparator: C's order).
pub struct MdSorted {
    /// The copy (NULL when there are no records).
    records: *mut MdRecord,
    /// Its records.
    count: u32,
}

impl MdSorted {
    /// The sorted records.
    pub fn records(&self) -> &[MdRecord] {
        slice(self.records, self.count as usize)
    }

    /// The copy freed (C's free(sorted)).
    pub fn free(self) {
        md_sorted_free_c(self.records);
    }
}

impl Tables {
    /// t's CTX records.
    pub fn ctx(self) -> &'static [CtxRecord] {
        slice(tables_ctx_read_c(self.0), tables_nctx_read_c(self.0) as usize)
    }

    /// t's WAKE records.
    pub fn wake(self) -> &'static [WakeRecord] {
        slice(tables_wake_read_c(self.0), tables_nwake_read_c(self.0) as usize)
    }

    /// t's VEC records.
    pub fn vec(self) -> &'static [VecRecord] {
        slice(tables_vec_read_c(self.0), tables_nvec_read_c(self.0) as usize)
    }

    /// t's MD records sorted into a copy; None when the heap refuses it (C's `t->nmd && !sorted`).
    pub fn md_sorted(self) -> Option<MdSorted> {
        let count = tables_nmd_read_c(self.0);
        let records = md_sorted_c(self.0);
        if count != 0 && records.is_null() {
            return None;
        }
        Some(MdSorted { records, count })
    }

    /// One record table hashed whole.
    pub fn records(self, section: Section) -> Records<'static> {
        let mut count = 0u32;
        let mut bytes = 0usize;
        let at = match section {
            Section::Health => tables_health_view_c(self.0, &mut count, &mut bytes),
            Section::Pose => tables_pose_view_c(self.0, &mut count, &mut bytes),
            Section::Shield => tables_shield_view_c(self.0, &mut count, &mut bytes),
            Section::Nav => tables_nav_view_c(self.0, &mut count, &mut bytes),
            Section::Attn => tables_attn_view_c(self.0, &mut count, &mut bytes),
            Section::Keys => tables_keys_view_c(self.0, &mut count, &mut bytes),
            Section::Path => tables_path_view_c(self.0, &mut count, &mut bytes),
            Section::Region => tables_region_view_c(self.0, &mut count, &mut bytes),
            Section::Flight => tables_flight_view_c(self.0, &mut count, &mut bytes),
            Section::Spline => tables_spline_view_c(self.0, &mut count, &mut bytes),
            Section::Agent => tables_agent_view_c(self.0, &mut count, &mut bytes),
            Section::Route => tables_route_view_c(self.0, &mut count, &mut bytes),
            Section::Param => tables_param_view_c(self.0, &mut count, &mut bytes),
            Section::Dock => tables_dock_view_c(self.0, &mut count, &mut bytes),
            Section::Steer => tables_steer_view_c(self.0, &mut count, &mut bytes),
            Section::Steerpt => tables_steerpt_view_c(self.0, &mut count, &mut bytes),
            Section::Gravn => tables_gravn_view_c(self.0, &mut count, &mut bytes),
            Section::Jobe => tables_jobe_view_c(self.0, &mut count, &mut bytes),
        };
        Records { count, bytes: slice(at, bytes) }
    }

    /// t->nsolver.
    pub fn solver_count(self) -> u32 {
        tables_nsolver_c(self.0)
    }

    /// SOLVER record `i`'s Agent (t->solver[i].portable).
    pub fn solver_portable(self, i: u32) -> u64 {
        tables_solver_portable_c(self.0, i)
    }

    /// SOLVER record `i`'s model (t->solver[i].kind).
    pub fn solver_kind(self, i: u32) -> u32 {
        tables_solver_kind_c(self.0, i)
    }

    /// t->ngrav.
    pub fn grav_count(self) -> u32 {
        tables_ngrav_c(self.0)
    }

    /// t->ngravc.
    pub fn gravc_count(self) -> u32 {
        tables_ngravc_c(self.0)
    }

    /// t->ngravs.
    pub fn gravs_count(self) -> u32 {
        tables_ngravs_c(self.0)
    }

    /// GRAV record `i`'s unit (t->grav[i].portable).
    pub fn grav_portable(self, i: u32) -> u64 {
        tables_grav_portable_c(self.0, i)
    }

    /// GRAV record `i`'s kind (t->grav[i].kind).
    pub fn grav_kind(self, i: u32) -> u32 {
        tables_grav_kind_c(self.0, i)
    }

    /// GRAV record `i`'s contacts per list as bytes (t->grav[i].count, sizeof of it).
    pub fn grav_contacts(self, i: u32) -> &'static [u8] {
        let mut bytes = 0usize;
        let at = tables_grav_contacts_c(self.0, i, &mut bytes);
        slice(at, bytes)
    }

    /// t->nsplm.
    pub fn splm_count(self) -> u32 {
        tables_nsplm_c(self.0)
    }

    /// t->nsplme.
    pub fn splme_count(self) -> u32 {
        tables_nsplme_c(self.0)
    }

    /// t->nsplmseg.
    pub fn splmseg_count(self) -> u32 {
        tables_nsplmseg_c(self.0)
    }

    /// SPLM record `i`'s model owner (t->splm[i].portable).
    pub fn splm_portable(self, i: u32) -> u64 {
        tables_splm_portable_c(self.0, i)
    }

    /// SPLM record `i`'s two entry counts as bytes (t->splm[i].entries).
    pub fn splm_entries(self, i: u32) -> &'static [u8] {
        slice(tables_splm_entries_c(self.0, i), SPLM_PAIR_BYTES)
    }

    /// SPLM record `i`'s requests (t->splm[i].requests).
    pub fn splm_requests(self, i: u32) -> u32 {
        tables_splm_requests_c(self.0, i)
    }

    /// SPLM record `i`'s two segment counts as bytes (t->splm[i].segments).
    pub fn splm_segments(self, i: u32) -> &'static [u8] {
        slice(tables_splm_segments_c(self.0, i), SPLM_PAIR_BYTES)
    }

    /// SPLM record `i`'s two pair counts as bytes (t->splm[i].pairs).
    pub fn splm_pairs(self, i: u32) -> &'static [u8] {
        slice(tables_splm_pairs_c(self.0, i), SPLM_PAIR_BYTES)
    }

    /// t->ngravp.
    pub fn gravp_count(self) -> u32 {
        tables_ngravp_c(self.0)
    }

    /// GRAVP record `i`'s object (t->gravp[i].portable).
    pub fn gravp_portable(self, i: u32) -> u64 {
        tables_gravp_portable_c(self.0, i)
    }

    /// GRAVP record `i`'s view and flags as bytes (C's &t->gravp[i].rel, 8).
    pub fn gravp_view(self, i: u32) -> &'static [u8] {
        slice(tables_gravp_view_c(self.0, i), GRAVP_VIEW_BYTES)
    }

    /// t->ngravq.
    pub fn gravq_count(self) -> u32 {
        tables_ngravq_c(self.0)
    }

    /// GRAVQ record `i`'s head as bytes (C's &t->gravq[i], 24).
    pub fn gravq_head(self, i: u32) -> &'static [u8] {
        slice(tables_gravq_c(self.0, i), GRAVQ_HEAD_BYTES)
    }
}

/// join_portable for C: the digest's 16 bytes into C's `out` (NULL ends the process: C's memcpy faults).
fn portable_c(t: *const JoinTables, out: *mut u8) -> c_int {
    let out: &mut [u8; PORTABLE_BYTES] =
        slice_mut(out, PORTABLE_BYTES).try_into().expect("join_portable: 16 bytes");
    flag(portables_digest::portable(Tables(t), out))
}

/// A section of the package, in no particular order (PACKAGE_SECTIONS gives the package's).
#[derive(Clone, Copy)]
pub enum Part {
    /// GATE (JOIN_SEC_GATE).
    Gate,
    /// IDS (JOIN_SEC_IDS).
    Ids,
    /// WAKE (JOIN_SEC_WAKE).
    Wake,
    /// WAKEVEC (JOIN_SEC_WAKEVEC).
    Wakevec,
    /// MDHEAP (JOIN_SEC_MDHEAP).
    Mdheap,
    /// MODULES (JOIN_SEC_MODULES).
    Modules,
    /// CTX (JOIN_SEC_CTX).
    Ctx,
    /// LUA (JOIN_SEC_LUA).
    Lua,
    /// HEALTH (JOIN_SEC_HEALTH).
    Health,
    /// POSE (JOIN_SEC_POSE).
    Pose,
    /// SHIELD (JOIN_SEC_SHIELD).
    Shield,
    /// NAV (JOIN_SEC_NAV).
    Nav,
    /// ATTN (JOIN_SEC_ATTN).
    Attn,
    /// KEYS (JOIN_SEC_KEYS).
    Keys,
    /// PATH (JOIN_SEC_PATH).
    Path,
    /// REGION (JOIN_SEC_REGION).
    Region,
    /// FLIGHT (JOIN_SEC_FLIGHT).
    Flight,
    /// SPLINE (JOIN_SEC_SPLINE).
    Spline,
    /// AGENT (JOIN_SEC_AGENT).
    Agent,
    /// ROUTE (JOIN_SEC_ROUTE).
    Route,
    /// PARAM (JOIN_SEC_PARAM).
    Param,
    /// DOCK (JOIN_SEC_DOCK).
    Dock,
    /// STEER (JOIN_SEC_STEER).
    Steer,
    /// STEERPT (JOIN_SEC_STEERPT).
    Steerpt,
    /// SOLVER (JOIN_SEC_SOLVER).
    Solver,
    /// BULLET (JOIN_SEC_BULLET).
    Bullet,
    /// GRAV (JOIN_SEC_GRAV).
    Grav,
    /// GRAVC (JOIN_SEC_GRAVC).
    Gravc,
    /// GRAVS (JOIN_SEC_GRAVS).
    Gravs,
    /// SPLM (JOIN_SEC_SPLM).
    Splm,
    /// SPLME (JOIN_SEC_SPLME).
    Splme,
    /// SPLMSEG (JOIN_SEC_SPLMSEG).
    Splmseg,
    /// GRAVN (JOIN_SEC_GRAVN).
    Gravn,
    /// GRAVP (JOIN_SEC_GRAVP).
    Gravp,
    /// GRAVQ (JOIN_SEC_GRAVQ).
    Gravq,
    /// JOBE (JOIN_SEC_JOBE).
    Jobe,
    /// EVQT (JOIN_SEC_EVQT).
    Evqt,
    /// GRAVD (JOIN_SEC_GRAVD).
    Gravd,
    /// VIEWK (JOIN_SEC_VIEWK).
    Viewk,
    /// VIEWKC (JOIN_SEC_VIEWKC).
    Viewkc,
    /// VIEWF (JOIN_SEC_VIEWF).
    Viewf,
    /// VIEWP (JOIN_SEC_VIEWP).
    Viewp,
    /// SHOOT (JOIN_SEC_SHOOT).
    Shoot,
    /// ATTK (JOIN_SEC_ATTK).
    Attk,
    /// LIVEF (JOIN_SEC_LIVEF).
    Livef,
    /// SPEC (JOIN_SEC_SPEC).
    Spec,
    /// NAVC (JOIN_SEC_NAVC).
    Navc,
    /// JOBS (JOIN_SEC_JOBS).
    Jobs,
    /// GONE (JOIN_SEC_GONE).
    Gone,
    /// BODY (JOIN_SEC_BODY).
    Body,
    /// BUPD (JOIN_SEC_BUPD).
    Bupd,
    /// LDC (JOIN_SEC_LDC).
    Ldc,
    /// NAVT (JOIN_SEC_NAVT).
    Navt,
    /// NMESH (JOIN_SEC_NMESH).
    Nmesh,
    /// NOCT (JOIN_SEC_NOCT).
    Noct,
    /// AGTT (JOIN_SEC_AGTT).
    Agtt,
    /// AGCB (JOIN_SEC_AGCB).
    Agcb,
    /// PBNK (JOIN_SEC_PBNK).
    Pbnk,
    /// PEND (JOIN_SEC_PEND).
    Pend,
    /// GRAVB (JOIN_SEC_GRAVB).
    Gravb,
    /// VIEWL (JOIN_SEC_VIEWL).
    Viewl,
    /// IKV (JOIN_SEC_IKV).
    Ikv,
    /// RCNT (JOIN_SEC_RCNT).
    Rcnt,
    /// ECOS (JOIN_SEC_ECOS).
    Ecos,
    /// SHPW (JOIN_SEC_SHPW).
    Shpw,
    /// TRDN (JOIN_SEC_TRDN).
    Trdn,
    /// NPCA (JOIN_SEC_NPCA).
    Npca,
    /// JOBG (JOIN_SEC_JOBG).
    Jobg,
    /// CODE (JOIN_SEC_CODE).
    Code,
    /// ENGR (JOIN_SEC_ENGR).
    Engr,
    /// SHGR (JOIN_SEC_SHGR).
    Shgr,
    /// BNDS (JOIN_SEC_BNDS).
    Bnds,
    /// OMGS (JOIN_SEC_OMGS).
    Omgs,
    /// RESV (JOIN_SEC_RESV).
    Resv,
    /// PCSV (JOIN_SEC_PCSV).
    Pcsv,
    /// CONN (JOIN_SEC_CONN).
    Conn,
    /// WARP (JOIN_SEC_WARP).
    Warp,
    /// ARES (JOIN_SEC_ARES).
    Ares,
    /// LSTN (JOIN_SEC_LSTN).
    Lstn,
    /// UNDK (JOIN_SEC_UNDK).
    Undk,
    /// SRCS (JOIN_SEC_SRCS).
    Srcs,
    /// FOBJ (JOIN_SEC_FOBJ).
    Fobj,
    /// CUEI (JOIN_SEC_CUEI).
    Cuei,
    /// ANIS (JOIN_SEC_ANIS).
    Anis,
    /// ANIL (JOIN_SEC_ANIL).
    Anil,
    /// ZREF (JOIN_SEC_ZREF).
    Zref,
    /// SREF (JOIN_SEC_SREF).
    Sref,
    /// PMOD (JOIN_SEC_PMOD).
    Pmod,
    /// NEED (JOIN_SEC_NEED).
    Need,
    /// ACCT (JOIN_SEC_ACCT).
    Acct,
    /// KIDS (JOIN_SEC_KIDS).
    Kids,
    /// DOOR (JOIN_SEC_DOOR).
    Door,
    /// DRON (JOIN_SEC_DRON).
    Dron,
    /// REFP (JOIN_SEC_REFP).
    Refp,
    /// SPWN (JOIN_SEC_SPWN).
    Spwn,
    /// DKEY (JOIN_SEC_DKEY).
    Dkey,
    /// DEFR (JOIN_SEC_DEFR).
    Defr,
    /// BCLK (JOIN_SEC_BCLK).
    Bclk,
    /// HWCF (JOIN_SEC_HWCF).
    Hwcf,
    /// TURT (JOIN_SEC_TURT).
    Turt,
    /// SMOV (JOIN_SEC_SMOV).
    Smov,
    /// BAYF (JOIN_SEC_BAYF).
    Bayf,
    /// Optional shared ID recycling records (JOIN_SEC_RRCS).
    Rrcs,
    /// Optional published motion of the view blocks (JOIN_SEC_VIEWM).
    Viewm,
    /// Optional live protocol-5 adaptive + dynamic tick-rate state (JOIN_SEC_ADAPT).
    Adapt,
}

/// One section as the package writes it: C's kind, its count, its bytes and the payload (C's join_section
/// arguments).
pub struct SectionView<'a> {
    /// C's JOIN_SEC_* kind.
    pub kind: u32,
    /// Its records (1 for GATE).
    pub count: u32,
    /// Its payload's bytes as the head says.
    pub bytes: u64,
    /// The payload (empty while none).
    pub payload: &'a [u8],
}

impl Part {
    /// The section's kind number in a head (C's JOIN_SEC_*).
    pub fn kind(self) -> u32 {
        match self {
            Part::Gate => part_gate_kind_c(),
            Part::Ids => part_ids_kind_c(),
            Part::Wake => part_wake_kind_c(),
            Part::Wakevec => part_wakevec_kind_c(),
            Part::Mdheap => part_mdheap_kind_c(),
            Part::Modules => part_modules_kind_c(),
            Part::Ctx => part_ctx_kind_c(),
            Part::Lua => part_lua_kind_c(),
            Part::Health => part_health_kind_c(),
            Part::Pose => part_pose_kind_c(),
            Part::Shield => part_shield_kind_c(),
            Part::Nav => part_nav_kind_c(),
            Part::Attn => part_attn_kind_c(),
            Part::Keys => part_keys_kind_c(),
            Part::Path => part_path_kind_c(),
            Part::Region => part_region_kind_c(),
            Part::Flight => part_flight_kind_c(),
            Part::Spline => part_spline_kind_c(),
            Part::Agent => part_agent_kind_c(),
            Part::Route => part_route_kind_c(),
            Part::Param => part_param_kind_c(),
            Part::Dock => part_dock_kind_c(),
            Part::Steer => part_steer_kind_c(),
            Part::Steerpt => part_steerpt_kind_c(),
            Part::Solver => part_solver_kind_c(),
            Part::Bullet => part_bullet_kind_c(),
            Part::Grav => part_grav_kind_c(),
            Part::Gravc => part_gravc_kind_c(),
            Part::Gravs => part_gravs_kind_c(),
            Part::Splm => part_splm_kind_c(),
            Part::Splme => part_splme_kind_c(),
            Part::Splmseg => part_splmseg_kind_c(),
            Part::Gravn => part_gravn_kind_c(),
            Part::Gravp => part_gravp_kind_c(),
            Part::Gravq => part_gravq_kind_c(),
            Part::Jobe => part_jobe_kind_c(),
            Part::Evqt => part_evqt_kind_c(),
            Part::Gravd => part_gravd_kind_c(),
            Part::Viewk => part_viewk_kind_c(),
            Part::Viewkc => part_viewkc_kind_c(),
            Part::Viewf => part_viewf_kind_c(),
            Part::Viewp => part_viewp_kind_c(),
            Part::Shoot => part_shoot_kind_c(),
            Part::Attk => part_attk_kind_c(),
            Part::Livef => part_livef_kind_c(),
            Part::Spec => part_spec_kind_c(),
            Part::Navc => part_navc_kind_c(),
            Part::Jobs => part_jobs_kind_c(),
            Part::Gone => part_gone_kind_c(),
            Part::Body => part_body_kind_c(),
            Part::Bupd => part_bupd_kind_c(),
            Part::Ldc => part_ldc_kind_c(),
            Part::Navt => part_navt_kind_c(),
            Part::Nmesh => part_nmesh_kind_c(),
            Part::Noct => part_noct_kind_c(),
            Part::Agtt => part_agtt_kind_c(),
            Part::Agcb => part_agcb_kind_c(),
            Part::Pbnk => part_pbnk_kind_c(),
            Part::Pend => part_pend_kind_c(),
            Part::Gravb => part_gravb_kind_c(),
            Part::Viewl => part_viewl_kind_c(),
            Part::Ikv => part_ikv_kind_c(),
            Part::Rcnt => part_rcnt_kind_c(),
            Part::Ecos => part_ecos_kind_c(),
            Part::Shpw => part_shpw_kind_c(),
            Part::Trdn => part_trdn_kind_c(),
            Part::Npca => part_npca_kind_c(),
            Part::Jobg => part_jobg_kind_c(),
            Part::Code => part_code_kind_c(),
            Part::Engr => part_engr_kind_c(),
            Part::Shgr => part_shgr_kind_c(),
            Part::Bnds => part_bnds_kind_c(),
            Part::Omgs => part_omgs_kind_c(),
            Part::Resv => part_resv_kind_c(),
            Part::Pcsv => part_pcsv_kind_c(),
            Part::Conn => part_conn_kind_c(),
            Part::Warp => part_warp_kind_c(),
            Part::Ares => part_ares_kind_c(),
            Part::Lstn => part_lstn_kind_c(),
            Part::Undk => part_undk_kind_c(),
            Part::Srcs => part_srcs_kind_c(),
            Part::Fobj => part_fobj_kind_c(),
            Part::Cuei => part_cuei_kind_c(),
            Part::Anis => part_anis_kind_c(),
            Part::Anil => part_anil_kind_c(),
            Part::Zref => part_zref_kind_c(),
            Part::Sref => part_sref_kind_c(),
            Part::Pmod => part_pmod_kind_c(),
            Part::Need => part_need_kind_c(),
            Part::Acct => part_acct_kind_c(),
            Part::Kids => part_kids_kind_c(),
            Part::Door => part_door_kind_c(),
            Part::Dron => part_dron_kind_c(),
            Part::Refp => part_refp_kind_c(),
            Part::Spwn => part_spwn_kind_c(),
            Part::Dkey => part_dkey_kind_c(),
            Part::Defr => part_defr_kind_c(),
            Part::Bclk => part_bclk_kind_c(),
            Part::Hwcf => part_hwcf_kind_c(),
            Part::Turt => part_turt_kind_c(),
            Part::Smov => part_smov_kind_c(),
            Part::Bayf => part_bayf_kind_c(),
            Part::Rrcs => part_rrcs_kind_c(),
            Part::Viewm => part_viewm_kind_c(),
            Part::Adapt => part_adapt_kind_c(),
        }
    }

    /// One record's bytes in the section (the package read's sizes[kind]; 0 for GATE, MODULES and LUA).
    pub fn record_bytes(self) -> usize {
        match self {
            Part::Gate => 0,
            Part::Ids => part_ids_record_c(),
            Part::Wake => part_wake_record_c(),
            Part::Wakevec => part_wakevec_record_c(),
            Part::Mdheap => part_mdheap_record_c(),
            Part::Modules => 0,
            Part::Ctx => part_ctx_record_c(),
            Part::Lua => 0,
            Part::Health => part_health_record_c(),
            Part::Pose => part_pose_record_c(),
            Part::Shield => part_shield_record_c(),
            Part::Nav => part_nav_record_c(),
            Part::Attn => part_attn_record_c(),
            Part::Keys => part_keys_record_c(),
            Part::Path => part_path_record_c(),
            Part::Region => part_region_record_c(),
            Part::Flight => part_flight_record_c(),
            Part::Spline => part_spline_record_c(),
            Part::Agent => part_agent_record_c(),
            Part::Route => part_route_record_c(),
            Part::Param => part_param_record_c(),
            Part::Dock => part_dock_record_c(),
            Part::Steer => part_steer_record_c(),
            Part::Steerpt => part_steerpt_record_c(),
            Part::Solver => part_solver_record_c(),
            Part::Bullet => part_bullet_record_c(),
            Part::Grav => part_grav_record_c(),
            Part::Gravc => part_gravc_record_c(),
            Part::Gravs => part_gravs_record_c(),
            Part::Splm => part_splm_record_c(),
            Part::Splme => part_splme_record_c(),
            Part::Splmseg => part_splmseg_record_c(),
            Part::Gravn => part_gravn_record_c(),
            Part::Gravp => part_gravp_record_c(),
            Part::Gravq => part_gravq_record_c(),
            Part::Jobe => part_jobe_record_c(),
            Part::Evqt => part_evqt_record_c(),
            Part::Gravd => part_gravd_record_c(),
            Part::Viewk => part_viewk_record_c(),
            Part::Viewkc => part_viewkc_record_c(),
            Part::Viewf => part_viewf_record_c(),
            Part::Viewp => part_viewp_record_c(),
            Part::Shoot => part_shoot_record_c(),
            Part::Attk => part_attk_record_c(),
            Part::Livef => part_livef_record_c(),
            Part::Spec => part_spec_record_c(),
            Part::Navc => part_navc_record_c(),
            Part::Jobs => part_jobs_record_c(),
            Part::Gone => part_gone_record_c(),
            Part::Body => part_body_record_c(),
            Part::Bupd => part_bupd_record_c(),
            Part::Ldc => part_ldc_record_c(),
            Part::Navt => part_navt_record_c(),
            Part::Nmesh => part_nmesh_record_c(),
            Part::Noct => part_noct_record_c(),
            Part::Agtt => part_agtt_record_c(),
            Part::Agcb => part_agcb_record_c(),
            Part::Pbnk => part_pbnk_record_c(),
            Part::Pend => part_pend_record_c(),
            Part::Gravb => part_gravb_record_c(),
            Part::Viewl => part_viewl_record_c(),
            Part::Ikv => part_ikv_record_c(),
            Part::Rcnt => part_rcnt_record_c(),
            Part::Ecos => part_ecos_record_c(),
            Part::Shpw => part_shpw_record_c(),
            Part::Trdn => part_trdn_record_c(),
            Part::Npca => part_npca_record_c(),
            Part::Jobg => part_jobg_record_c(),
            Part::Code => part_code_record_c(),
            Part::Engr => part_engr_record_c(),
            Part::Shgr => part_shgr_record_c(),
            Part::Bnds => part_bnds_record_c(),
            Part::Omgs => part_omgs_record_c(),
            Part::Resv => part_resv_record_c(),
            Part::Pcsv => part_pcsv_record_c(),
            Part::Conn => part_conn_record_c(),
            Part::Warp => part_warp_record_c(),
            Part::Ares => part_ares_record_c(),
            Part::Lstn => part_lstn_record_c(),
            Part::Undk => part_undk_record_c(),
            Part::Srcs => part_srcs_record_c(),
            Part::Fobj => part_fobj_record_c(),
            Part::Cuei => part_cuei_record_c(),
            Part::Anis => part_anis_record_c(),
            Part::Anil => part_anil_record_c(),
            Part::Zref => part_zref_record_c(),
            Part::Sref => part_sref_record_c(),
            Part::Pmod => part_pmod_record_c(),
            Part::Need => part_need_record_c(),
            Part::Acct => part_acct_record_c(),
            Part::Kids => part_kids_record_c(),
            Part::Door => part_door_record_c(),
            Part::Dron => part_dron_record_c(),
            Part::Refp => part_refp_record_c(),
            Part::Spwn => part_spwn_record_c(),
            Part::Dkey => part_dkey_record_c(),
            Part::Defr => part_defr_record_c(),
            Part::Bclk => part_bclk_record_c(),
            Part::Hwcf => part_hwcf_record_c(),
            Part::Turt => part_turt_record_c(),
            Part::Smov => part_smov_record_c(),
            Part::Bayf => part_bayf_record_c(),
            Part::Rrcs => part_rrcs_record_c(),
            Part::Viewm => part_viewm_record_c(),
            Part::Adapt => part_adapt_record_c(),
        }
    }
}

/// The GATE record's bytes (sizeof(join_gate_rec)).
pub fn gate_record_bytes() -> usize {
    gate_record_bytes_c()
}

impl TablesOut {
    /// The header's join save SHA-256 and size, flags and version into the tables.
    pub fn header_set(self, save_sha: &[u8], save_bytes: u64, flags: u32, version: u32) {
        assert_eq!(save_sha.len(), 32, "the save's SHA-256");
        tables_header_set_c(self.0, save_sha.as_ptr(), save_bytes, flags, version);
    }

    /// The GATE record copied from a payload of sizeof(join_gate_rec) bytes (memcpy(&t->gate, payload, ..)).
    pub fn gate_set(self, payload: &[u8]) {
        assert_eq!(payload.len(), gate_record_bytes(), "the GATE record's bytes");
        tables_gate_set_c(self.0, payload.as_ptr());
    }

    /// MODULES or LUA: the text block (the tables own it), its bytes and its lines.
    pub fn text_hold(self, part: Part, block: CBlock<u8>, length: usize, lines: u32) {
        match part {
            Part::Modules => hold_modules_text_c(self.0, block.as_ptr(), length, lines),
            Part::Lua => hold_lua_text_c(self.0, block.as_ptr(), length, lines),
            _ => panic!("text_hold: MODULES or LUA only"),
        }
    }

    /// A record section's block (the tables own it) and its count (t-><section> and t->n<section>; the package
    /// read's own branches, CTX for every kind they do not name).
    pub fn hold(self, part: Part, block: CBlock<u8>, count: u32) {
        let block = block.as_ptr();
        match part {
            Part::Gate => {}
            Part::Ids => hold_ids_c(self.0, block, count),
            Part::Wake => hold_wake_c(self.0, block, count),
            Part::Wakevec => hold_wakevec_c(self.0, block, count),
            Part::Mdheap => hold_mdheap_c(self.0, block, count),
            Part::Modules => {}
            Part::Ctx => hold_ctx_c(self.0, block, count),
            Part::Lua => {}
            Part::Health => hold_health_c(self.0, block, count),
            Part::Pose => hold_pose_c(self.0, block, count),
            Part::Shield => hold_shield_c(self.0, block, count),
            Part::Nav => hold_nav_c(self.0, block, count),
            Part::Attn => hold_attn_c(self.0, block, count),
            Part::Keys => hold_keys_c(self.0, block, count),
            Part::Path => hold_path_c(self.0, block, count),
            Part::Region => hold_region_c(self.0, block, count),
            Part::Flight => hold_flight_c(self.0, block, count),
            Part::Spline => hold_spline_c(self.0, block, count),
            Part::Agent => hold_agent_c(self.0, block, count),
            Part::Route => hold_route_c(self.0, block, count),
            Part::Param => hold_param_c(self.0, block, count),
            Part::Dock => hold_dock_c(self.0, block, count),
            Part::Steer => hold_steer_c(self.0, block, count),
            Part::Steerpt => hold_steerpt_c(self.0, block, count),
            Part::Solver => hold_solver_c(self.0, block, count),
            Part::Bullet => hold_bullet_c(self.0, block, count),
            Part::Grav => hold_grav_c(self.0, block, count),
            Part::Gravc => hold_gravc_c(self.0, block, count),
            Part::Gravs => hold_gravs_c(self.0, block, count),
            Part::Splm => hold_splm_c(self.0, block, count),
            Part::Splme => hold_splme_c(self.0, block, count),
            Part::Splmseg => hold_splmseg_c(self.0, block, count),
            Part::Gravn => hold_gravn_c(self.0, block, count),
            Part::Gravp => hold_gravp_c(self.0, block, count),
            Part::Gravq => hold_gravq_c(self.0, block, count),
            Part::Jobe => hold_jobe_c(self.0, block, count),
            Part::Evqt => hold_evqt_c(self.0, block, count),
            Part::Gravd => hold_gravd_c(self.0, block, count),
            Part::Viewk => hold_viewk_c(self.0, block, count),
            Part::Viewkc => hold_viewkc_c(self.0, block, count),
            Part::Viewf => hold_viewf_c(self.0, block, count),
            Part::Viewp => hold_viewp_c(self.0, block, count),
            Part::Shoot => hold_shoot_c(self.0, block, count),
            Part::Attk => hold_attk_c(self.0, block, count),
            Part::Livef => hold_livef_c(self.0, block, count),
            Part::Spec => hold_spec_c(self.0, block, count),
            Part::Navc => hold_navc_c(self.0, block, count),
            Part::Jobs => hold_jobs_c(self.0, block, count),
            Part::Gone => hold_gone_c(self.0, block, count),
            Part::Body => hold_body_c(self.0, block, count),
            Part::Bupd => hold_bupd_c(self.0, block, count),
            Part::Ldc => hold_ldc_c(self.0, block, count),
            Part::Navt => hold_navt_c(self.0, block, count),
            Part::Nmesh => hold_nmesh_c(self.0, block, count),
            Part::Noct => hold_noct_c(self.0, block, count),
            Part::Agtt => hold_agtt_c(self.0, block, count),
            Part::Agcb => hold_agcb_c(self.0, block, count),
            Part::Pbnk => hold_pbnk_c(self.0, block, count),
            Part::Pend => hold_pend_c(self.0, block, count),
            Part::Gravb => hold_gravb_c(self.0, block, count),
            Part::Viewl => hold_viewl_c(self.0, block, count),
            Part::Ikv => hold_ikv_c(self.0, block, count),
            Part::Rcnt => hold_rcnt_c(self.0, block, count),
            Part::Ecos => hold_ecos_c(self.0, block, count),
            Part::Shpw => hold_shpw_c(self.0, block, count),
            Part::Trdn => hold_trdn_c(self.0, block, count),
            Part::Npca => hold_npca_c(self.0, block, count),
            Part::Jobg => hold_jobg_c(self.0, block, count),
            Part::Code => hold_code_c(self.0, block, count),
            Part::Engr => hold_engr_c(self.0, block, count),
            Part::Shgr => hold_shgr_c(self.0, block, count),
            Part::Bnds => hold_bnds_c(self.0, block, count),
            Part::Omgs => hold_omgs_c(self.0, block, count),
            Part::Resv => hold_resv_c(self.0, block, count),
            Part::Pcsv => hold_pcsv_c(self.0, block, count),
            Part::Conn => hold_conn_c(self.0, block, count),
            Part::Warp => hold_warp_c(self.0, block, count),
            Part::Ares => hold_ares_c(self.0, block, count),
            Part::Lstn => hold_lstn_c(self.0, block, count),
            Part::Undk => hold_undk_c(self.0, block, count),
            Part::Srcs => hold_srcs_c(self.0, block, count),
            Part::Fobj => hold_fobj_c(self.0, block, count),
            Part::Cuei => hold_cuei_c(self.0, block, count),
            Part::Anis => hold_anis_c(self.0, block, count),
            Part::Anil => hold_anil_c(self.0, block, count),
            Part::Zref => hold_zref_c(self.0, block, count),
            Part::Sref => hold_sref_c(self.0, block, count),
            Part::Pmod => hold_pmod_c(self.0, block, count),
            Part::Need => hold_need_c(self.0, block, count),
            Part::Acct => hold_acct_c(self.0, block, count),
            Part::Kids => hold_kids_c(self.0, block, count),
            Part::Door => hold_door_c(self.0, block, count),
            Part::Dron => hold_dron_c(self.0, block, count),
            Part::Refp => hold_refp_c(self.0, block, count),
            Part::Spwn => hold_spwn_c(self.0, block, count),
            Part::Dkey => hold_dkey_c(self.0, block, count),
            Part::Defr => hold_defr_c(self.0, block, count),
            Part::Bclk => hold_bclk_c(self.0, block, count),
            Part::Hwcf => hold_hwcf_c(self.0, block, count),
            Part::Turt => hold_turt_c(self.0, block, count),
            Part::Smov => hold_smov_c(self.0, block, count),
            Part::Bayf => hold_bayf_c(self.0, block, count),
            Part::Rrcs => hold_rrcs_c(self.0, block, count),
            Part::Viewm => hold_viewm_c(self.0, block, count),
            Part::Adapt => hold_adapt_c(self.0, block, count),
        }
    }
}

/// A record table the shape checks read: `name` the TablesOut method (C's t-><table> and t->n<table> by `import`).
macro_rules! record_tables {
    ($($(#[doc = $doc:literal])* $name:ident: $record:ty = $import:ident;)*) => {
        impl TablesOut {
            $(
                $(#[doc = $doc])*
                pub fn $name(self) -> &'static [$record] {
                    let mut count = 0;
                    let records = $import(self.0, &mut count);
                    slice(records, count as usize)
                }
            )*
        }
    };
}

record_tables! {
    /// The HEALTH records (t->health, t->nhealth).
    health_records: HealthRecord = records_health_c;
    /// The POSE records (t->pose, t->npose).
    pose_records: PoseRecord = records_pose_c;
    /// The SHIELD records (t->shield, t->nshield).
    shield_records: ShieldRecord = records_shield_c;
    /// The NAV records (t->nav, t->nnav).
    nav_records: NavRecord = records_nav_c;
    /// The ATTN records (t->attn, t->nattn).
    attn_records: AttnRecord = records_attn_c;
    /// The KEYS records (t->keys, t->nkeys).
    keys_records: KeyRecord = records_keys_c;
    /// The REGION records (t->region, t->nregion).
    region_records: RegionRecord = records_region_c;
    /// The FLIGHT records (t->flight, t->nflight).
    flight_records: FlightRecord = records_flight_c;
    /// The DOCK records (t->dock, t->ndock).
    dock_records: DockRecord = records_dock_c;
    /// The AGENT records (t->agent, t->nagent).
    agent_records: AgentRecord = records_agent_c;
    /// The VIEWF records (t->viewf, t->nviewf).
    viewf_records: ViewfRecord = records_viewf_c;
    /// The VIEWP records (t->viewp, t->nviewp).
    viewp_records: ViewpRecord = records_viewp_c;
    /// The SHOOT records (t->shoot, t->nshoot).
    shoot_records: ShootRecord = records_shoot_c;
    /// The ATTK records (t->attk, t->nattk).
    attk_records: AttkRecord = records_attk_c;
    /// The LIVEF records (t->livef, t->nlivef).
    livef_records: LivefRecord = records_livef_c;
    /// The SPEC records (t->spec, t->nspec).
    spec_records: SpecRecord = records_spec_c;
    /// The NAVC records (t->navc, t->nnavc).
    navc_records: NavcRecord = records_navc_c;
    /// The JOBS records (t->jobs, t->njobs).
    jobs_records: JobsRecord = records_jobs_c;
    /// The GONE records (t->gone, t->ngone).
    gone_records: GoneRecord = records_gone_c;
    /// The BODY records (t->body, t->nbody).
    body_records: BodyRecord = records_body_c;
    /// The BUPD records (t->bupd, t->nbupd).
    bupd_records: BupdRecord = records_bupd_c;
    /// The LDC records (t->ldc, t->nldc).
    ldc_records: LdcRecord = records_ldc_c;
    /// The NAVT records (t->navt, t->nnavt).
    navt_records: NavtRecord = records_navt_c;
    /// The NMESH records (t->nmesh, t->nnmesh).
    nmesh_records: NmeshRecord = records_nmesh_c;
    /// The AGTT records (t->agtt, t->nagtt).
    agtt_records: AgttRecord = records_agtt_c;
    /// The AGCB records (t->agcb, t->nagcb).
    agcb_records: AgcbRecord = records_agcb_c;
    /// The PBNK records (t->pbnk, t->npbnk).
    pbnk_records: PbnkRecord = records_pbnk_c;
    /// The PEND records (t->pend, t->npend).
    pend_records: PendRecord = records_pend_c;
    /// The GRAVB records (t->gravb, t->ngravb).
    gravb_records: GravbRecord = records_gravb_c;
    /// The VIEWL records (t->viewl, t->nviewl).
    viewl_records: ViewlRecord = records_viewl_c;
    /// The IKV records (t->ikv, t->nikv).
    ikv_records: IkvRecord = records_ikv_c;
    /// The RCNT records (t->rcnt, t->nrcnt).
    rcnt_records: RcntRecord = records_rcnt_c;
    /// The ECOS records (t->ecos, t->necos).
    ecos_records: EcosRecord = records_ecos_c;
    /// The SHPW records (t->shpw, t->nshpw).
    shpw_records: ShpwRecord = records_shpw_c;
    /// The TRDN records (t->trdn, t->ntrdn).
    trdn_records: TrdnRecord = records_trdn_c;
    /// The NPCA records (t->npca, t->nnpca).
    npca_records: NpcaRecord = records_npca_c;
    /// The JOBG records (t->jobg, t->njobg).
    jobg_records: JobgRecord = records_jobg_c;
    /// The CODE records (t->code, t->ncode).
    code_records: CodeRecord = records_code_c;
    /// The ENGR records (t->engr, t->nengr).
    engr_records: EngrRecord = records_engr_c;
    /// The SHGR records (t->shgr, t->nshgr).
    shgr_records: ShgrRecord = records_shgr_c;
    /// The BNDS records (t->bnds, t->nbnds).
    bnds_records: BndsRecord = records_bnds_c;
    /// The OMGS records (t->omgs, t->nomgs).
    omgs_records: OmgsRecord = records_omgs_c;
    /// The RESV records (t->resv, t->nresv).
    resv_records: ResvRecord = records_resv_c;
    /// The CONN records (t->conn, t->nconn).
    conn_records: ConnRecord = records_conn_c;
    /// The WARP records (t->warp, t->nwarp).
    warp_records: WarpRecord = records_warp_c;
    /// The ARES records (t->ares, t->nares).
    ares_records: AresRecord = records_ares_c;
    /// The LSTN records (t->lstn, t->nlstn).
    lstn_records: LstnRecord = records_lstn_c;
    /// The UNDK records (t->undk, t->nundk).
    undk_records: UndkRecord = records_undk_c;
    /// The SRCS records (t->srcs, t->nsrcs).
    srcs_records: SrcsRecord = records_srcs_c;
    /// The CUEI records (t->cuei, t->ncuei).
    cuei_records: CueiRecord = records_cuei_c;
    /// The ANIL records (t->anil, t->nanil).
    anil_records: AnilRecord = records_anil_c;
    /// The BCLK records (t->bclk, t->nbclk).
    bclk_records: BclkRecord = records_bclk_c;
    /// The TURT records (t->turt, t->nturt).
    turt_records: TurtRecord = records_turt_c;
    /// The SMOV records (t->smov, t->nsmov).
    smov_records: SmovRecord = records_smov_c;
    /// The BAYF records (t->bayf, t->nbayf).
    bayf_records: BayfRecord = records_bayf_c;
    /// The VIEWM records (t->viewm, t->nviewm; optional).
    viewm_records: ViewmRecord = records_viewm_c;
    /// The ADAPT records (t->adapt, t->nadapt; optional).
    adapt_records: AdaptRecord = records_adapt_c;
    /// The DEFR records (t->defr, t->ndefr).
    defr_records: DefrRecord = records_defr_c;
    /// The DKEY records (t->dkey, t->ndkey).
    dkey_records: DkeyRecord = records_dkey_c;
    /// The SPWN records (t->spwn, t->nspwn).
    spwn_records: SpwnRecord = records_spwn_c;
    /// The REFP records (t->refp, t->nrefp).
    refp_records: RefpRecord = records_refp_c;
    /// The DRON records (t->dron, t->ndron).
    dron_records: DronRecord = records_dron_c;
    /// The DOOR records (t->door, t->ndoor).
    door_records: DoorRecord = records_door_c;
    /// The KIDS records (t->kids, t->nkids).
    kids_records: KidsRecord = records_kids_c;
    /// The ACCT records (t->acct, t->nacct).
    acct_records: AcctRecord = records_acct_c;
    /// The NEED records (t->need, t->nneed).
    need_records: NeedRecord = records_need_c;
    /// The PMOD records (t->pmod, t->npmod).
    pmod_records: PmodRecord = records_pmod_c;
    /// The SREF records (t->sref, t->nsref).
    sref_records: SrefRecord = records_sref_c;
    /// The ZREF records (t->zref, t->nzref).
    zref_records: ZrefRecord = records_zref_c;
    /// The ANIS records (t->anis, t->nanis).
    anis_records: AnisRecord = records_anis_c;
    /// The FOBJ records (t->fobj, t->nfobj).
    fobj_records: FobjRecord = records_fobj_c;
}

/// A structure check the joiner's read keeps in C (session/join/join_world, admit): the package's tables whole.
#[derive(Clone, Copy)]
pub enum KeptShape {
    /// PATH (join_path_shape).
    Path,
    /// FLIGHT with exactly the SPLINE records each names (join_flight_shape).
    Flight,
    /// AGENT one record per FLIGHT record (join_agent_shape).
    Agent,
    /// ROUTE one head per AGENT record with its points (join_route_shape).
    Route,
    /// PARAM one record per AGENT record (join_param_shape).
    Param,
    /// DOCK of a dock or undock controller (join_dock_shape).
    Dock,
    /// STEER and STEERPT (join_steer_shape).
    Steer,
    /// SOLVER (join_solver_shape).
    Solver,
    /// BULLET (join_bullet_shape).
    Bullet,
    /// GRAV, GRAVC and GRAVS (join_grav_shape).
    Grav,
    /// SPLM, SPLME and SPLMSEG (join_splm_shape).
    Splm,
    /// GRAVN (join_gravn_shape).
    Gravn,
    /// GRAVP (join_gravp_shape).
    Gravp,
    /// GRAVQ (join_gravq_shape).
    Gravq,
    /// JOBE (join_jobe_shape).
    Jobe,
    /// EVQT (join_evqt_shape).
    Evqt,
    /// GRAVD (join_gravd_shape).
    Gravd,
    /// VIEWK and VIEWKC (join_viewk_shape).
    Viewk,
    /// NOCT (join_noct_shape).
    Noct,
    /// PCSV by SOLVER's check (join_solver_shape).
    Pcsv,
    /// HWCF (join_hwcf_shape).
    Hwcf,
}

impl TablesOut {
    /// Whether `shape`'s kept check holds over the tables.
    pub fn kept_shape(self, shape: KeptShape) -> bool {
        let ok = match shape {
            KeptShape::Path => shape_path_c(self.0),
            KeptShape::Flight => shape_flight_c(self.0),
            KeptShape::Agent => shape_agent_c(self.0),
            KeptShape::Route => shape_route_c(self.0),
            KeptShape::Param => shape_param_c(self.0),
            KeptShape::Dock => shape_dock_c(self.0),
            KeptShape::Steer => shape_steer_c(self.0),
            KeptShape::Solver => shape_solver_c(self.0),
            KeptShape::Bullet => shape_bullet_c(self.0),
            KeptShape::Grav => shape_grav_c(self.0),
            KeptShape::Splm => shape_splm_c(self.0),
            KeptShape::Gravn => shape_gravn_c(self.0),
            KeptShape::Gravp => shape_gravp_c(self.0),
            KeptShape::Gravq => shape_gravq_c(self.0),
            KeptShape::Jobe => shape_jobe_c(self.0),
            KeptShape::Evqt => shape_evqt_c(self.0),
            KeptShape::Gravd => shape_gravd_c(self.0),
            KeptShape::Viewk => shape_viewk_c(self.0),
            KeptShape::Noct => shape_noct_c(self.0),
            KeptShape::Pcsv => shape_pcsv_c(self.0),
            KeptShape::Hwcf => shape_hwcf_c(self.0),
        };
        ok != 0
    }

    /// The NOCT records' count (t->nnoct).
    pub fn noct_count(self) -> u32 {
        tables_nnoct_c(self.0)
    }

    /// LSTN record `i - 1` against record `i` in session/join/join_world's order (join_lstn_cmp: below 0 before).
    pub fn lstn_order(self, i: usize) -> i32 {
        lstn_order_c(self.0, i as u32)
    }

    /// FOBJ record `i - 1` against record `i` in session/join/join_world's order (join_fobj_cmp: below 0 before).
    pub fn fobj_order(self, i: usize) -> i32 {
        fobj_order_c(self.0, i as u32)
    }
}

/// BCLK_ENTRIES: the slots of the gate's body clock (determinism/random/move_rng).
pub fn bclk_entries() -> u32 {
    bclk_entries_c()
}

/// join_package_parse for C: `size` bytes at `data` read into `t`; `why` the reason (NULL `t` or `why` end the
/// process: C writes through them).
fn package_parse_c(data: *const u8, size: usize, t: *mut JoinTables, why: *mut *const c_char) -> c_int {
    assert!(!t.is_null() && !why.is_null(), "join_package_parse: tables and why");
    let mut reason = CText::NULL;
    let ok = packages_read::parse(slice(data, size), TablesOut(t), &mut reason);
    put(why, reason.as_ptr());
    flag(ok)
}

/// join_package_parse_own for C: the same for a package another PC of this game made (packages_read::parse_own).
fn package_parse_own_c(data: *const u8, size: usize, t: *mut JoinTables, why: *mut *const c_char) -> c_int {
    assert!(!t.is_null() && !why.is_null(), "join_package_parse_own: tables and why");
    let mut reason = CText::NULL;
    let ok = packages_read::parse_own(slice(data, size), TablesOut(t), &mut reason);
    put(why, reason.as_ptr());
    flag(ok)
}

/// The sections a package of this build holds (JOIN_SECTIONS(JOIN_PACKAGE_VERSION)).
pub fn sections_count() -> u32 {
    sections_count_c()
}

impl Tables {
    /// One section's kind, count, bytes and payload.
    pub fn section(self, part: Part) -> SectionView<'static> {
        let (mut kind, mut count, mut bytes) = (0u32, 0u32, 0u64);
        let at = match part {
            Part::Gate => section_gate_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Ids => section_ids_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Wake => section_wake_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Wakevec => section_wakevec_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Mdheap => section_mdheap_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Modules => section_modules_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Ctx => section_ctx_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Lua => section_lua_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Health => section_health_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Pose => section_pose_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Shield => section_shield_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Nav => section_nav_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Attn => section_attn_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Keys => section_keys_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Path => section_path_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Region => section_region_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Flight => section_flight_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Spline => section_spline_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Agent => section_agent_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Route => section_route_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Param => section_param_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Dock => section_dock_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Steer => section_steer_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Steerpt => section_steerpt_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Solver => section_solver_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Bullet => section_bullet_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Grav => section_grav_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Gravc => section_gravc_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Gravs => section_gravs_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Splm => section_splm_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Splme => section_splme_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Splmseg => section_splmseg_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Gravn => section_gravn_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Gravp => section_gravp_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Gravq => section_gravq_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Jobe => section_jobe_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Evqt => section_evqt_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Gravd => section_gravd_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Viewk => section_viewk_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Viewkc => section_viewkc_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Viewf => section_viewf_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Viewp => section_viewp_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Shoot => section_shoot_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Attk => section_attk_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Livef => section_livef_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Spec => section_spec_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Navc => section_navc_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Jobs => section_jobs_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Gone => section_gone_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Body => section_body_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Bupd => section_bupd_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Ldc => section_ldc_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Navt => section_navt_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Nmesh => section_nmesh_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Noct => section_noct_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Agtt => section_agtt_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Agcb => section_agcb_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Pbnk => section_pbnk_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Pend => section_pend_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Gravb => section_gravb_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Viewl => section_viewl_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Ikv => section_ikv_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Rcnt => section_rcnt_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Ecos => section_ecos_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Shpw => section_shpw_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Trdn => section_trdn_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Npca => section_npca_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Jobg => section_jobg_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Code => section_code_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Engr => section_engr_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Shgr => section_shgr_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Bnds => section_bnds_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Omgs => section_omgs_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Resv => section_resv_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Pcsv => section_pcsv_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Conn => section_conn_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Warp => section_warp_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Ares => section_ares_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Lstn => section_lstn_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Undk => section_undk_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Srcs => section_srcs_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Fobj => section_fobj_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Cuei => section_cuei_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Anis => section_anis_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Anil => section_anil_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Zref => section_zref_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Sref => section_sref_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Pmod => section_pmod_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Need => section_need_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Acct => section_acct_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Kids => section_kids_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Door => section_door_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Dron => section_dron_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Refp => section_refp_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Spwn => section_spwn_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Dkey => section_dkey_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Defr => section_defr_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Bclk => section_bclk_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Hwcf => section_hwcf_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Turt => section_turt_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Smov => section_smov_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Bayf => section_bayf_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Rrcs => section_rrcs_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Viewm => section_viewm_c(self.0, &mut kind, &mut count, &mut bytes),
            Part::Adapt => section_adapt_c(self.0, &mut kind, &mut count, &mut bytes),
        };
        SectionView { kind, count, bytes, payload: slice(at, bytes as usize) }
    }

    /// The GATE record's real time at T, as its bits (t->gate.real).
    pub fn real_bits(self) -> u64 {
        tables_real_c(self.0)
    }

    /// The join save's gzip SHA-256 (t->save_sha).
    pub fn save_sha(self) -> &'static [u8] {
        slice(tables_save_sha_c(self.0), 32)
    }

    /// The join save's gzip size (t->save_bytes).
    pub fn save_bytes(self) -> u64 {
        tables_save_bytes_c(self.0)
    }

    /// The saver's slot (t->gate.slot).
    pub fn slot(self) -> u32 {
        tables_slot_c(self.0)
    }

    /// The package's flags (t->flags).
    pub fn flags(self) -> u32 {
        tables_flags_c(self.0)
    }

    /// The first ROUTE head's flags (t->route[0].flags); None without ROUTE records (t->nroute 0).
    pub fn route_head_flags(self) -> Option<u32> {
        (tables_nroute_c(self.0) != 0).then(|| tables_route_head_flags_c(self.0))
    }

    /// The AGCB records' count (t->nagcb).
    pub fn agcb_count(self) -> u32 {
        tables_agcb_count_c(self.0)
    }
}

impl TablesOut {
    /// The same tables to read.
    pub fn reader(self) -> Tables {
        Tables(self.0.cast_const())
    }

    /// The GATE record's portable digest (t->gate.portable, 16 bytes).
    pub fn portable_room(self) -> &'static mut [u8; PORTABLE_BYTES] {
        slice_mut(tables_portable_out_c(self.0), PORTABLE_BYTES)
            .try_into()
            .expect("t->gate.portable: 16 bytes")
    }
}

/// The package's buffer as C hands it over (C's join_buf: data, size, cap and failed; the caller frees data).
#[derive(Clone, Copy)]
pub struct PackageBuf(*mut JoinBuf);

impl PackageBuf {
    /// Whether the heap refused it once (b->failed).
    pub fn failed(self) -> bool {
        is(buf_failed_c(self.0))
    }

    /// The bytes written (b->size).
    pub fn size(self) -> usize {
        buf_size_c(self.0)
    }

    /// The room (b->cap).
    pub fn room(self) -> usize {
        buf_room_c(self.0)
    }

    /// The room grown to `next` bytes (C's realloc of b->data; b->cap); false when the heap refused (nothing changed).
    pub fn grow(self, next: usize) -> bool {
        is(buf_grow_c(self.0, next))
    }

    /// Failed for good (b->failed = 1).
    pub fn fail(self) {
        buf_fail_c(self.0);
    }

    /// `bytes` copied after the bytes written (the room holds them: C's memcpy; b->size += n).
    pub fn append(self, bytes: &[u8]) {
        let size = self.size();
        if !bytes.is_empty() {
            slice_mut(buf_data_c(self.0), self.room())[size..size + bytes.len()].copy_from_slice(bytes);
        }
        buf_size_set_c(self.0, size + bytes.len());
    }

    /// The bytes written.
    pub fn data(self) -> &'static [u8] {
        slice(buf_data_c(self.0), self.size())
    }
}

/// The engine's pointers as C hands them over (C's const join_engine *; tests build their own).
#[derive(Clone, Copy)]
pub struct Engine(*const JoinEngine);

impl Engine {
    /// AIScriptContext's vtable (e->ctx_vtable).
    pub fn ctx_vtable(self) -> usize {
        engine_ctx_vtable_c(self.0)
    }

    /// MD cue's vtable (e->cue_vtable).
    pub fn cue_vtable(self) -> usize {
        engine_cue_vtable_c(self.0)
    }

    /// The address of the context list's head pointer (e->ctx_head).
    pub fn ctx_head(self) -> usize {
        engine_ctx_head_c(self.0)
    }

    /// The address of the context list's tail pointer (e->ctx_tail).
    pub fn ctx_tail(self) -> usize {
        engine_ctx_tail_c(self.0)
    }
}

/// WORLD_KEY_NONE (world_identity.h): no key class (a context without an owner).
pub const KEY_NONE: u32 = 2;
/// JOIN_MAX_RECORDS: our bound on any table's records.
pub const MAX_RECORDS: u32 = 4_000_000;

/// The refusal note (C's join_fault) written anew by `body`, as join_note's vsnprintf over the whole buffer; false
/// (join_note's 0, which C's callers return).
pub fn note(body: impl FnOnce(&mut Row<'_>)) -> bool {
    let mut row = Row::begin_c(fault_c(), fault_bytes_c());
    body(&mut row);
    false
}

/// The portable key of a runtime ID and its class (C's join_key: world_identity_key unless a test set another).
pub fn owner_key(runtime: u64, klass: &mut u32) -> u64 {
    join_key_c(runtime, klass)
}

/// The script key of a context (C's join_script: ai_script's unless a test set another; 0 unreadable).
pub fn script_key(ctx: usize) -> u64 {
    join_script_c(ctx)
}

/// A vector's `bytes` of items at `begin` read into `items` by the join's reader.
pub fn vector_items_read(begin: usize, items: CBlock<usize>, bytes: u32) -> bool {
    items_read_c(begin, items.as_ptr(), bytes) != 0
}

/// determinism/scripts/md/cue_name.h's path of the static cue `s` (cue_path_with over the join's reader), with
/// `text` its path text; its key, or None with the refusal note holding cue_path_text's why.
pub fn cue_path(vtable: usize, s: usize, text: Option<&mut [u8]>) -> Option<u64> {
    let mut key: u64 = 0;
    let found = match text {
        Some(text) => cue_path_c(vtable, s, text.as_mut_ptr().cast::<c_char>(), text.len(), &mut key),
        None => cue_path_c(vtable, s, core::ptr::null_mut(), 0, &mut key),
    };
    (found != 0).then_some(key)
}

/// A package's tables C hands over to be written (C's join_tables *).
#[derive(Clone, Copy)]
pub struct TablesOut(*mut JoinTables);

impl TablesOut {
    /// The MODULES section freed and emptied (free(t->modules); modules NULL; modules_len 0; nmodules 0).
    pub fn modules_clear(self) {
        tables_modules_clear_c(self.0);
    }

    /// ++t->nmodules.
    pub fn modules_count_bump(self) {
        tables_modules_bump_c(self.0);
    }

    /// The section's text: t->modules = the block (C frees it; None: NULL), t->modules_len = `length`.
    pub fn modules_set(self, data: Option<CBlock<u8>>, length: usize) {
        let data = data.map_or(core::ptr::null_mut(), CBlock::as_ptr);
        tables_modules_set_c(self.0, data.cast::<c_char>(), length);
    }

    /// t->gate.unsupported = `bad`.
    pub fn unsupported_set(self, bad: u32) {
        tables_unsupported_set_c(self.0, bad);
    }

    /// The CUEI records (t->ncuei).
    pub fn cuei_count(self) -> u32 {
        tables_ncuei_c(self.0)
    }

    /// t->ncuei = `count`.
    pub fn cuei_count_set(self, count: u32) {
        tables_ncuei_set_c(self.0, count);
    }

    /// Room for one more CUEI record (state.h's join_grow on t->cuei, t->ncuei and the caller's `cap`: doubling
    /// from 256 by realloc, at most JOIN_MAX_RECORDS): false when it cannot grow (the block unchanged).
    pub fn cuei_grow(self, cap: &mut u32) -> bool {
        tables_cuei_grow_c(self.0, cap) != 0
    }

    /// t->cuei[i] = `record` (inside the block the capture grew).
    pub fn cuei_put(self, i: u32, record: CueiRecord) {
        slice_mut(tables_cuei_c(self.0), i as usize + 1)[i as usize] = record;
    }

    /// `body` over t's t->ncuei CUEI records.
    pub fn cuei_with<R>(self, body: impl FnOnce(&mut [CueiRecord]) -> R) -> R {
        body(slice_mut(tables_cuei_c(self.0), tables_ncuei_c(self.0) as usize))
    }
}

/// Whether the audited module `name` is armed (C's flag in join_audit's table; an unknown name ends the process).
pub fn module_armed(name: &str) -> bool {
    let armed = match name {
        "world_identities" => armed_world_identities_c(),
        "created_identities" => armed_created_identities_c(),
        "portable_created" => armed_portable_created_c(),
        "runtime_ids" => armed_runtime_ids_c(),
        "ai_wait_rng" => armed_ai_wait_rng_c(),
        "md_resume_rng" => armed_md_resume_rng_c(),
        "ai_schedule" => armed_ai_schedule_c(),
        "boot_hold" => armed_boot_hold_c(),
        "md_timed_rng" => armed_md_timed_rng_c(),
        "script_rng" => armed_script_rng_c(),
        "find_order" => armed_find_order_c(),
        "region_rng" => armed_region_rng_c(),
        "spawn_rng" => armed_spawn_rng_c(),
        "gravidar_deadlines" => armed_gravidar_deadlines_c(),
        "speech_time" => armed_speech_time_c(),
        "event_order" => armed_event_order_c(),
        "event_rng" => armed_event_rng_c(),
        "attention" => armed_attention_c(),
        "nav" => armed_nav_c(),
        "nav_cadence" => armed_nav_cadence_c(),
        "nav_player" => armed_nav_player_c(),
        "nav_octree" => armed_nav_octree_c(),
        "nav_mesh" => armed_nav_mesh_c(),
        "mass_traffic" => armed_mass_traffic_c(),
        "character_play" => armed_character_play_c(),
        "region_camera" => armed_region_camera_c(),
        "view_points" => armed_view_points_c(),
        "travel" => armed_travel_c(),
        "path_parallel" => armed_path_parallel_c(),
        "travel_snapshot" => armed_travel_snapshot_c(),
        "path_determinism" => armed_path_determinism_c(),
        "pilot" => armed_pilot_c(),
        "bullet_cadence" => armed_bullet_cadence_c(),
        "speak_timer" => armed_speak_timer_c(),
        "render_rng" => armed_render_rng_c(),
        "weapon_fire" => armed_weapon_fire_c(),
        "engine_rng" => armed_engine_rng_c(),
        "build_rng" => armed_build_rng_c(),
        "ship_sound" => armed_ship_sound_c(),
        "player_timer" => armed_player_timer_c(),
        "hazard_check" => armed_hazard_check_c(),
        "warp_rng" => armed_warp_rng_c(),
        "tempzone_order" => armed_tempzone_order_c(),
        "gravidar_wide" => armed_gravidar_wide_c(),
        "ui_lazy" => armed_ui_lazy_c(),
        "portable_math" => armed_portable_math_c(),
        "exact_reciprocal" => armed_exact_reciprocal_c(),
        "fp_env" => armed_fp_env_c(),
        "decimal" => armed_decimal_c(),
        "path_budget" => armed_path_budget_c(),
        "path_transforms" => armed_path_transforms_c(),
        "body_pose" => armed_body_pose_c(),
        "loadout_order" => armed_loadout_order_c(),
        "order_canon" => armed_order_canon_c(),
        "pick_order" => armed_pick_order_c(),
        "macro_arena" => armed_macro_arena_c(),
        "economy_load" => armed_economy_load_c(),
        "physics_trace" => armed_physics_trace_c(),
        "shape_order" => armed_shape_order_c(),
        "radar" => armed_radar_c(),
        "gravidar" => armed_gravidar_c(),
        "interrupt" => armed_interrupt_c(),
        "ai" => armed_ai_c(),
        "agent" => armed_agent_c(),
        "ship" => armed_ship_c(),
        "weapon" => armed_weapon_c(),
        "params" => armed_params_c(),
        "velocity" => armed_velocity_c(),
        "shape" => armed_shape_c(),
        "bullet" => armed_bullet_c(),
        "death" => armed_death_c(),
        "flight" => armed_flight_c(),
        "spline" => armed_spline_c(),
        _ => unreachable!("join_audit: no module {name}"),
    };
    armed != 0
}

/// Whether runtime_ids sets the IDs (rid_mode == RID_SET: its status is serialized then).
pub fn runtime_ids_set() -> bool {
    rid_set_c() != 0
}

/// The next node of an X4 event-queue tree in order (join_world/events.h's join_evq_next; NULL: none).
pub fn event_next(node: Address) -> Address {
    evq_next_c(node)
}

/// The package's CUEI records (join_rx.t.ncuei).
pub fn rx_cuei_count() -> u32 {
    rx_ncuei_c()
}

/// CUEI record `i`'s ordinal (join_rx.t.cuei[i].ordinal).
pub fn rx_cuei_ordinal(i: u32) -> u32 {
    rx_cuei_ordinal_c(i)
}

/// CUEI record `i`'s runtime ID (join_rx.t.cuei[i].runtime).
pub fn rx_cuei_runtime(i: u32) -> u64 {
    rx_cuei_runtime_c(i)
}

impl Engine {
    /// AIDirector (e->director).
    pub fn director(self) -> Address {
        engine_director_c(self.0)
    }

    /// The MD scheduler (e->scheduler).
    pub fn scheduler(self) -> Address {
        engine_scheduler_c(self.0)
    }

    /// The MD sequence counter's address (e->md_seq).
    pub fn md_sequence(self) -> Address {
        engine_md_seq_c(self.0)
    }

    /// X4's wake-tree erase of `node` from the tree at `header` (e->erase; its out pointer unused, as C's).
    pub fn tree_erase(self, header: usize, node: usize) {
        engine_erase_c(self.0, header, node);
    }

    /// X4's wake-tree insert of `ctx` due at `due` into the tree at `header` (e->insert): the new node.
    pub fn tree_insert(self, header: usize, due: f64, ctx: usize) -> usize {
        engine_insert_c(self.0, header, due, ctx)
    }
}

/// JOIN_WHY_CAPTURE (records.h): a refusal while reading X4's state.
pub const WHY_CAPTURE: u32 = 5;
/// JOIN_WHY_MISMATCH: the joiner's state differs from the session's.
pub const WHY_MISMATCH: u32 = 10;
/// JOIN_ROW_SIDE (state.h): the unpaired sample rows per kind (md, ctx) and side (session, joiner).
pub const ROW_SIDE: u32 = 4;

/// One of the admission's counters in join_rx (state.h), in the order of rx_count_at_c's table.
#[derive(Clone, Copy)]
pub enum Count {
    /// join_rx.ctx_missing: session contexts the joiner lacks.
    CtxMissing,
    /// join_rx.ctx_extra: joiner contexts the session lacks.
    CtxExtra,
    /// join_rx.ctx_ambiguous: joiner contexts with an equal neighbour key.
    CtxAmbiguous,
    /// join_rx.wake_applied: timed wakes put into the tree.
    WakeApplied,
    /// join_rx.wake_missing: timed wakes without a context.
    WakeMissing,
    /// join_rx.wake_erased: the joiner's own timed wakes taken out.
    WakeErased,
    /// join_rx.vec_applied: wake-vector entries put in place.
    VecApplied,
    /// join_rx.vec_missing: wake-vector entries without a context or a slot.
    VecMissing,
    /// join_rx.mask_cleared: wake masks cleared.
    MaskCleared,
    /// join_rx.md_applied: MD heap entries paired.
    MdApplied,
    /// join_rx.md_missing: session MD entries the joiner lacks.
    MdMissing,
    /// join_rx.md_extra: joiner MD entries the session lacks.
    MdExtra,
    /// join_rx.md_dropped: joiner MD entries left off the heap.
    MdDropped,
    /// join_rx.md_ambiguous: paired MD keys with another time.
    MdAmbiguous,
    /// join_rx.md_activation_fixed: activations within the save's rounding, set.
    MdActivationFixed,
    /// join_rx.md_activation_far: activations further off, set.
    MdActivationFar,
    /// join_rx.md_diff[part]: unpaired session entries by the first key part that differs (0 name .. 3 kind/state).
    MdDiff(u32),
}

impl Count {
    /// Its place in rx_count_at_c's table.
    fn index(self) -> u32 {
        match self {
            Count::CtxMissing => 0,
            Count::CtxExtra => 1,
            Count::CtxAmbiguous => 2,
            Count::WakeApplied => 3,
            Count::WakeMissing => 4,
            Count::WakeErased => 5,
            Count::VecApplied => 6,
            Count::VecMissing => 7,
            Count::MaskCleared => 8,
            Count::MdApplied => 9,
            Count::MdMissing => 10,
            Count::MdExtra => 11,
            Count::MdDropped => 12,
            Count::MdAmbiguous => 13,
            Count::MdActivationFixed => 14,
            Count::MdActivationFar => 15,
            Count::MdDiff(part) => 16 + part,
        }
    }
}

/// An admission counter's value (C's join_rx.<count>).
pub fn rx_count(count: Count) -> u64 {
    slice(rx_count_at_c(count.index()).cast_const(), 1)[0]
}

/// An admission counter counted up by one (C's ++join_rx.<count>).
pub fn rx_bump(count: Count) {
    slice_mut(rx_count_at_c(count.index()), 1)[0] += 1;
}

/// Whether the joiner refuses what it cannot carry (join_rx.mode == JOIN_STRICT).
pub fn rx_strict() -> bool {
    rx_mode_c() == STRICT
}

/// The loaded package's tables (&join_rx.t).
pub fn rx_tables() -> Tables {
    Tables(rx_tables_c())
}

/// C's join_fail_rx: the admission refused with reason `why` and the detail `body` writes (a 320-byte text, as
/// C's why buffers); false.
pub fn fail_rx(why: u32, body: impl FnOnce(&mut Row<'_>)) -> bool {
    let mut detail = [0u8; 320];
    body(&mut Row::begin(&mut detail));
    fail_rx_c(why, detail.as_ptr().cast());
    false
}

/// The refusal note's text (C's join_fault, up to its 0).
pub fn fault_text() -> &'static [u8] {
    slice(fault_c().cast_const().cast::<u8>(), fault_used_c())
}

/// C's join_row: an unpaired sample row of the admission written by `body` (join_rx.rows; none when all are used).
pub fn row_add(body: impl FnOnce(&mut Row<'_>)) {
    let room = rx_row_room_c();
    if room.is_null() {
        return;
    }
    body(&mut Row::begin_c(room, rx_row_bytes_c()));
    rx_row_done_c();
}

/// The script's name text of a context into `name` (C's join_script_name: ai_script's unless a test set another);
/// false unreadable.
pub fn script_name(ctx: usize, name: &mut [u8; 96]) -> bool {
    join_script_name_c(ctx, name.as_mut_ptr().cast()) != 0
}

impl Tables {
    /// t's MD records, unsorted.
    pub fn md(self) -> &'static [MdRecord] {
        slice(tables_md_read_c(self.0), tables_nmd_read_c(self.0) as usize)
    }

    /// The GATE record's wake-vector index (t->gate.vec_index).
    pub fn gate_vec_index(self) -> u32 {
        tables_gate_vec_index_read_c(self.0)
    }

    /// The GATE record's MD sequence counter (t->gate.md_seq).
    pub fn gate_md_seq(self) -> u32 {
        tables_gate_md_seq_read_c(self.0)
    }
}

/// The GATE record C hands over (C's const join_gate_rec *).
#[derive(Clone, Copy)]
pub struct Gate(*const JoinGate);

impl Gate {
    /// The fixture actors it has a view for (C's 12).
    pub fn fixture_actors(self) -> u32 {
        gate_fixture_count_c(self.0)
    }

    /// The session's view of fixture actor `a` (g->fixture[a]).
    pub fn fixture_view(self, a: u32) -> u32 {
        gate_fixture_c(self.0, a)
    }
}

impl TablesOut {
    /// JOIN_PUSH of `r` on t's CTX records with the caller's `cap` (state.h's join_grow): false when it cannot grow.
    pub fn ctx_push(self, cap: &mut u32, r: &CtxRecord) -> bool {
        tables_ctx_push_c(self.0, cap, r) != 0
    }

    /// t->nctx.
    pub fn ctx_count(self) -> u32 {
        tables_nctx_c(self.0)
    }

    /// `body` over t's CTX records.
    pub fn ctx_with<R>(self, body: impl FnOnce(&mut [CtxRecord]) -> R) -> R {
        body(slice_mut(tables_ctx_c(self.0), tables_nctx_c(self.0) as usize))
    }

    /// t->gate.ctx_count and t->gate.ambiguous.
    pub fn gate_ctx_set(self, count: u32, ambiguous: u32) {
        tables_gate_ctx_set_c(self.0, count, ambiguous);
    }

    /// JOIN_PUSH on t's WAKE records.
    pub fn wake_push(self, cap: &mut u32, r: &WakeRecord) -> bool {
        tables_wake_push_c(self.0, cap, r) != 0
    }

    /// t->nwake.
    pub fn wake_count(self) -> u32 {
        tables_nwake_c(self.0)
    }

    /// t->gate.wake_count.
    pub fn gate_wake_count_set(self, count: u32) {
        tables_gate_wake_set_c(self.0, count);
    }

    /// t->gate.vec_index.
    pub fn gate_vec_index_set(self, index: u32) {
        tables_gate_vec_index_set_c(self.0, index);
    }

    /// JOIN_PUSH on t's VEC records.
    pub fn vec_push(self, cap: &mut u32, r: &VecRecord) -> bool {
        tables_vec_push_c(self.0, cap, r) != 0
    }

    /// t->gate.vec0 (vector 0) or vec1.
    pub fn gate_vec_set(self, v: u32, count: u32) {
        tables_gate_vec_set_c(self.0, v, count);
    }

    /// JOIN_PUSH on t's MD records.
    pub fn md_push(self, cap: &mut u32, r: &MdRecord) -> bool {
        tables_md_push_c(self.0, cap, r) != 0
    }

    /// t->nmd.
    pub fn md_count(self) -> u32 {
        tables_nmd_c(self.0)
    }

    /// t->gate.md_seq.
    pub fn gate_md_seq_set(self, sequence: u32) {
        tables_gate_md_seq_set_c(self.0, sequence);
    }

    /// ++t->gate.md_void.
    pub fn gate_md_void_bump(self) {
        tables_gate_md_void_bump_c(self.0);
    }

    /// t->gate.md_count.
    pub fn gate_md_count_set(self, count: u32) {
        tables_gate_md_count_set_c(self.0, count);
    }

    /// t->gate.md_release and md_queued.
    pub fn gate_md_lists_set(self, release: u32, queued: u32) {
        tables_gate_md_lists_set_c(self.0, release, queued);
    }

    /// JOIN_PUSH on t's IDS records.
    pub fn ids_push(self, cap: &mut u32, r: &IdRecord) -> bool {
        tables_ids_push_c(self.0, cap, r) != 0
    }

    /// t->nids.
    pub fn ids_count(self) -> u32 {
        tables_nids_out_c(self.0)
    }

    /// `body` over t's IDS records.
    pub fn ids_with<R>(self, body: impl FnOnce(&mut [IdRecord]) -> R) -> R {
        body(slice_mut(tables_ids_c(self.0), tables_nids_out_c(self.0) as usize))
    }

    /// t->gate.created_live.
    pub fn gate_created_live_set(self, count: u32) {
        tables_gate_created_live_set_c(self.0, count);
    }

    /// t->gate.identities and created_generation.
    pub fn gate_identities_set(self, count: u32, generation: u64) {
        tables_gate_identities_set_c(self.0, count, generation);
    }

    /// JOIN_PUSH on t's GONE records.
    pub fn gone_push(self, cap: &mut u32, r: &GoneRecord) -> bool {
        tables_gone_push_c(self.0, cap, r) != 0
    }

    /// `body` over t's GONE records.
    pub fn gone_with<R>(self, body: impl FnOnce(&mut [GoneRecord]) -> R) -> R {
        body(slice_mut(tables_gone_c(self.0), tables_ngone_c(self.0) as usize))
    }
}

/// More fields after the refusal note (C's join_note_more): appended when the note leaves room.
pub fn note_more(body: impl FnOnce(&mut Row<'_>)) {
    let used = fault_used_c();
    let bytes = fault_bytes_c();
    if used + 1 >= bytes {
        return;
    }
    let mut row = Row::begin_c(fault_c().wrapping_add(used), bytes - used);
    body(&mut row);
}

/// The record's own fields in front of the refusal note (C's join_note_record: "<head>,<note>", the head cut at
/// 127 bytes, the whole at the note's size); false (C's 0).
pub fn note_record(body: impl FnOnce(&mut Row<'_>)) -> bool {
    let bytes = fault_bytes_c();
    let mut inner = [0u8; 256];
    let inner_length = fault_used_c().min(inner.len() - 1);
    inner[..inner_length].copy_from_slice(slice(fault_c().cast_const().cast::<u8>(), inner_length));
    let mut head = [0u8; 128];
    let mut head_row = Row::begin(&mut head);
    body(&mut head_row);
    let head_length = head_row.len().min(head.len() - 1);
    let mut row = Row::begin_c(fault_c(), bytes);
    row.append_chars(&head[..head_length]).append_text(",").append_chars(&inner[..inner_length]);
    false
}

/// WORLD_KEY_CREATED (world_identity.h): an ID record's class of a created object.
pub const KEY_CREATED: u32 = 1;

/// Whether the saved identities table exists (world_identities).
pub fn identities_present() -> bool {
    identities_present_c() != 0
}

/// WORLD_IDENTITY_CAPACITY: the identities table's slots.
pub fn identities_capacity() -> u32 {
    identities_capacity_c()
}

/// Slot `i`'s runtime ID (world_identities[i].runtime; 0 free).
pub fn identity_runtime(i: u32) -> u64 {
    identity_runtime_c(i)
}

/// Slot `i`'s saved key (world_identities[i].saved).
pub fn identity_saved(i: u32) -> u64 {
    identity_saved_c(i)
}

/// Whether the live created table is on (created_enabled() && created_live).
pub fn created_listed() -> bool {
    created_listed_c() != 0
}

/// AcquireSRWLockShared(&created_lock).
pub fn created_lock_shared() {
    created_lock_shared_c();
}

/// ReleaseSRWLockShared(&created_lock).
pub fn created_unlock_shared() {
    created_unlock_shared_c();
}

/// The live created objects (created_live_count).
pub fn created_count() -> u32 {
    created_count_c()
}

/// Created object `i`'s runtime ID.
pub fn created_runtime(i: u32) -> u64 {
    created_runtime_c(i)
}

/// Created object `i`'s portable key (created_live[i].created).
pub fn created_id(i: u32) -> u64 {
    created_id_c(i)
}

/// Whether a census capture saw created object `i` (created_live[i].captured).
pub fn created_captured(i: u32) -> bool {
    created_captured_c(i) != 0
}

/// world_created_generation (an interlocked read).
pub fn created_generation() -> u64 {
    created_generation_c()
}

/// Whether this session keeps a census (world_hash_items).
pub fn census_ready() -> bool {
    census_ready_c() != 0
}

/// The census rows (saved and created).
pub fn census_rows() -> u32 {
    census_rows_c()
}

/// Census row `i`'s saved key and runtime ID.
pub fn census_item(i: u32) -> (u64, u64) {
    (census_saved_c(i), census_runtime_c(i))
}

/// The package's IDS table (join_rx.t.ids; NULL none).
pub fn rx_ids_table() -> Address {
    rx_ids_table_c()
}

/// ID record `i`'s class (join_rx.t.ids[i].klass).
pub fn rx_id_klass(i: u32) -> u32 {
    rx_id_klass_c(i)
}

/// ID record `i`'s pad.
pub fn rx_id_pad(i: u32) -> u32 {
    rx_id_pad_c(i)
}

/// ID record `i`'s portable key.
pub fn rx_id_portable(i: u32) -> u64 {
    rx_id_portable_c(i)
}

/// The package's GONE records (join_rx.t.ngone).
pub fn rx_gone_count() -> u32 {
    rx_ngone_c()
}

/// The first GONE record's portable key's address (&join_rx.t.gone[0].portable).
pub fn rx_gone_first() -> Address {
    rx_gone_first_c()
}

/// join_capture_gone for C: the census map's find by runtime ID (kind 4) as a test (C calls `find` unchecked).
fn capture_gone_c(
    t: *mut JoinTables,
    find: Option<extern "C" fn(*mut c_void, u64, c_uint) -> *mut c_void>,
    map: *mut c_void,
) -> c_int {
    let in_map =
        |runtime: u64| !find.expect("join_capture_gone find")(map, runtime, CENSUS_FIND_RUNTIME).is_null();
    flag(identities_capture::capture_gone(TablesOut(t), !map.is_null(), in_map))
}

/// world_hash's kind of a find by runtime ID (C's 4).
const CENSUS_FIND_RUNTIME: c_uint = 4;

/// join_row_keys for C: *keys set when a package is loaded (C's rows, NULL for none).
fn row_keys_c(keys: *mut *const u64) -> u32 {
    let (rows, count, loaded) = identities_capture::row_keys();
    if loaded {
        put(keys, rows.map_or(core::ptr::null(), |b| b.as_ptr().cast_const()));
    }
    count
}

/// join_gone_keys for C.
fn gone_keys_c(keys: *mut *const u64) -> u32 {
    match identities_capture::gone_keys() {
        Some((first, count)) => {
            put(keys, first.as_c().cast_const().cast::<u64>());
            count
        }
        None => 0,
    }
}

/// WORLD_KEY_SAVED (world_identity.h): an ID record's class of a saved identity.
pub const KEY_SAVED: u32 = 0;
/// JOIN_PACKAGE_VERSION: this build's package version.
pub const PACKAGE_VERSION: u32 = 13;
/// JOIN_STRICT: the joiner's mode that refuses what it cannot carry.
pub const STRICT: c_int = 0;
/// SNAPSHOT_VIEW_NAV (session/snapshot_fixture.h): a view the joiner can bind.
pub const VIEW_NAV: u32 = 1;
/// SNAPSHOT_VIEW_DRIFT.
pub const VIEW_DRIFT: u32 = 2;
/// SNAPSHOT_VIEW_BARE.
pub const VIEW_BARE: u32 = 3;
/// SNAPSHOT_VIEWS: the views a fixture actor can have (a GATE record names one of them).
pub const VIEWS: u32 = 6;

/// Whether the join's loaded flag is set (join_rx.loaded).
pub fn rx_loaded() -> c_int {
    rx_loaded_c()
}

/// Whether the joiner was admitted (join_rx.admitted).
pub fn rx_admitted() -> c_int {
    rx_admitted_c()
}

/// The loaded package's version (join_rx.t.version).
pub fn rx_version() -> u32 {
    rx_version_c()
}

/// The loaded package's JOBE records (join_rx.t.njobe).
pub fn rx_njobe() -> u32 {
    rx_njobe_c()
}

/// The loaded package's ID records (join_rx.t.nids).
pub fn ids_count() -> u32 {
    ids_count_c()
}

/// ID record `i`'s runtime ID (join_rx.t.ids[i].runtime).
pub fn id_runtime(i: u32) -> u64 {
    id_runtime_c(i)
}

/// sizeof(join_id_rec).
pub fn id_record_bytes() -> usize {
    id_record_bytes_c()
}

/// The ID map's table (join_rx.idmap; NULL: none).
pub fn map_table() -> Address {
    map_table_c()
}

/// join_rx.idmap = `table`.
pub fn map_set(table: Address) {
    map_set_c(table);
}

/// The ID map's mask (join_rx.idmap_mask).
pub fn map_mask() -> u32 {
    map_mask_c()
}

/// join_rx.idmap_mask = `mask`.
pub fn map_mask_set(mask: u32) {
    map_mask_set_c(mask);
}

/// Slot `s`'s runtime ID (join_rx.idmap[s].runtime; 0: free).
pub fn map_runtime(s: u32) -> u64 {
    map_runtime_c(s)
}

/// Slot `s`'s class (join_rx.idmap[s].klass).
pub fn map_klass(s: u32) -> u32 {
    map_klass_c(s)
}

/// Slot `s`'s portable key (join_rx.idmap[s].portable).
pub fn map_portable(s: u32) -> u64 {
    map_portable_c(s)
}

/// ID record `i` copied into slot `s` (join_rx.idmap[s] = join_rx.t.ids[i]).
pub fn map_entry_put(s: u32, i: u32) {
    map_entry_put_c(s, i);
}

/// InterlockedIncrement64(&join_rx.imported).
pub fn imported_bump() {
    imported_bump_c();
}

/// InterlockedIncrement64(&join_rx.unmapped).
pub fn unmapped_bump() {
    unmapped_bump_c();
}

/// InterlockedIncrement64(&join_rx.mapped_saved).
pub fn mapped_saved_bump() {
    mapped_saved_bump_c();
}

/// InterlockedIncrement64(&join_rx.mapped_created).
pub fn mapped_created_bump() {
    mapped_created_bump_c();
}

/// InterlockedIncrement64(&join_rx.created_failures).
pub fn created_failed_bump() {
    created_failed_bump_c();
}

/// InterlockedIncrement64(&join_rx.unmapped_set_full).
pub fn set_full_bump() {
    set_full_bump_c();
}

/// InterlockedCompareExchange64(&join_rx.unmapped_ids[s], runtime, 0): the slot's prior value.
pub fn unmapped_claim(s: u32, runtime: u64) -> i64 {
    unmapped_claim_c(s, runtime)
}

/// The set's slot `s` (join_rx.unmapped_ids[s], a plain load).
pub fn unmapped_at(s: u32) -> u64 {
    unmapped_at_c(s)
}

/// InterlockedCompareExchange64(&join_rx.named_ids[s], runtime, 0): the slot's prior value.
pub fn named_claim(s: u32, runtime: u64) -> i64 {
    named_claim_c(s, runtime)
}

/// The noted sources' slot `s`: the joiner's runtime ID (join_rx.named_ids[s], a plain load).
pub fn named_at(s: u32) -> u64 {
    named_at_c(s)
}

/// The noted sources' slot `s`: the session's runtime ID (join_rx.named_saved[s]).
pub fn named_saved_at(s: u32) -> u64 {
    named_saved_at_c(s)
}

/// join_rx.named_saved[s] = saved.
pub fn named_saved_set(s: u32, saved: u64) {
    named_saved_set_c(s, saved);
}

/// InterlockedIncrement64(&join_rx.named_found): one more named source the load made.
pub fn named_found_bump() {
    named_found_bump_c();
}

/// The repost begins: join_rx.named_due = due, join_rx.named_back = 0.
pub fn named_begin(due: u32) {
    named_begin_c(due);
}

/// ++join_rx.named_back.
pub fn named_back_bump() {
    named_back_bump_c();
}

/// jobs.h's join_jobe_hold.
pub fn jobe_hold() {
    jobe_hold_c();
}

/// Whether the created table takes entries (created_enabled() && its three tables).
pub fn created_ready() -> bool {
    created_ready_c() != 0
}

/// created_live_add(runtime, key, tick) under created_lock (exclusive): whether it was entered.
pub fn created_add(runtime: u64, key: u64, tick: u32) -> bool {
    created_lock_c();
    let ok = created_live_add_c(runtime, key, tick) != 0;
    created_unlock_c();
    ok
}

/// InterlockedIncrement64(&world_created_generation).
pub fn created_generation_bump() {
    created_generation_bump_c();
}

/// Whether a snapshot fixture is configured (snapshot_configured).
pub fn snapshot_configured() -> bool {
    snapshot_configured_c() != 0
}

/// native_gate_join_probe_roles: whether this client carries AGCB's probe banks by role (join_probe_roles_on).
pub fn probe_roles_on() -> bool {
    probe_roles_on_c() != 0
}

/// The package flag of AGCB's probe banks by role (JOIN_FLAG_PROBE_ROLES).
pub fn flag_probe_roles() -> u32 {
    flag_probe_roles_c()
}

/// Fixture actor `a`'s saved ID (snapshot_actors[a].saved).
pub fn fixture_actor_saved(a: u32) -> u64 {
    fixture_actor_saved_c(a)
}

/// A fixture view's name (snapshot_view_name).
pub fn view_name(view: u32) -> CText {
    view_name_c(view)
}

/// The admission's unpaired sample rows (join_rx.nrows).
pub fn row_count() -> u32 {
    row_count_c()
}

/// Row `i` (join_rx.rows[i]).
pub fn row_text(i: u32) -> CText {
    row_text_c(i)
}

/// Whether the UI thread asks (accept_ui()).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// Whether this client is a saver armed for step `tick` (join_cap.state == JOIN_ARMED && join_cap.tick == tick).
pub fn cap_armed_at(tick: u64) -> bool {
    cap_armed_c() != 0 && cap_tick_c() == tick
}

/// The step the gate issued last (stats.issued).
pub fn issued() -> u64 {
    issued_c()
}

/// The saver's Lua state replaced by `copy` (the old one freed), `length` bytes, `lines` lines.
pub fn cap_lua_set(copy: CBlock<u8>, length: usize, lines: u32) {
    cap_lua_free_c();
    cap_lua_store_c(copy.as_ptr().cast::<c_char>(), length, lines);
}

/// Whether this client is a joiner counting from its T (join_rx.based).
pub fn based() -> bool {
    rx_based_c() != 0
}

/// The joiner's T (join_rx.t.gate.tick).
pub fn base_tick() -> u64 {
    rx_base_tick_c()
}

/// The joiner's handover tick (join_rx.handover; all ones: none yet).
pub fn handover() -> u64 {
    rx_handover_c()
}

/// join_rx.handover = `tick`.
pub fn handover_set(tick: u64) {
    rx_handover_set_c(tick);
}

/// The octree's replay runs to `tick` (noct_join_replay_until).
pub fn replay_until_set(tick: u64) {
    replay_until_set_c(tick);
}

/// The relay's stand-in proposal (gate_proposal_any).
pub fn proposal_any() -> CText {
    proposal_any_c()
}

/// C's lockstep_sha256_ctx (core/sha256.h's portable SHA-256), held as bytes whose layout is C's (its size checked
/// at the start).
pub struct PortableSha([u64; 16]);

impl PortableSha {
    /// lockstep_sha256_init over a fresh context.
    pub fn start() -> Self {
        assert!(sha_context_bytes_c() <= core::mem::size_of::<Self>(), "lockstep_sha256_ctx fits");
        let mut context = Self([0; 16]);
        sha_init_c(context.0.as_mut_ptr().cast());
        context
    }

    /// lockstep_sha256_update with `data`.
    pub fn update(&mut self, data: &[u8]) {
        sha_update_c(self.0.as_mut_ptr().cast(), data.as_ptr(), data.len());
    }

    /// lockstep_sha256_final into `out`.
    pub fn finish(&mut self, out: &mut [u8; 32]) {
        sha_final_c(self.0.as_mut_ptr().cast(), out.as_mut_ptr());
    }
}

/// A wide path C hands over, with its 0 (wcslen + 1 units; empty for NULL).
fn wide_path<'a>(path: *const u16) -> &'a [u16] {
    if path.is_null() {
        return &[];
    }
    slice(path, wide_length_c(path) + 1)
}

/// join_wide for C: `utf8` into C's `out` of `cap` units.
fn wide_c(utf8: CText, out: *mut u16, cap: usize) -> c_int {
    flag(files_read::wide(utf8.bytes(), slice_mut(out, cap)))
}

/// join_file_sha for C: the digest into C's 32 bytes at `sha` (NULL ends the process: C's write faults).
fn file_sha_c(path: *const u16, sha: *mut u8, bytes: &mut u64) -> c_int {
    let sha: &mut [u8; 32] = slice_mut(sha, 32).try_into().expect("join_file_sha: 32 bytes");
    flag(files_hash::file_sha(wide_path(path), sha, bytes))
}

/// join_file_read for C: *data cleared first; the block (C frees it) and *size on success.
fn file_read_c(path: *const u16, data: *mut *mut u8, size: *mut usize) -> c_int {
    put(data, core::ptr::null_mut());
    let Some((block, length)) = files_read::file_read(wide_path(path)) else {
        return 0;
    };
    put(data, block.as_ptr());
    put(size, length);
    1
}

/// join_file_write for C: `size` bytes at `data` to `path` (a NULL path ends the process: C's wcslen faults).
fn file_write_c(path: *const u16, data: *const u8, size: usize) -> c_int {
    flag(files_write::file_write(wide_path(path), slice(data, size)))
}

/// gzd_gzip's answer: whether it packed (C's int), the C-heap gzip (C's z.data; C frees it either way) and its size.
pub struct Gzip {
    /// gzd_gzip answered 1.
    pub done: bool,
    /// z.data (None for NULL).
    pub data: Option<CBlock<u8>>,
    /// z.size.
    pub size: usize,
}

/// gzd_gzip of `input` on `threads` threads (session/join/deflate's kept C part).
pub fn gzip(input: &[u8], threads: u32) -> Gzip {
    let mut data: *mut u8 = core::ptr::null_mut();
    let mut size: usize = 0;
    let done = gzip_c(input.as_ptr(), input.len(), threads, &mut data, &mut size);
    Gzip { done: is(done), data: CBlock::from_c(data), size }
}

/// A C-heap wide block's address, a thread's argument (CreateThread's LPVOID).
pub fn block_address(block: CBlock<u16>) -> Address {
    Address::new(block.as_ptr() as usize)
}

/// join_raw_delete_main's entry: the C-heap copy of the raw save's path its starter handed over.
pub extern "system" fn raw_delete_entry(copy: Address) -> u32 {
    if let Some(block) = CBlock::from_c(copy.value() as *mut u16) {
        raws_delete::delete_run(block);
    }
    0
}

/// join_save_gzip for C: the gzip's digest into C's 32 bytes at `sha` (NULL ends the process: C's write faults).
fn save_gzip_c(raw: *const u16, gz: *const u16, sha: *mut u8, bytes: &mut u64) -> c_int {
    let sha: &mut [u8; 32] = slice_mut(sha, 32).try_into().expect("join_save_gzip: 32 bytes");
    flag(saves_compress::save_gzip(wide_path(raw), wide_path(gz), sha, bytes))
}

/// Windows' MAX_PATH: the units of each path the writer's job holds (C's WCHAR path[MAX_PATH]).
pub const PATH_UNITS: usize = 260;

/// The package writer's one job (C's join_writer, a join_write_job: kept C, it holds the captured tables by value):
/// the frame thread fills it and starts the worker; the worker fills the results; the step boundary takes them.
pub struct WriteJob;

impl WriteJob {
    /// The job emptied (C's memset of join_writer).
    pub fn clear(&self) {
        writer_clear_c();
    }

    /// The job's package path (C's join_writer.path, MAX_PATH units).
    pub fn path_room(&self) -> &mut [u16] {
        slice_mut(writer_path_c(), PATH_UNITS)
    }

    /// The job's raw save path (C's join_writer.raw, MAX_PATH units).
    pub fn raw_room(&self) -> &mut [u16] {
        slice_mut(writer_raw_c(), PATH_UNITS)
    }

    /// The job's gzip path (C's join_writer.gz, MAX_PATH units).
    pub fn gz_room(&self) -> &mut [u16] {
        slice_mut(writer_gz_c(), PATH_UNITS)
    }

    /// The package path up to its 0 (with it).
    pub fn path(&self) -> &[u16] {
        wide_path(writer_path_c())
    }

    /// The raw save path up to its 0 (with it).
    pub fn raw(&self) -> &[u16] {
        wide_path(writer_raw_c())
    }

    /// The gzip path up to its 0 (with it).
    pub fn gz(&self) -> &[u16] {
        wide_path(writer_gz_c())
    }

    /// The captured tables moved into the job (C's join_writer.t = *t; has_tables = 1).
    pub fn tables_take(&self, tables: &TablesOut) {
        writer_tables_take_c(tables.0);
    }

    /// The raw save is the job's too (C's has_raw = 1).
    pub fn raw_mark(&self) {
        writer_raw_mark_c();
    }

    /// Whether the job holds tables to build the package from.
    pub fn has_tables(&self) -> bool {
        is(writer_has_tables_c())
    }

    /// Whether the job gzips a raw save first.
    pub fn has_raw(&self) -> bool {
        is(writer_has_raw_c())
    }

    /// The gzip's SHA-256 (C's join_writer.save_sha).
    pub fn save_sha(&self) -> &mut [u8; 32] {
        slice_mut(writer_save_sha_c(), 32).try_into().expect("join_writer.save_sha: 32 bytes")
    }

    /// The gzip's size (C's join_writer.save_bytes).
    pub fn save_bytes(&self) -> &mut u64 {
        &mut slice_mut(writer_save_bytes_c(), 1)[0]
    }

    /// The gzip's SHA-256 and size copied into the tables' header (C's t.save_sha, t.save_bytes).
    pub fn tables_save_set(&self) {
        writer_tables_save_set_c();
    }

    /// The package built from the job's tables (join_package_build into a join_buf): whether it was built, the
    /// buffer (C's out.data: the C heap) and its size.
    pub fn package_build(&self) -> (bool, Option<CBlock<u8>>, usize) {
        let mut data: *mut u8 = core::ptr::null_mut();
        let mut size: usize = 0;
        let built = writer_package_build_c(&mut data, &mut size);
        (is(built), CBlock::from_c(data), size)
    }

    /// The portable key the build computed (t.gate.portable) kept in the job (C's join_writer.portable).
    pub fn portable_take(&self) {
        writer_portable_take_c();
    }

    /// The tables freed and no longer the job's (join_tables_free; has_tables = 0).
    pub fn tables_free(&self) {
        writer_tables_free_c();
    }

    /// The built package handed to the job (C's join_writer.data, size).
    pub fn data_set(&self, data: Option<CBlock<u8>>, size: usize) {
        writer_data_set_c(data.map_or(core::ptr::null_mut(), CBlock::as_ptr), size);
    }

    /// The package's bytes (empty while none).
    pub fn data(&self) -> &[u8] {
        slice(writer_data_c(), writer_size_c())
    }

    /// The package's SHA-256 (C's join_writer.sha).
    pub fn sha(&self) -> &mut [u8; 32] {
        slice_mut(writer_sha_c(), 32).try_into().expect("join_writer.sha: 32 bytes")
    }

    /// The worker's answer published: 1 written, -1 failed (InterlockedExchange of join_writer.done).
    pub fn done_set(&self, done: i32) {
        writer_done_set_c(done);
    }

    /// The worker's answer read with a full barrier (InterlockedCompareExchange(&done, 0, 0)): 0 while it runs.
    pub fn done_now(&self) -> i32 {
        writer_done_now_c()
    }

    /// The worker's answer read plainly (C's join_writer.done == 1 after the wait).
    pub fn done(&self) -> i32 {
        writer_done_c()
    }

    /// The package buffer freed (C's free(join_writer.data); data = NULL).
    pub fn data_free(&self) {
        writer_data_free_c();
    }

    /// The job's address, the worker's argument (C's &join_writer).
    pub fn address(&self) -> Address {
        writer_address_c()
    }
}

/// The package writer's job (there is one: C's join_writer).
pub const WRITE_JOB: WriteJob = WriteJob;

impl TablesOut {
    /// The caller's tables emptied: the job owns them now (C's memset(t, 0, sizeof(*t))).
    pub fn clear(&self) {
        tables_clear_c(self.0);
    }
}

/// Whether the saver waits for the writer thread (join_cap.state == JOIN_WRITING).
pub fn cap_writing() -> bool {
    is(cap_writing_c())
}

/// The package's SHA-256, size and portable key into the saver's state (join_cap.package_sha, package_bytes,
/// portable).
pub fn cap_package_take() {
    cap_package_take_c();
}

/// The save's gzip SHA-256 and size into the saver's state (join_cap.save_sha, save_bytes).
pub fn cap_save_take() {
    cap_save_take_c();
}

/// The saver done (join_cap.state = JOIN_DONE).
pub fn cap_done() {
    cap_done_c();
}

/// The saver failed at the package's write (join_fail_cap(JOIN_WHY_PACKAGE_WRITE, "write")).
pub fn cap_fail_write() {
    cap_fail_write_c();
}

/// join_write_main's entry: the job's address its starter handed over (the one job; read through WRITE_JOB).
pub extern "system" fn write_entry(_job: Address) -> u32 {
    jobs_write::write_run();
    0
}

/// join_writer_start for C: the paths as slices up to their 0 (None for NULL: C's wcslen faults where it reads one).
fn writer_start_c(path: *const u16, t: *mut JoinTables, raw: *const u16, gz: *const u16) -> c_int {
    let present = |p: *const u16| (!p.is_null()).then(|| wide_path(p));
    flag(jobs_write::write_start(present(path), TablesOut(t), present(raw), present(gz)))
}

/// One kept boot event (C's join_bootev_item): its source, the event and its time.
pub struct KeptItem {
    /// The object the event was posted to.
    pub source: Address,
    /// The event.
    pub event: Address,
    /// Its time.
    pub time: f64,
}

/// How many boot events the hold kept (join_bootev_n; read each pass as C's loop does).
pub fn kept_count() -> u32 {
    kept_count_c()
}

/// Kept boot event `i` (join_bootev_items[i]).
pub fn kept_item(i: u32) -> KeptItem {
    KeptItem { source: kept_source_c(i), event: kept_event_c(i), time: kept_time_c(i) }
}

/// The kept list freed and emptied (join_bootev_items, join_bootev_n, join_bootev_cap).
pub fn kept_clear() {
    kept_clear_c();
}

/// One more kept event posted again (join_bootev_reposted, boot_events.h's count).
pub fn reposted_bump() {
    reposted_bump_c();
}

/// The package's GATE game time at T as its bits (join_rx.t.gate.game).
pub fn rx_game_bits() -> u64 {
    rx_game_c()
}

/// The package's EVQT records (join_rx.t.evqt, join_rx.t.nevqt).
pub fn rx_evqt() -> &'static [EvqtRecord] {
    let mut count = 0;
    let records = rx_evqt_c(&mut count);
    slice(records, count as usize)
}

/// Whether the load rebuilds the events of class `class` itself (join_world's join_evqt_is_rebuilt).
pub fn evqt_rebuilt(class: u32) -> bool {
    is(evqt_rebuilt_c(class))
}

/// Where X4's schedule of event sources keeps its count (join_evq_at: a test's header or X4's global).
pub fn schedule_count_at() -> Address {
    schedule_count_at_c()
}

/// Where X4's schedule of event sources keeps its leftmost node (join_evq_at).
pub fn schedule_leftmost_at() -> Address {
    schedule_leftmost_at_c()
}

/// The stand-in events' vtable (join_bootev_standin_vt: its slots answer a type nobody listens to).
pub fn standin_vtable() -> Address {
    standin_vtable_c()
}

/// A new stand-in event on the C heap (calloc of its 64 bytes, the vtable set); NULL when the heap refuses.
pub fn standin_new() -> Address {
    standin_new_c()
}

/// A stand-in that was not placed freed (C's free; NULL: nothing).
pub fn standin_free(standin: Address) {
    standin_free_c(standin);
}

/// One more kept boot event (JOIN_PUSH on join_bootev_items); false when the list cannot grow.
pub fn kept_push(source: Address, event: Address, time: f64) -> bool {
    is(kept_push_c(source, event, time))
}

/// Whether the boot event pass is X4's own (join_bootev_fn: a test sets another, and then nothing is flushed).
pub fn bootev_native() -> bool {
    is(bootev_native_c())
}

/// X4's event command queue flushed: the queued posts reach their sources (EventSystem_FlushCommandQueue).
pub fn queue_flush() {
    queue_flush_c();
}

/// How many due events ATTN set's counting pass remembered (join_attn_nseen).
pub fn attn_seen_count() -> u32 {
    attn_seen_count_c()
}

/// Remembered event `i` (join_attn_seen[i]; sorted by address after the counting pass).
pub fn attn_seen_at(i: u32) -> Address {
    attn_seen_at_c(i)
}

/// The remembered events forgotten, the block kept (join_attn_nseen = 0).
pub fn attn_seen_restart() {
    attn_seen_restart_c();
}

/// One more remembered event (JOIN_PUSH on join_attn_seen); false when the list cannot grow.
pub fn attn_seen_push(event: Address) -> bool {
    is(attn_seen_push_c(event))
}

/// The remembered events sorted by address (UCRT's qsort with C's join_attn_ptr_cmp).
pub fn attn_seen_sort() {
    attn_seen_sort_c();
}

/// The remembered events freed and emptied.
pub fn attn_seen_free() {
    attn_seen_free_c();
}

/// `event` destroyed unheard (join_event_destroy: X4's destructor unless a test set another).
pub fn event_destroy(event: Address) {
    event_destroy_c(event);
}

/// `event` posted to `source` at `time`, not immediate (join_evqt_post: X4's PostEvent unless a test set another).
pub fn event_post(source: Address, event: Address, time: f64) {
    event_post_c(source, event, time);
}

/// join_bootev_warp for C: the kept warp event (NULL: none) and, when `n` is not NULL, the source's count into it.
fn warp_c(source: *mut u8, place: u32, n: *mut u32) -> *mut u8 {
    let (hit, seen) = events_hold::warp_find(address_of(source), place);
    if !n.is_null() {
        slice_mut(n, 1)[0] = seen;
    }
    hit.value() as *mut u8
}

/// join_attn_events_drop for C: `kept` raised only when not NULL.
fn attn_drop_c(count_only: c_int, kept: *mut u64) -> u64 {
    let kept = if kept.is_null() { None } else { Some(&mut slice_mut(kept, 1)[0]) };
    attention_filter::events_drop(count_only != 0, kept)
}

/// The address C's `unsigned char *` names.
fn address_of(pointer: *mut u8) -> Address {
    Address::new(pointer as usize)
}

/// join_lua_put for C: the text as a slice only when not NULL and at most TEXT_MAX bytes (C reads no byte else).
fn lua_put_c(tick: u64, text: *const c_char, length: usize) -> c_int {
    let text = if text.is_null() || length > probe_keep::TEXT_MAX {
        None
    } else {
        Some(slice(text.cast::<u8>(), length))
    };
    flag(probe_keep::lua_put(tick, text))
}

/// X4's Body_UpdateShape(record, force) as C's join_shape_update holds it (a test sets its own).
pub type UpdateFn = extern "C" fn(Address, u8);

/// This thread's X4 block as C's join_shape_tls holds it (a test sets its own).
pub type ThreadBlockFn = extern "C" fn() -> Address;

/// join_ctx_list for C: *out and *count cleared first, the list's block (C frees it) and count on success.
fn ctx_list_c(e: *const JoinEngine, out: *mut *mut usize, count: *mut u32) -> c_int {
    put(out, core::ptr::null_mut());
    put(count, 0);
    let Some((items, n)) = contexts_list::ctx_list(Engine(e)) else {
        return 0;
    };
    put(out, items.map_or(core::ptr::null_mut(), CBlock::as_ptr));
    put(count, n);
    1
}

/// join_vector_index for C: the index, the vector's length into *count.
fn vector_index_c(at: usize, item: usize, dense: c_int, count: &mut u32) -> i64 {
    let (index, length) = keys_cache::vector_index(at, item, dense != 0);
    *count = length;
    index
}

/// join_append for C: only the text bytes C reads (while room is left) are taken as a slice.
fn append_c(out: *mut c_char, capacity: usize, used: usize, text: *const c_char, n: usize) -> usize {
    let room = if used + 1 < capacity { capacity - 1 - used } else { 0 };
    let text = slice(text.cast::<u8>(), n.min(room));
    keys_cache::append(slice_mut(out.cast::<u8>(), capacity), used, text)
}

/// join_static_path for C: `out` NULL (no text: the cache serves) or a buffer of `capacity` bytes.
fn static_path_c(e: *const JoinEngine, s: usize, key: &mut u64, out: *mut c_char, capacity: usize) -> c_int {
    let out = if out.is_null() { None } else { Some(slice_mut(out.cast::<u8>(), capacity)) };
    match cues_name::static_path(Engine(e), s, out) {
        Some(found) => {
            *key = found;
            1
        }
        None => 0,
    }
}

/// join_static_key for C.
fn static_key_c(e: *const JoinEngine, s: usize, key: &mut u64) -> c_int {
    match cues_name::static_key(Engine(e), s) {
        Some(found) => {
            *key = found;
            1
        }
        None => 0,
    }
}

/// X4's XPhys::Body_UpdateShape (C's join_shape_update_native: join_shape_update's value until a test sets one).
pub extern "C" fn update_native(record: Address, force: u8) {
    body::function::UPDATE_SHAPE.as_c_fn::<UpdateFn>()(record, force);
}

/// join_shape_update(record, force) (C calls it unchecked: a NULL ends the process).
pub fn shape_update(record: Address, force: u8) {
    STATE.shape_update.get().expect("join_shape_update")(record, force);
}

/// C's join_shape_tls(): the test's stand-in, else join_tls_block.
pub fn thread_block_now() -> Address {
    match STATE.shape_tls.get() {
        Some(test) => test(),
        None => levels_set::thread_block(),
    }
}

/// The gate's tick length in game seconds (gate_tick_dt).
pub fn tick_dt() -> f64 {
    tick_dt_c()
}

/// ACTOR_CAPACITY: the actor slots of the fixture holders' table.
pub fn actor_capacity() -> u32 {
    actor_capacity_c()
}

/// SHAPE_RECORDS: the holders per actor.
pub fn shape_records() -> u32 {
    shape_records_c()
}

/// Whether the fixture holder of `actor`'s record `record` is set (C's shape_initialized[a][w].holder).
pub fn holder_set(actor: u32, record: u32) -> bool {
    holder_set_c(actor, record) != 0
}

/// Every fixture holder forgotten (C's memset of shape_initialized).
pub fn shape_holders_forget() {
    holders_forget_c();
}

/// Every object the region camera aligned forgotten (C's memset of rc_shape_keys).
pub fn shape_keys_forget() {
    keys_forget_c();
}

/// The world identity key of a runtime ID (world_identity_key; its class unused).
pub fn identity_key(runtime: u64) -> u64 {
    identity_key_c(runtime)
}

/// The region camera's first sight of `key` (rc_shape_key_first: > 0 the first, and it keeps the key).
pub fn shape_key_first(key: u64) -> i32 {
    key_first_c(key)
}

/// Every zone's mass traffic made anew at step `tick` (InterlockedExchange64 of tp_rebuild_tick).
pub fn rebuild_traffic_at(tick: i64) {
    rebuild_traffic_at_c(tick);
}

/// A crash-note row of `length` bytes (snprintf's count) from `buffer`: C's `if (n > 0) crash_note_write(row, n <
/// sizeof row ? n : sizeof row - 1)`.
pub fn crash_note(buffer: &[u8], length: usize) {
    if length > 0 {
        let length = length.min(buffer.len() - 1);
        crash_note_c(buffer.as_ptr().cast::<c_char>(), length as c_int);
    }
}

/// Classes written into C's v[4] and n[4] (a NULL table ends the process: C's writes fault there).
fn classes_put(v: *mut u32, n: *mut u32, classes: &Classes) {
    slice_mut(v, CLASSES).copy_from_slice(&classes.vtables);
    slice_mut(n, CLASSES).copy_from_slice(&classes.counts);
}

/// save_level_begin for C: the counts behind C's pointers (the join's own, or periodic_save's).
fn level_begin_c(level: c_int, saves: *mut c_uint, missing: *mut c_uint) -> Address {
    levels_set::begin_counted(level, &mut slice_mut(saves, 1)[0], &mut slice_mut(missing, 1)[0])
}

/// join_pord_walk for C: v and n zeroed first (C's memsets), the walk's classes written at its end.
fn walk_c(drop: c_int, v: *mut u32, n: *mut u32) -> i64 {
    classes_put(v, n, &Classes::default());
    let mut classes = Classes::default();
    let count = walk_orders(drop != 0, &mut classes);
    classes_put(v, n, &classes);
    count
}

/// join_pord_text for C: the classes of C's v[4] and n[4] into out.
fn text_c(out: *mut c_char, capacity: usize, v: *const u32, n: *const u32) {
    let mut classes = Classes::default();
    classes.vtables.copy_from_slice(slice(v, CLASSES));
    classes.counts.copy_from_slice(slice(n, CLASSES));
    write_classes(&mut Row::begin_c(out, capacity), capacity, &classes);
}

x4::c_api! {
    module "session/join/join" prefix x4join;
    state {
        join_pord_on: c_int = STATE.on;
        join_pord_count: u64 = STATE.count;
        join_pord_dropped: u64 = STATE.dropped;
        join_pord_vt: [u32; 4] = STATE.classes;
        join_pord_vtn: [u32; 4] = STATE.class_counts;
        join_shape_at: u64 = STATE.shape_at;
        join_shape_joiner: c_int = STATE.shape_joiner;
        join_shape_resets: u32 = STATE.shape_resets;
        join_shape_hold_on: c_int = STATE.shape_hold_on;
        join_shape_hold_calls: u64 = STATE.shape_hold_calls;
        join_shape_hold_forced: u64 = STATE.shape_hold_forced;
        join_shape_hold_held: u64 = STATE.shape_hold_held;
        join_shape_update: Option<extern "C" fn(Address, u8)> = STATE.shape_update;
        join_shape_tls: Option<extern "C" fn() -> Address> = STATE.shape_tls;
        join_shape_scene_test: [Address; 3] = STATE.shape_scene_test;
        join_boot_job_hold: c_int = STATE.boot_job_hold;
        join_statics: [KeyCache; 4096] = STATE.statics;
        join_cuei_seen: u32 = STATE.cuei_seen;
        join_cuei_other: u32 = STATE.cuei_other;
        join_cuei_cap: u32 = STATE.cuei_cap;
        join_cuei_table_test: Address = STATE.cuei_table_test;
        join_cap_site: c_uint = STATE.cap_site;
        join_raw_deletes: Volatile<c_long> = STATE.raw_deletes;
        join_raw_deletes_done: Volatile<c_long> = STATE.raw_deletes_done;
        join_bootev_session_on: c_int = STATE.bootev_session_on;
        join_bootev_session_dropped: u32 = STATE.bootev_session_dropped;
        join_mute_load_npcs_on: c_int = STATE.mute_load_npcs_on;
        join_npc_dropped: u32 = STATE.npc_dropped;
        join_hold_fire_on: c_int = STATE.hold_fire_on;
        join_hold_bullets_on: c_int = STATE.hold_bullets_on;
        join_bootev_released: u32 = STATE.bootev_released;
        join_bootev_class: [u32; 16] = STATE.bootev_classes;
        join_bootev_nclasses: c_uint = STATE.bootev_class_count;
        join_bootev_all: c_int = STATE.bootev_all;
        join_bootev_installed: [c_int; 2] = STATE.bootev_installed;
        join_jobinit_installed: c_int = STATE.jobinit_installed;
        join_write_us: u64 = STATE.write_us;
        join_gzip_us: u64 = STATE.gzip_us;
        psave_level_test: Address = STATE.level_test;
        join_save_level: c_int = STATE.save_level;
        join_level_saves: c_uint = STATE.level_saves;
        join_level_missing: c_uint = STATE.level_missing;
    }
    functions {
        fn join_tls_block() -> Address = levels_set::thread_block();
        fn psave_level_site() -> Address = levels_set::site();
        fn save_level_begin(level: c_int, saves: *mut c_uint, missing: *mut c_uint) -> Address =
            level_begin_c(level, saves, missing);
        fn save_level_end(site: Address) = levels_set::end(site);
        fn join_pord_walk(drop: c_int, v: *mut u32, n: *mut u32) -> i64 = walk_c(drop, v, n);
        fn join_pord_text(out: *mut c_char, cap: usize, v: *const u32, n: *const u32) = text_c(out, cap, v, n);
        fn join_shape_forget() -> c_uint = shapes_reset::forget();
        fn join_shape_hold(completed: u64, now: f64, force: c_int) = shapes_hold::hold(completed, now, force);
        fn join_shape_reset(completed: u64) = shapes_reset::reset(completed);
        fn join_shape_hold_admit(s: *const JoinTables) = shapes_hold::hold_admit(Tables(s));
        fn join_idmap_build() -> c_int = flag(ids_map::build());
        fn join_import_active() -> c_int = flag(imports_observe::import_active());
        fn join_unmapped_note(runtime: u64) = imports_observe::unmapped_note(runtime);
        fn join_unmapped_has(runtime: u64) -> c_int = flag(imports_observe::unmapped_has(runtime));
        fn join_boot_frame() = imports_observe::boot_frame();
        fn join_import(saved: u64, runtime: u64, portable: &mut u64) -> c_int =
            imports_observe::import(saved, runtime, portable);
        fn join_config_refused(t: *const JoinTables, why: *mut c_char, cap: usize) -> c_int =
            flag(packages_refuse::config_refused(Tables(t), &mut Row::begin_c(why, cap)));
        fn join_version_refused(t: *const JoinTables, mode: c_int) -> c_int =
            flag(packages_refuse::version_refused(Tables(t), mode));
        fn join_version_name(version: u32) -> CText = packages_refuse::version_name(version);
        fn join_unpaired_row(i: c_uint) -> CText = packages_refuse::unpaired_row(i);
        fn join_lua_put(tick: u64, text: *const c_char, length: usize) -> c_int = lua_put_c(tick, text, length);
        fn join_own(source: u64, proposal: CText) -> CText = handover_mark::own(source, proposal);
        fn join_unsealed_ok(source: u64) -> c_int = flag(handover_mark::unsealed_ok(source));
        fn join_handover(tick: u64) -> c_int = flag(handover_mark::handover_mark(tick));
        fn join_ctx_key(e: *const JoinEngine, ctx: usize, k: &mut CtxRecord, flags: &mut c_uint) -> c_int =
            flag(contexts_list::ctx_key(Engine(e), ctx, k, flags));
        fn join_note_ctx(place: CText, index: c_uint, ctx: usize) = contexts_list::note_ctx(place, index, ctx);
        fn join_ctx_list(e: *const JoinEngine, out: *mut *mut usize, count: *mut u32) -> c_int =
            ctx_list_c(e, out, count);
        fn join_keys_reset() = keys_cache::keys_reset();
        fn join_vector_index(at: usize, item: usize, dense: c_int, count: &mut u32) -> i64 =
            vector_index_c(at, item, dense, count);
        fn join_append(out: *mut c_char, cap: usize, used: usize, text: *const c_char, n: usize) -> usize =
            append_c(out, cap, used, text, n);
        fn join_static_path(e: *const JoinEngine, s: usize, key: &mut u64, out: *mut c_char, cap: usize) -> c_int =
            static_path_c(e, s, key, out, cap);
        fn join_static_key(e: *const JoinEngine, s: usize, key: &mut u64) -> c_int = static_key_c(e, s, key);
        fn join_cue_key(e: *const JoinEngine, at: usize, r: &mut MdRecord) -> c_int =
            flag(cues_name::cue_key(Engine(e), at, r));
        fn join_audit(t: *mut JoinTables) -> c_uint = modules_audit::audit(TablesOut(t));
        fn join_capture_cuei(t: *mut JoinTables) -> c_int = flag(cues_ordinal::capture(TablesOut(t)));
        fn join_cuei_runtime(ordinal: u32) -> u64 = cues_ordinal::runtime_of(ordinal);
        fn join_capture_ctx(e: *const JoinEngine, t: *mut JoinTables) -> c_int =
            flag(contexts_capture::capture_ctx(Engine(e), TablesOut(t)));
        fn join_tree_next(node: usize, header: usize) -> usize = contexts_capture::tree_next(node, header);
        fn join_capture_wake(e: *const JoinEngine, t: *mut JoinTables) -> c_int =
            flag(contexts_capture::capture_wake(Engine(e), TablesOut(t)));
        fn join_capture_vec(e: *const JoinEngine, t: *mut JoinTables) -> c_int =
            flag(contexts_capture::capture_vec(Engine(e), TablesOut(t)));
        fn join_capture_md(e: *const JoinEngine, t: *mut JoinTables) -> c_int =
            flag(cues_capture::capture_md(Engine(e), TablesOut(t)));
        fn join_capture_ids(t: *mut JoinTables) -> c_int = flag(identities_capture::capture_ids(TablesOut(t)));
        fn join_capture_gone(
            t: *mut JoinTables,
            find: Option<extern "C" fn(*mut c_void, u64, c_uint) -> *mut c_void>,
            map: *mut c_void,
        ) -> c_int = capture_gone_c(t, find, map);
        fn join_row_keys(keys: *mut *const u64) -> u32 = row_keys_c(keys);
        fn join_gone_keys(keys: *mut *const u64) -> u32 = gone_keys_c(keys);
        fn join_fixture_any(g: *const JoinGate) -> c_int = flag(identities_capture::fixture_any(Gate(g)));
        fn join_wide(utf8: CText, out: *mut u16, cap: usize) -> c_int = wide_c(utf8, out, cap);
        fn join_file_sha(path: *const u16, sha: *mut u8, bytes: &mut u64) -> c_int = file_sha_c(path, sha, bytes);
        fn join_file_read(path: *const u16, data: *mut *mut u8, size: *mut usize) -> c_int =
            file_read_c(path, data, size);
        fn join_file_write(path: *const u16, data: *const u8, size: usize) -> c_int = file_write_c(path, data, size);
        fn join_save_gzip(raw: *const u16, gz: *const u16, sha: *mut u8, bytes: &mut u64) -> c_int =
            save_gzip_c(raw, gz, sha, bytes);
        fn join_bootev_session_keep(source: *mut u8, event: *mut u8, now: f64) -> c_int =
            flag(events_repost::session_keep(address_of(source), address_of(event), now));
        fn join_bootev_first_reference(event: *mut u8) -> *mut u8 =
            events_repost::first_reference(address_of(event)).map_or(core::ptr::null_mut(), |h| h.value() as *mut u8);
        fn join_rcnt_kept_refs(object: *mut u8, now: f64) -> u32 = events_repost::kept_references(address_of(object), now);
        fn join_bootev_repost() = events_repost::repost();
        fn join_bootev_classes() = events_hold::classes_compute();
        fn join_bootev_held_class(vt: usize) -> c_int = flag(events_hold::held_class(Address::new(vt)));
        fn join_bootev_stash() = events_hold::stash();
        fn join_bootev_warp(source: *mut u8, place: u32, n: *mut u32) -> *mut u8 = warp_c(source, place, n);
        fn join_evqt_session_due(portable: u64, cls: u32, now: f64) -> c_int =
            flag(dues_find::session_due(portable, cls, now));
        fn join_npc_payloads(now: f64) -> u32 = dues_find::npc_payloads(now);
        fn join_npc_event_is(event: *const u8) -> c_int = flag(dues_find::npc_event_is(Address::new(event as usize)));
        fn join_npc_event_session(event: *const u8, now: f64) -> c_int =
            flag(dues_find::npc_event_session(Address::new(event as usize), now));
        fn join_attn_events_drop(count_only: c_int, kept: *mut u64) -> u64 = attn_drop_c(count_only, kept);
        fn join_bootev_restore() = patches_install::bootev_restore();
        fn join_bootev_install() -> c_int = flag(patches_install::bootev_install());
        fn join_pcf_restore() = patches_install::pcf_restore();
        fn join_pcf_install() -> c_int = flag(patches_install::pcf_install());
        fn join_attn_post_swap_native(on: c_int) -> c_int = flag(patches_install::attn_post_swap(on != 0));
        fn join_jobinit_install() -> c_int = flag(patches_install::jobinit_install());
        fn join_jobinit_restore() = patches_install::jobinit_restore();
        fn join_writer_start(path: *const u16, t: *mut JoinTables, raw: *const u16, gz: *const u16) -> c_int =
            writer_start_c(path, t, raw, gz);
        fn join_writer_poll() = jobs_write::write_poll();
        fn join_portable(t: *mut JoinTables, out: *mut u8) -> c_int = portable_c(t, out);
        fn join_package_build(t: *mut JoinTables, b: *mut JoinBuf) -> c_int =
            flag(packages_build::build(TablesOut(t), PackageBuf(b)));
        fn join_package_parse(data: *const u8, size: usize, t: *mut JoinTables, why: *mut *const c_char) -> c_int =
            package_parse_c(data, size, t, why);
        fn join_package_build_own(t: *mut JoinTables, b: *mut JoinBuf) -> c_int =
            flag(packages_build::build_own(TablesOut(t), PackageBuf(b)));
        fn join_package_parse_own(data: *const u8, size: usize, t: *mut JoinTables, why: *mut *const c_char) -> c_int =
            package_parse_own_c(data, size, t, why);
        fn join_admit_ai(e: *const JoinEngine) -> c_int = flag(contexts_admit::admit_ai(Engine(e)));
        fn join_admit_md(e: *const JoinEngine) -> c_int = flag(cues_admit::admit_md(Engine(e)));
        fn join_cue_detail(e: *const JoinEngine, cue: usize, out: *mut c_char, cap: usize) =
            cues_admit::cue_detail(Engine(e), cue, slice_mut(out.cast::<u8>(), cap));
    }
    imports {
        fn reader_c() -> Option<extern "C" fn(*const void, *mut void, usize) -> c_int> = "join_read";
        fn tick_dt_c() -> f64 = "gate_tick_dt()";
        fn actor_capacity_c() -> c_uint = "ACTOR_CAPACITY";
        fn shape_records_c() -> c_uint = "SHAPE_RECORDS";
        fn holder_set_c(a: c_uint, w: c_uint) -> c_int = "shape_initialized[a][w].holder != 0";
        fn holders_forget_c() = "(void)memset(shape_initialized, 0, sizeof(shape_initialized))";
        fn keys_forget_c() = "(void)memset((void *)rc_shape_keys, 0, sizeof(rc_shape_keys))";
        fn identity_key_c(runtime: u64) -> u64 = "world_identity_key(runtime, &(unsigned){0})";
        fn key_first_c(key: u64) -> c_int = "rc_shape_key_first(key)";
        fn rebuild_traffic_at_c(tick: i64) = "(void)InterlockedExchange64(&tp_rebuild_tick, (LONG64)tick)";
        fn crash_note_c(text: *const c_char, length: c_int) = "crash_note_write(text, length)";
        fn tables_tick_c(t: *const JoinTables) -> u64 = "t->gate.tick";
        fn tables_game_c(t: *const JoinTables) -> u64 = "t->gate.game";
        fn tables_version_c(t: *const JoinTables) -> u32 = "t->version";
        fn tables_nids_c(t: *const JoinTables) -> u32 = "t->nids";
        fn tables_id_klass_c(t: *const JoinTables, i: u32) -> u32 = "t->ids[i].klass";
        fn tables_id_portable_c(t: *const JoinTables, i: u32) -> u64 = "t->ids[i].portable";
        fn fixture_any_c(t: *const JoinTables) -> c_int = "join_fixture_any(&t->gate)";
        fn fixture_view_c(t: *const JoinTables, a: u32) -> u32 = "t->gate.fixture[a]";
        fn rx_loaded_c() -> c_int = "join_rx.loaded";
        fn rx_admitted_c() -> c_int = "join_rx.admitted";
        fn rx_version_c() -> u32 = "join_rx.t.version";
        fn rx_njobe_c() -> u32 = "join_rx.t.njobe";
        fn ids_count_c() -> u32 = "join_rx.t.nids";
        fn id_runtime_c(i: u32) -> u64 = "join_rx.t.ids[i].runtime";
        fn id_record_bytes_c() -> usize = "sizeof(join_id_rec)";
        fn map_table_c() -> Address = "(unsigned char *)join_rx.idmap";
        fn map_set_c(table: Address) = "(void)(join_rx.idmap = (join_id_rec *)table)";
        fn map_mask_c() -> u32 = "join_rx.idmap_mask";
        fn map_mask_set_c(mask: u32) = "(void)(join_rx.idmap_mask = mask)";
        fn map_runtime_c(s: u32) -> u64 = "join_rx.idmap[s].runtime";
        fn map_klass_c(s: u32) -> u32 = "join_rx.idmap[s].klass";
        fn map_portable_c(s: u32) -> u64 = "join_rx.idmap[s].portable";
        fn map_entry_put_c(s: u32, i: u32) = "(void)(join_rx.idmap[s] = join_rx.t.ids[i])";
        fn imported_bump_c() = "(void)InterlockedIncrement64(&join_rx.imported)";
        fn unmapped_bump_c() = "(void)InterlockedIncrement64(&join_rx.unmapped)";
        fn mapped_saved_bump_c() = "(void)InterlockedIncrement64(&join_rx.mapped_saved)";
        fn mapped_created_bump_c() = "(void)InterlockedIncrement64(&join_rx.mapped_created)";
        fn created_failed_bump_c() = "(void)InterlockedIncrement64(&join_rx.created_failures)";
        fn set_full_bump_c() = "(void)InterlockedIncrement64(&join_rx.unmapped_set_full)";
        fn unmapped_claim_c(s: u32, runtime: u64) -> i64 =
            "InterlockedCompareExchange64(&join_rx.unmapped_ids[s], (LONG64)runtime, 0)";
        fn unmapped_at_c(s: u32) -> u64 = "(uint64_t)join_rx.unmapped_ids[s]";
        fn named_claim_c(s: u32, runtime: u64) -> i64 =
            "InterlockedCompareExchange64(&join_rx.named_ids[s], (LONG64)runtime, 0)";
        fn named_at_c(s: u32) -> u64 = "(uint64_t)join_rx.named_ids[s]";
        fn named_saved_at_c(s: u32) -> u64 = "join_rx.named_saved[s]";
        fn named_saved_set_c(s: u32, saved: u64) = "(void)(join_rx.named_saved[s] = saved)";
        fn named_found_bump_c() = "(void)InterlockedIncrement64(&join_rx.named_found)";
        fn named_begin_c(due: u32) = "(void)(join_rx.named_due = due, join_rx.named_back = 0)";
        fn named_back_bump_c() = "(void)++join_rx.named_back";
        fn jobe_hold_c() = "join_jobe_hold()";
        fn created_ready_c() -> c_int = "created_enabled() && created_live && created_by_runtime && created_by_id";
        fn created_lock_c() = "AcquireSRWLockExclusive(&created_lock)";
        fn created_unlock_c() = "ReleaseSRWLockExclusive(&created_lock)";
        fn created_live_add_c(runtime: u64, id: u64, tick: u32) -> c_int = "created_live_add(runtime, id, tick)";
        fn created_generation_bump_c() = "(void)InterlockedIncrement64(&world_created_generation)";
        fn snapshot_configured_c() -> c_int = "snapshot_configured";
        fn probe_roles_on_c() -> c_int = "join_probe_roles_on";
        fn flag_probe_roles_c() -> u32 = "JOIN_FLAG_PROBE_ROLES";
        fn fixture_actor_saved_c(a: u32) -> u64 = "snapshot_actors[a].saved";
        fn view_name_c(view: u32) -> CText = "snapshot_view_name(view)";
        fn row_count_c() -> u32 = "join_rx.nrows";
        fn row_text_c(i: u32) -> CText = "join_rx.rows[i]";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn cap_armed_c() -> c_int = "join_cap.state == JOIN_ARMED";
        fn cap_tick_c() -> u64 = "join_cap.tick";
        fn issued_c() -> u64 = "stats.issued";
        fn cap_lua_free_c() = "free(join_cap.lua)";
        fn cap_lua_store_c(copy: *mut c_char, length: usize, lines: u32) =
            "(void)(join_cap.lua = copy, join_cap.lua_len = length, join_cap.nlua = lines)";
        fn rx_based_c() -> c_int = "join_rx.based";
        fn rx_base_tick_c() -> u64 = "join_rx.t.gate.tick";
        fn rx_handover_c() -> u64 = "join_rx.handover";
        fn rx_handover_set_c(tick: u64) = "(void)(join_rx.handover = tick)";
        fn replay_until_set_c(tick: u64) = "(void)(noct_join_replay_until = tick)";
        fn proposal_any_c() -> CText = "(const char *)gate_proposal_any";
        fn engine_ctx_vtable_c(e: *const JoinEngine) -> usize = "e->ctx_vtable";
        fn engine_cue_vtable_c(e: *const JoinEngine) -> usize = "e->cue_vtable";
        fn engine_ctx_head_c(e: *const JoinEngine) -> usize = "e->ctx_head";
        fn engine_ctx_tail_c(e: *const JoinEngine) -> usize = "e->ctx_tail";
        fn fault_c() -> *mut c_char = "join_fault";
        fn fault_bytes_c() -> usize = "sizeof(join_fault)";
        fn join_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "join_key(runtime, klass)";
        fn join_script_c(ctx: usize) -> u64 = "join_script(ctx)";
        fn items_read_c(begin: usize, items: *mut usize, bytes: u32) -> c_int =
            "join_read((const void *)begin, items, bytes)";
        fn cue_path_c(vtable: usize, s: usize, text: *mut c_char, capacity: usize, key: &mut u64) -> c_int =
            "({ cue_path p; const int found = cue_path_with(join_read, vtable, s, text, capacity, &p); if (found) { *key = p.key; } else { char why[sizeof(join_fault)]; cue_path_text(&p, why, sizeof(why)); (void)join_note(\"%s\", why); } found; })";
        fn tables_modules_clear_c(t: *mut JoinTables) =
            "(void)(free(t->modules), t->modules = NULL, t->modules_len = 0, t->nmodules = 0)";
        fn tables_modules_bump_c(t: *mut JoinTables) = "(void)++t->nmodules";
        fn tables_modules_set_c(t: *mut JoinTables, data: *mut c_char, length: usize) =
            "(void)(t->modules = data, t->modules_len = length)";
        fn tables_unsupported_set_c(t: *mut JoinTables, bad: u32) = "(void)(t->gate.unsupported = bad)";
        fn tables_ncuei_c(t: *mut JoinTables) -> u32 = "t->ncuei";
        fn tables_ncuei_set_c(t: *mut JoinTables, count: u32) = "(void)(t->ncuei = count)";
        fn tables_cuei_c(t: *mut JoinTables) -> *mut CueiRecord = "t->cuei";
        fn tables_cuei_grow_c(t: *mut JoinTables, cap: &mut u32) -> c_int =
            "join_grow((void **)&t->cuei, &t->ncuei, cap, sizeof(*t->cuei))";
        fn engine_director_c(e: *const JoinEngine) -> Address = "e->director";
        fn engine_scheduler_c(e: *const JoinEngine) -> Address = "e->scheduler";
        fn engine_md_seq_c(e: *const JoinEngine) -> Address = "(unsigned char *)e->md_seq";
        fn engine_erase_c(e: *const JoinEngine, header: usize, node: usize) =
            "({ void *next = NULL; (void)e->erase((void *)header, &next, (void *)node); })";
        fn engine_insert_c(e: *const JoinEngine, header: usize, due: f64, ctx: usize) -> usize =
            "({ void *out = NULL; (void)e->insert((void *)header, &out, &due, &ctx); (uintptr_t)out; })";
        fn rx_count_at_c(which: u32) -> *mut u64 =
            "({ uint64_t *const at[] = {&join_rx.ctx_missing, &join_rx.ctx_extra, &join_rx.ctx_ambiguous, &join_rx.wake_applied, &join_rx.wake_missing, &join_rx.wake_erased, &join_rx.vec_applied, &join_rx.vec_missing, &join_rx.mask_cleared, &join_rx.md_applied, &join_rx.md_missing, &join_rx.md_extra, &join_rx.md_dropped, &join_rx.md_ambiguous, &join_rx.md_activation_fixed, &join_rx.md_activation_far, &join_rx.md_diff[0], &join_rx.md_diff[1], &join_rx.md_diff[2], &join_rx.md_diff[3]}; at[which]; })";
        fn rx_mode_c() -> c_int = "join_rx.mode";
        fn rx_tables_c() -> *const JoinTables = "&join_rx.t";
        fn fail_rx_c(why: c_uint, detail: *const c_char) -> c_int = "join_fail_rx(why, detail)";
        fn rx_row_room_c() -> *mut c_char = "join_rx.nrows >= JOIN_ROWS ? NULL : join_rx.rows[join_rx.nrows]";
        fn rx_row_bytes_c() -> usize = "sizeof(join_rx.rows[0])";
        fn rx_row_done_c() = "(void)++join_rx.nrows";
        fn join_script_name_c(ctx: usize, name: *mut c_char) -> c_int = "join_script_name(ctx, name)";
        fn tables_md_read_c(t: *const JoinTables) -> *const MdRecord = "t->md";
        fn tables_gate_vec_index_read_c(t: *const JoinTables) -> u32 = "t->gate.vec_index";
        fn tables_gate_md_seq_read_c(t: *const JoinTables) -> u32 = "t->gate.md_seq";
        fn gate_fixture_count_c(g: *const JoinGate) -> u32 = "(uint32_t)(sizeof(g->fixture) / sizeof(g->fixture[0]))";
        fn gate_fixture_c(g: *const JoinGate, a: u32) -> u32 = "g->fixture[a]";
        fn fault_used_c() -> usize = "strlen(join_fault)";
        fn tables_ctx_push_c(t: *mut JoinTables, cap: &mut u32, r: &CtxRecord) -> c_int =
            "JOIN_PUSH(t->ctx, t->nctx, *cap, *r)";
        fn tables_nctx_c(t: *mut JoinTables) -> u32 = "t->nctx";
        fn tables_ctx_c(t: *mut JoinTables) -> *mut CtxRecord = "t->ctx";
        fn tables_gate_ctx_set_c(t: *mut JoinTables, count: u32, ambiguous: u32) =
            "(void)(t->gate.ctx_count = count, t->gate.ambiguous = ambiguous)";
        fn tables_wake_push_c(t: *mut JoinTables, cap: &mut u32, r: &WakeRecord) -> c_int =
            "JOIN_PUSH(t->wake, t->nwake, *cap, *r)";
        fn tables_nwake_c(t: *mut JoinTables) -> u32 = "t->nwake";
        fn tables_gate_wake_set_c(t: *mut JoinTables, count: u32) = "(void)(t->gate.wake_count = count)";
        fn tables_gate_vec_index_set_c(t: *mut JoinTables, index: u32) = "(void)(t->gate.vec_index = index)";
        fn tables_vec_push_c(t: *mut JoinTables, cap: &mut u32, r: &VecRecord) -> c_int =
            "JOIN_PUSH(t->vec, t->nvec, *cap, *r)";
        fn tables_gate_vec_set_c(t: *mut JoinTables, v: u32, count: u32) =
            "(void)(v ? (t->gate.vec1 = count) : (t->gate.vec0 = count))";
        fn tables_md_push_c(t: *mut JoinTables, cap: &mut u32, r: &MdRecord) -> c_int =
            "JOIN_PUSH(t->md, t->nmd, *cap, *r)";
        fn tables_nmd_c(t: *mut JoinTables) -> u32 = "t->nmd";
        fn tables_gate_md_seq_set_c(t: *mut JoinTables, sequence: u32) = "(void)(t->gate.md_seq = sequence)";
        fn tables_gate_md_void_bump_c(t: *mut JoinTables) = "(void)++t->gate.md_void";
        fn tables_gate_md_count_set_c(t: *mut JoinTables, count: u32) = "(void)(t->gate.md_count = count)";
        fn tables_gate_md_lists_set_c(t: *mut JoinTables, release: u32, queued: u32) =
            "(void)(t->gate.md_release = release, t->gate.md_queued = queued)";
        fn tables_ids_push_c(t: *mut JoinTables, cap: &mut u32, r: &IdRecord) -> c_int =
            "JOIN_PUSH(t->ids, t->nids, *cap, *r)";
        fn tables_nids_out_c(t: *mut JoinTables) -> u32 = "t->nids";
        fn tables_ids_c(t: *mut JoinTables) -> *mut IdRecord = "t->ids";
        fn tables_gate_created_live_set_c(t: *mut JoinTables, count: u32) = "(void)(t->gate.created_live = count)";
        fn tables_gate_identities_set_c(t: *mut JoinTables, count: u32, generation: u64) =
            "(void)(t->gate.identities = count, t->gate.created_generation = generation)";
        fn tables_gone_push_c(t: *mut JoinTables, cap: &mut u32, r: &GoneRecord) -> c_int =
            "JOIN_PUSH(t->gone, t->ngone, *cap, *r)";
        fn tables_ngone_c(t: *mut JoinTables) -> u32 = "t->ngone";
        fn tables_gone_c(t: *mut JoinTables) -> *mut GoneRecord = "t->gone";
        fn identities_present_c() -> c_int = "world_identities != NULL";
        fn identities_capacity_c() -> u32 = "WORLD_IDENTITY_CAPACITY";
        fn identity_runtime_c(i: u32) -> u64 = "world_identities[i].runtime";
        fn identity_saved_c(i: u32) -> u64 = "world_identities[i].saved";
        fn created_listed_c() -> c_int = "created_enabled() && created_live";
        fn created_lock_shared_c() = "AcquireSRWLockShared(&created_lock)";
        fn created_unlock_shared_c() = "ReleaseSRWLockShared(&created_lock)";
        fn created_count_c() -> u32 = "created_live_count";
        fn created_runtime_c(i: u32) -> u64 = "created_live[i].runtime";
        fn created_id_c(i: u32) -> u64 = "created_live[i].created";
        fn created_captured_c(i: u32) -> c_int = "created_live[i].captured != 0";
        fn created_generation_c() -> u64 = "(uint64_t)InterlockedCompareExchange64(&world_created_generation, 0, 0)";
        fn census_ready_c() -> c_int = "world_hash_items != NULL";
        fn census_rows_c() -> u32 = "world_hash_count + world_hash_created_count";
        fn census_saved_c(i: u32) -> u64 = "world_hash_item_at(i)->saved";
        fn census_runtime_c(i: u32) -> u64 = "world_hash_item_at(i)->runtime";
        fn rx_ids_table_c() -> Address = "(unsigned char *)join_rx.t.ids";
        fn rx_id_klass_c(i: u32) -> u32 = "join_rx.t.ids[i].klass";
        fn rx_id_pad_c(i: u32) -> u32 = "join_rx.t.ids[i].pad";
        fn rx_id_portable_c(i: u32) -> u64 = "join_rx.t.ids[i].portable";
        fn rx_ngone_c() -> u32 = "join_rx.t.ngone";
        fn rx_gone_first_c() -> Address = "(unsigned char *)&join_rx.t.gone[0].portable";
        fn rid_set_c() -> c_int = "rid_mode == RID_SET";
        fn evq_next_c(node: Address) -> Address = "join_evq_next(node)";
        fn rx_ncuei_c() -> u32 = "join_rx.t.ncuei";
        fn rx_cuei_ordinal_c(i: u32) -> u32 = "join_rx.t.cuei[i].ordinal";
        fn rx_cuei_runtime_c(i: u32) -> u64 = "join_rx.t.cuei[i].runtime";
        fn armed_world_identities_c() -> c_int = "world_identity_installed != 0";
        fn armed_created_identities_c() -> c_int = "created_armed != 0";
        fn armed_portable_created_c() -> c_int = "world_portable_created != 0";
        fn armed_runtime_ids_c() -> c_int = "rid_mode != 0";
        fn armed_ai_wait_rng_c() -> c_int = "ai_wait_armed != 0";
        fn armed_md_resume_rng_c() -> c_int = "md_resume_armed != 0";
        fn armed_ai_schedule_c() -> c_int = "ai_sched_armed != 0";
        fn armed_boot_hold_c() -> c_int = "boot_hold_armed != 0";
        fn armed_md_timed_rng_c() -> c_int = "md_timed_armed != 0";
        fn armed_script_rng_c() -> c_int = "script_rng_armed != 0";
        fn armed_find_order_c() -> c_int = "find_order_armed != 0";
        fn armed_region_rng_c() -> c_int = "region_rng_armed != 0";
        fn armed_spawn_rng_c() -> c_int = "spawn_rng_armed != 0";
        fn armed_gravidar_deadlines_c() -> c_int = "gdl_armed != 0";
        fn armed_speech_time_c() -> c_int = "speech_time_armed != 0";
        fn armed_event_order_c() -> c_int = "event_order_armed != 0";
        fn armed_event_rng_c() -> c_int = "event_rng_armed != 0";
        fn armed_attention_c() -> c_int = "attention_installed != 0";
        fn armed_nav_c() -> c_int = "nav_installed != 0";
        fn armed_nav_cadence_c() -> c_int = "nav_cadence_installed != 0";
        fn armed_nav_player_c() -> c_int = "nav_player_installed != 0";
        fn armed_nav_octree_c() -> c_int = "noct_installed != 0";
        fn armed_nav_mesh_c() -> c_int = "nmesh_installed != 0";
        fn armed_mass_traffic_c() -> c_int = "mt_installed != 0";
        fn armed_character_play_c() -> c_int = "cplay_installed != 0";
        fn armed_region_camera_c() -> c_int = "rc_installed != 0";
        fn armed_view_points_c() -> c_int = "view_installed != 0";
        fn armed_travel_c() -> c_int = "travel_installed != 0";
        fn armed_path_parallel_c() -> c_int = "ppar_installed != 0";
        fn armed_travel_snapshot_c() -> c_int = "tsnap_installed != 0";
        fn armed_path_determinism_c() -> c_int = "path_det_mask != 0";
        fn armed_pilot_c() -> c_int = "pilot_armed != 0";
        fn armed_bullet_cadence_c() -> c_int = "bullet_cadence_installed != 0";
        fn armed_speak_timer_c() -> c_int = "speak_timer_installed != 0";
        fn armed_render_rng_c() -> c_int = "render_rng_installed != 0";
        fn armed_weapon_fire_c() -> c_int = "wfire_installed != 0";
        fn armed_engine_rng_c() -> c_int = "erng_installed != 0";
        fn armed_build_rng_c() -> c_int = "brng_installed != 0";
        fn armed_ship_sound_c() -> c_int = "ss_installed != 0";
        fn armed_player_timer_c() -> c_int = "pt_installed != 0";
        fn armed_hazard_check_c() -> c_int = "hzc_installed != 0";
        fn armed_warp_rng_c() -> c_int = "wr_installed != 0";
        fn armed_tempzone_order_c() -> c_int = "tz_installed != 0";
        fn armed_gravidar_wide_c() -> c_int = "gwide_active != 0";
        fn armed_ui_lazy_c() -> c_int = "ul_installed != 0";
        fn armed_portable_math_c() -> c_int = "pmath_installed != 0";
        fn armed_exact_reciprocal_c() -> c_int = "xrcp_installed != 0";
        fn armed_fp_env_c() -> c_int = "fpenv_installed != 0";
        fn armed_decimal_c() -> c_int = "pdec_installed != 0";
        fn armed_path_budget_c() -> c_int = "pbud_installed != 0";
        fn armed_path_transforms_c() -> c_int = "ptf_installed != 0";
        fn armed_body_pose_c() -> c_int = "bpose_installed != 0";
        fn armed_loadout_order_c() -> c_int = "ll_installed != 0";
        fn armed_order_canon_c() -> c_int = "oc_installed != 0";
        fn armed_pick_order_c() -> c_int = "po_installed != 0";
        fn armed_macro_arena_c() -> c_int = "ma_installed != 0";
        fn armed_economy_load_c() -> c_int = "eco_installed != 0";
        fn armed_physics_trace_c() -> c_int = "ptrace_installed != 0";
        fn armed_shape_order_c() -> c_int = "sorder_installed != 0";
        fn armed_radar_c() -> c_int = "radar_installed != 0";
        fn armed_gravidar_c() -> c_int = "gravidar_installed != 0";
        fn armed_interrupt_c() -> c_int = "interrupt_installed || interrupt_event_installed";
        fn armed_ai_c() -> c_int = "ai_seeded != 0";
        fn armed_agent_c() -> c_int = "agent_seeded != 0";
        fn armed_ship_c() -> c_int = "ship_seeded != 0";
        fn armed_weapon_c() -> c_int = "weapon_seeded != 0";
        fn armed_params_c() -> c_int = "params_installed != 0";
        fn armed_velocity_c() -> c_int = "velocity_installed != 0";
        fn armed_shape_c() -> c_int = "shape_installed != 0";
        fn armed_bullet_c() -> c_int = "bullet_installed != 0";
        fn armed_death_c() -> c_int = "death_installed != 0";
        fn armed_flight_c() -> c_int = "flight_installed != 0";
        fn armed_spline_c() -> c_int = "spline_installed != 0";
        fn wide_length_c(path: *const u16) -> usize = "wcslen(path)";
        fn sha_context_bytes_c() -> usize = "sizeof(lockstep_sha256_ctx)";
        fn sha_init_c(c: *mut c_void) = "lockstep_sha256_init((lockstep_sha256_ctx *)c)";
        fn sha_update_c(c: *mut c_void, data: *const u8, length: usize) =
            "lockstep_sha256_update((lockstep_sha256_ctx *)c, data, length)";
        fn sha_final_c(c: *mut c_void, out: *mut u8) = "lockstep_sha256_final((lockstep_sha256_ctx *)c, out)";
        fn gzip_c(input: *const u8, n: usize, threads: u32, data: *mut *mut u8, size: *mut usize) -> c_int =
            "({ gzd_out z; const int done = gzd_gzip(input, n, threads, &z); *data = z.data; *size = z.size; done; })";
        fn kept_count_c() -> u32 = "join_bootev_n";
        fn kept_source_c(i: u32) -> Address = "join_bootev_items[i].source";
        fn kept_event_c(i: u32) -> Address = "join_bootev_items[i].event";
        fn kept_time_c(i: u32) -> f64 = "join_bootev_items[i].time";
        fn kept_clear_c() =
            "(void)(free(join_bootev_items), join_bootev_items = NULL, join_bootev_n = join_bootev_cap = 0)";
        fn reposted_bump_c() = "(void)++join_bootev_reposted";
        fn rx_game_c() -> u64 = "join_rx.t.gate.game";
        fn rx_evqt_c(count: &mut u32) -> *const EvqtRecord = "(*count = join_rx.t.nevqt, join_rx.t.evqt)";
        fn evqt_rebuilt_c(class: u32) -> c_int = "join_evqt_is_rebuilt(class)";
        fn schedule_count_at_c() -> Address = "join_evq_at(JOIN_EVQ_COUNT)";
        fn schedule_leftmost_at_c() -> Address = "join_evq_at(JOIN_EVQ_LEFT)";
        fn standin_vtable_c() -> Address = "(unsigned char *)join_bootev_standin_vt";
        fn standin_new_c() -> Address =
            "({ void **standin = calloc(1, 0x40); if (standin) { standin[0] = (void *)join_bootev_standin_vt; } (unsigned char *)standin; })";
        fn standin_free_c(standin: Address) = "free(standin)";
        fn kept_push_c(source: Address, event: Address, time: f64) -> c_int =
            "JOIN_PUSH(join_bootev_items, join_bootev_n, join_bootev_cap, ((join_bootev_item){source, event, time}))";
        fn bootev_native_c() -> c_int = "join_bootev_fn == join_bootev_native";
        fn queue_flush_c() = "((void (*)(void))(void *)(X4P(JOIN_BOOTEV_FLUSH)))()";
        fn attn_seen_count_c() -> u32 = "join_attn_nseen";
        fn attn_seen_at_c(i: u32) -> Address = "join_attn_seen[i]";
        fn attn_seen_restart_c() = "(void)(join_attn_nseen = 0)";
        fn attn_seen_push_c(event: Address) -> c_int = "JOIN_PUSH(join_attn_seen, join_attn_nseen, join_attn_seencap, event)";
        fn attn_seen_sort_c() = "qsort(join_attn_seen, join_attn_nseen, sizeof(*join_attn_seen), join_attn_ptr_cmp)";
        fn attn_seen_free_c() =
            "(void)(free(join_attn_seen), join_attn_seen = NULL, join_attn_nseen = join_attn_seencap = 0)";
        fn event_destroy_c(event: Address) = "join_event_destroy(event)";
        fn event_post_c(source: Address, event: Address, time: f64) = "join_evqt_post(source, event, time, 0)";
        fn writer_clear_c() = "(void)memset(&join_writer, 0, sizeof(join_writer))";
        fn writer_path_c() -> *mut u16 = "join_writer.path";
        fn writer_raw_c() -> *mut u16 = "join_writer.raw";
        fn writer_gz_c() -> *mut u16 = "join_writer.gz";
        fn writer_tables_take_c(t: *mut JoinTables) = "(void)(join_writer.t = *t, join_writer.has_tables = 1)";
        fn writer_raw_mark_c() = "(void)(join_writer.has_raw = 1)";
        fn writer_has_tables_c() -> c_int = "join_writer.has_tables";
        fn writer_has_raw_c() -> c_int = "join_writer.has_raw";
        fn writer_save_sha_c() -> *mut u8 = "join_writer.save_sha";
        fn writer_save_bytes_c() -> *mut u64 = "&join_writer.save_bytes";
        fn writer_tables_save_set_c() =
            "(void)(memcpy(join_writer.t.save_sha, join_writer.save_sha, 32), join_writer.t.save_bytes = join_writer.save_bytes)";
        fn writer_package_build_c(data: *mut *mut u8, size: *mut usize) -> c_int =
            "({ join_buf out = {0}; const int built = join_package_build(&join_writer.t, &out); *data = out.data; *size = out.size; built; })";
        fn writer_portable_take_c() = "(void)memcpy(join_writer.portable, join_writer.t.gate.portable, 16)";
        fn writer_tables_free_c() = "(void)(join_tables_free(&join_writer.t), join_writer.has_tables = 0)";
        fn writer_data_set_c(data: *mut u8, size: usize) = "(void)(join_writer.data = data, join_writer.size = size)";
        fn writer_data_c() -> *mut u8 = "join_writer.data";
        fn writer_size_c() -> usize = "join_writer.size";
        fn writer_sha_c() -> *mut u8 = "join_writer.sha";
        fn writer_done_set_c(done: i32) = "(void)InterlockedExchange(&join_writer.done, (LONG)done)";
        fn writer_done_now_c() -> i32 = "(int32_t)InterlockedCompareExchange(&join_writer.done, 0, 0)";
        fn writer_done_c() -> i32 = "(int32_t)join_writer.done";
        fn writer_data_free_c() = "(void)(free(join_writer.data), join_writer.data = NULL)";
        fn writer_address_c() -> Address = "(unsigned char *)&join_writer";
        fn cap_writing_c() -> c_int = "join_cap.state == JOIN_WRITING";
        fn cap_package_take_c() =
            "(void)(memcpy(join_cap.package_sha, join_writer.sha, 32), join_cap.package_bytes = join_writer.size, memcpy(join_cap.portable, join_writer.portable, 16))";
        fn cap_save_take_c() =
            "(void)(memcpy(join_cap.save_sha, join_writer.save_sha, 32), join_cap.save_bytes = join_writer.save_bytes)";
        fn cap_done_c() = "(void)(join_cap.state = JOIN_DONE)";
        fn tables_ctx_read_c(t: *const JoinTables) -> *const CtxRecord = "t->ctx";
        fn tables_nctx_read_c(t: *const JoinTables) -> u32 = "t->nctx";
        fn tables_wake_read_c(t: *const JoinTables) -> *const WakeRecord = "t->wake";
        fn tables_nwake_read_c(t: *const JoinTables) -> u32 = "t->nwake";
        fn tables_vec_read_c(t: *const JoinTables) -> *const VecRecord = "t->vec";
        fn tables_nvec_read_c(t: *const JoinTables) -> u32 = "t->nvec";
        fn tables_nmd_read_c(t: *const JoinTables) -> u32 = "t->nmd";
        fn md_sorted_c(t: *const JoinTables) -> *mut MdRecord =
            "({ join_md_rec *s = t->nmd ? malloc(t->nmd * sizeof(*s)) : NULL; if (s) { memcpy(s, t->md, t->nmd * sizeof(*s)); qsort(s, t->nmd, sizeof(*s), join_md_order); } s; })";
        fn md_sorted_free_c(records: *mut MdRecord) = "free(records)";
        fn tables_health_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nhealth, *bytes = (size_t)t->nhealth * sizeof(*t->health), (const unsigned char *)t->health)";
        fn tables_pose_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->npose, *bytes = (size_t)t->npose * sizeof(*t->pose), (const unsigned char *)t->pose)";
        fn tables_shield_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nshield, *bytes = (size_t)t->nshield * sizeof(*t->shield), (const unsigned char *)t->shield)";
        fn tables_nav_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nnav, *bytes = (size_t)t->nnav * sizeof(*t->nav), (const unsigned char *)t->nav)";
        fn tables_attn_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nattn, *bytes = (size_t)t->nattn * sizeof(*t->attn), (const unsigned char *)t->attn)";
        fn tables_keys_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nkeys, *bytes = (size_t)t->nkeys * sizeof(*t->keys), (const unsigned char *)t->keys)";
        fn tables_path_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->npath, *bytes = (size_t)t->npath * sizeof(*t->path), (const unsigned char *)t->path)";
        fn tables_region_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nregion, *bytes = (size_t)t->nregion * sizeof(*t->region), (const unsigned char *)t->region)";
        fn tables_flight_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nflight, *bytes = (size_t)t->nflight * sizeof(*t->flight), (const unsigned char *)t->flight)";
        fn tables_spline_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nspline, *bytes = (size_t)t->nspline * sizeof(*t->spline), (const unsigned char *)t->spline)";
        fn tables_agent_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nagent, *bytes = (size_t)t->nagent * sizeof(*t->agent), (const unsigned char *)t->agent)";
        fn tables_route_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nroute, *bytes = (size_t)t->nroute * sizeof(*t->route), (const unsigned char *)t->route)";
        fn tables_param_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nparam, *bytes = (size_t)t->nparam * sizeof(*t->param), (const unsigned char *)t->param)";
        fn tables_dock_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->ndock, *bytes = (size_t)t->ndock * sizeof(*t->dock), (const unsigned char *)t->dock)";
        fn tables_steer_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nsteer, *bytes = (size_t)t->nsteer * sizeof(*t->steer), (const unsigned char *)t->steer)";
        fn tables_steerpt_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->nsteerpt, *bytes = (size_t)t->nsteerpt * sizeof(*t->steerpt), (const unsigned char *)t->steerpt)";
        fn tables_gravn_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->ngravn, *bytes = (size_t)t->ngravn * sizeof(*t->gravn), (const unsigned char *)t->gravn)";
        fn tables_jobe_view_c(t: *const JoinTables, count: &mut u32, bytes: &mut usize) -> *const u8 =
            "(*count = t->njobe, *bytes = (size_t)t->njobe * sizeof(*t->jobe), (const unsigned char *)t->jobe)";
        fn tables_nsolver_c(t: *const JoinTables) -> u32 = "t->nsolver";
        fn tables_solver_portable_c(t: *const JoinTables, i: u32) -> u64 = "t->solver[i].portable";
        fn tables_solver_kind_c(t: *const JoinTables, i: u32) -> u32 = "t->solver[i].kind";
        fn tables_ngrav_c(t: *const JoinTables) -> u32 = "t->ngrav";
        fn tables_ngravc_c(t: *const JoinTables) -> u32 = "t->ngravc";
        fn tables_ngravs_c(t: *const JoinTables) -> u32 = "t->ngravs";
        fn tables_grav_portable_c(t: *const JoinTables, i: u32) -> u64 = "t->grav[i].portable";
        fn tables_grav_kind_c(t: *const JoinTables, i: u32) -> u32 = "t->grav[i].kind";
        fn tables_grav_contacts_c(t: *const JoinTables, i: u32, bytes: &mut usize) -> *const u8 =
            "(*bytes = sizeof(t->grav[i].count), (const unsigned char *)t->grav[i].count)";
        fn tables_nsplm_c(t: *const JoinTables) -> u32 = "t->nsplm";
        fn tables_nsplme_c(t: *const JoinTables) -> u32 = "t->nsplme";
        fn tables_nsplmseg_c(t: *const JoinTables) -> u32 = "t->nsplmseg";
        fn tables_splm_portable_c(t: *const JoinTables, i: u32) -> u64 = "t->splm[i].portable";
        fn tables_splm_entries_c(t: *const JoinTables, i: u32) -> *const u8 = "(const unsigned char *)t->splm[i].entries";
        fn tables_splm_requests_c(t: *const JoinTables, i: u32) -> u32 = "t->splm[i].requests";
        fn tables_splm_segments_c(t: *const JoinTables, i: u32) -> *const u8 = "(const unsigned char *)t->splm[i].segments";
        fn tables_splm_pairs_c(t: *const JoinTables, i: u32) -> *const u8 = "(const unsigned char *)t->splm[i].pairs";
        fn tables_ngravp_c(t: *const JoinTables) -> u32 = "t->ngravp";
        fn tables_gravp_portable_c(t: *const JoinTables, i: u32) -> u64 = "t->gravp[i].portable";
        fn tables_gravp_view_c(t: *const JoinTables, i: u32) -> *const u8 = "(const unsigned char *)&t->gravp[i].rel";
        fn tables_ngravq_c(t: *const JoinTables) -> u32 = "t->ngravq";
        fn sections_count_c() -> u32 = "JOIN_SECTIONS(JOIN_PACKAGE_VERSION)";
        fn gate_record_bytes_c() -> usize = "sizeof(join_gate_rec)";
        fn tables_clear_c(t: *mut JoinTables) = "(void)memset(t, 0, sizeof(*t))";
        fn tables_header_set_c(t: *mut JoinTables, sha: *const u8, save_bytes: u64, flags: u32, version: u32) =
            "(void)(memcpy(t->save_sha, sha, 32), t->save_bytes = save_bytes, t->flags = flags, t->version = version)";
        fn tables_gate_set_c(t: *mut JoinTables, payload: *const u8) =
            "(void)memcpy(&t->gate, payload, sizeof(t->gate))";
        fn hold_modules_text_c(t: *mut JoinTables, block: *mut u8, length: usize, lines: u32) =
            "(void)(t->modules = (char *)block, t->modules_len = length, t->nmodules = lines)";
        fn hold_lua_text_c(t: *mut JoinTables, block: *mut u8, length: usize, lines: u32) =
            "(void)(t->lua = (char *)block, t->lua_len = length, t->nlua = lines)";
        fn records_health_c(t: *mut JoinTables, count: &mut u32) -> *const HealthRecord = "(*count = t->nhealth, t->health)";
        fn records_pose_c(t: *mut JoinTables, count: &mut u32) -> *const PoseRecord = "(*count = t->npose, t->pose)";
        fn records_shield_c(t: *mut JoinTables, count: &mut u32) -> *const ShieldRecord = "(*count = t->nshield, t->shield)";
        fn records_nav_c(t: *mut JoinTables, count: &mut u32) -> *const NavRecord = "(*count = t->nnav, t->nav)";
        fn records_attn_c(t: *mut JoinTables, count: &mut u32) -> *const AttnRecord = "(*count = t->nattn, t->attn)";
        fn records_keys_c(t: *mut JoinTables, count: &mut u32) -> *const KeyRecord = "(*count = t->nkeys, t->keys)";
        fn records_region_c(t: *mut JoinTables, count: &mut u32) -> *const RegionRecord = "(*count = t->nregion, t->region)";
        fn records_flight_c(t: *mut JoinTables, count: &mut u32) -> *const FlightRecord = "(*count = t->nflight, t->flight)";
        fn records_dock_c(t: *mut JoinTables, count: &mut u32) -> *const DockRecord = "(*count = t->ndock, t->dock)";
        fn records_agent_c(t: *mut JoinTables, count: &mut u32) -> *const AgentRecord = "(*count = t->nagent, t->agent)";
        fn records_viewf_c(t: *mut JoinTables, count: &mut u32) -> *const ViewfRecord = "(*count = t->nviewf, t->viewf)";
        fn records_viewp_c(t: *mut JoinTables, count: &mut u32) -> *const ViewpRecord = "(*count = t->nviewp, t->viewp)";
        fn records_shoot_c(t: *mut JoinTables, count: &mut u32) -> *const ShootRecord = "(*count = t->nshoot, t->shoot)";
        fn records_attk_c(t: *mut JoinTables, count: &mut u32) -> *const AttkRecord = "(*count = t->nattk, t->attk)";
        fn records_livef_c(t: *mut JoinTables, count: &mut u32) -> *const LivefRecord = "(*count = t->nlivef, t->livef)";
        fn records_spec_c(t: *mut JoinTables, count: &mut u32) -> *const SpecRecord = "(*count = t->nspec, t->spec)";
        fn records_navc_c(t: *mut JoinTables, count: &mut u32) -> *const NavcRecord = "(*count = t->nnavc, t->navc)";
        fn records_jobs_c(t: *mut JoinTables, count: &mut u32) -> *const JobsRecord = "(*count = t->njobs, t->jobs)";
        fn records_gone_c(t: *mut JoinTables, count: &mut u32) -> *const GoneRecord = "(*count = t->ngone, t->gone)";
        fn records_body_c(t: *mut JoinTables, count: &mut u32) -> *const BodyRecord = "(*count = t->nbody, t->body)";
        fn records_bupd_c(t: *mut JoinTables, count: &mut u32) -> *const BupdRecord = "(*count = t->nbupd, t->bupd)";
        fn records_ldc_c(t: *mut JoinTables, count: &mut u32) -> *const LdcRecord = "(*count = t->nldc, t->ldc)";
        fn records_navt_c(t: *mut JoinTables, count: &mut u32) -> *const NavtRecord = "(*count = t->nnavt, t->navt)";
        fn records_nmesh_c(t: *mut JoinTables, count: &mut u32) -> *const NmeshRecord = "(*count = t->nnmesh, t->nmesh)";
        fn records_agtt_c(t: *mut JoinTables, count: &mut u32) -> *const AgttRecord = "(*count = t->nagtt, t->agtt)";
        fn records_agcb_c(t: *mut JoinTables, count: &mut u32) -> *const AgcbRecord = "(*count = t->nagcb, t->agcb)";
        fn records_pbnk_c(t: *mut JoinTables, count: &mut u32) -> *const PbnkRecord = "(*count = t->npbnk, t->pbnk)";
        fn records_pend_c(t: *mut JoinTables, count: &mut u32) -> *const PendRecord = "(*count = t->npend, t->pend)";
        fn records_gravb_c(t: *mut JoinTables, count: &mut u32) -> *const GravbRecord = "(*count = t->ngravb, t->gravb)";
        fn records_viewl_c(t: *mut JoinTables, count: &mut u32) -> *const ViewlRecord = "(*count = t->nviewl, t->viewl)";
        fn records_ikv_c(t: *mut JoinTables, count: &mut u32) -> *const IkvRecord = "(*count = t->nikv, t->ikv)";
        fn records_rcnt_c(t: *mut JoinTables, count: &mut u32) -> *const RcntRecord = "(*count = t->nrcnt, t->rcnt)";
        fn records_ecos_c(t: *mut JoinTables, count: &mut u32) -> *const EcosRecord = "(*count = t->necos, t->ecos)";
        fn records_shpw_c(t: *mut JoinTables, count: &mut u32) -> *const ShpwRecord = "(*count = t->nshpw, t->shpw)";
        fn records_trdn_c(t: *mut JoinTables, count: &mut u32) -> *const TrdnRecord = "(*count = t->ntrdn, t->trdn)";
        fn records_npca_c(t: *mut JoinTables, count: &mut u32) -> *const NpcaRecord = "(*count = t->nnpca, t->npca)";
        fn records_jobg_c(t: *mut JoinTables, count: &mut u32) -> *const JobgRecord = "(*count = t->njobg, t->jobg)";
        fn records_code_c(t: *mut JoinTables, count: &mut u32) -> *const CodeRecord = "(*count = t->ncode, t->code)";
        fn records_engr_c(t: *mut JoinTables, count: &mut u32) -> *const EngrRecord = "(*count = t->nengr, t->engr)";
        fn records_shgr_c(t: *mut JoinTables, count: &mut u32) -> *const ShgrRecord = "(*count = t->nshgr, t->shgr)";
        fn records_bnds_c(t: *mut JoinTables, count: &mut u32) -> *const BndsRecord = "(*count = t->nbnds, t->bnds)";
        fn records_omgs_c(t: *mut JoinTables, count: &mut u32) -> *const OmgsRecord = "(*count = t->nomgs, t->omgs)";
        fn records_resv_c(t: *mut JoinTables, count: &mut u32) -> *const ResvRecord = "(*count = t->nresv, t->resv)";
        fn records_conn_c(t: *mut JoinTables, count: &mut u32) -> *const ConnRecord = "(*count = t->nconn, t->conn)";
        fn records_warp_c(t: *mut JoinTables, count: &mut u32) -> *const WarpRecord = "(*count = t->nwarp, t->warp)";
        fn records_ares_c(t: *mut JoinTables, count: &mut u32) -> *const AresRecord = "(*count = t->nares, t->ares)";
        fn records_lstn_c(t: *mut JoinTables, count: &mut u32) -> *const LstnRecord = "(*count = t->nlstn, t->lstn)";
        fn records_undk_c(t: *mut JoinTables, count: &mut u32) -> *const UndkRecord = "(*count = t->nundk, t->undk)";
        fn records_srcs_c(t: *mut JoinTables, count: &mut u32) -> *const SrcsRecord = "(*count = t->nsrcs, t->srcs)";
        fn records_cuei_c(t: *mut JoinTables, count: &mut u32) -> *const CueiRecord = "(*count = t->ncuei, t->cuei)";
        fn records_anil_c(t: *mut JoinTables, count: &mut u32) -> *const AnilRecord = "(*count = t->nanil, t->anil)";
        fn records_bclk_c(t: *mut JoinTables, count: &mut u32) -> *const BclkRecord = "(*count = t->nbclk, t->bclk)";
        fn records_turt_c(t: *mut JoinTables, count: &mut u32) -> *const TurtRecord = "(*count = t->nturt, t->turt)";
        fn records_smov_c(t: *mut JoinTables, count: &mut u32) -> *const SmovRecord = "(*count = t->nsmov, t->smov)";
        fn records_bayf_c(t: *mut JoinTables, count: &mut u32) -> *const BayfRecord = "(*count = t->nbayf, t->bayf)";
        fn records_viewm_c(t: *mut JoinTables, count: &mut u32) -> *const ViewmRecord = "(*count = t->nviewm, t->viewm)";
        fn records_adapt_c(t: *mut JoinTables, count: &mut u32) -> *const AdaptRecord = "(*count = t->nadapt, t->adapt)";
        fn records_defr_c(t: *mut JoinTables, count: &mut u32) -> *const DefrRecord = "(*count = t->ndefr, t->defr)";
        fn records_dkey_c(t: *mut JoinTables, count: &mut u32) -> *const DkeyRecord = "(*count = t->ndkey, t->dkey)";
        fn records_spwn_c(t: *mut JoinTables, count: &mut u32) -> *const SpwnRecord = "(*count = t->nspwn, t->spwn)";
        fn records_refp_c(t: *mut JoinTables, count: &mut u32) -> *const RefpRecord = "(*count = t->nrefp, t->refp)";
        fn records_dron_c(t: *mut JoinTables, count: &mut u32) -> *const DronRecord = "(*count = t->ndron, t->dron)";
        fn records_door_c(t: *mut JoinTables, count: &mut u32) -> *const DoorRecord = "(*count = t->ndoor, t->door)";
        fn records_kids_c(t: *mut JoinTables, count: &mut u32) -> *const KidsRecord = "(*count = t->nkids, t->kids)";
        fn records_acct_c(t: *mut JoinTables, count: &mut u32) -> *const AcctRecord = "(*count = t->nacct, t->acct)";
        fn records_need_c(t: *mut JoinTables, count: &mut u32) -> *const NeedRecord = "(*count = t->nneed, t->need)";
        fn records_pmod_c(t: *mut JoinTables, count: &mut u32) -> *const PmodRecord = "(*count = t->npmod, t->pmod)";
        fn records_sref_c(t: *mut JoinTables, count: &mut u32) -> *const SrefRecord = "(*count = t->nsref, t->sref)";
        fn records_zref_c(t: *mut JoinTables, count: &mut u32) -> *const ZrefRecord = "(*count = t->nzref, t->zref)";
        fn records_anis_c(t: *mut JoinTables, count: &mut u32) -> *const AnisRecord = "(*count = t->nanis, t->anis)";
        fn records_fobj_c(t: *mut JoinTables, count: &mut u32) -> *const FobjRecord = "(*count = t->nfobj, t->fobj)";
        fn shape_path_c(t: *mut JoinTables) -> c_int = "join_path_shape(t->path, t->npath)";
        fn shape_flight_c(t: *mut JoinTables) -> c_int = "join_flight_shape(t->flight, t->nflight, t->spline, t->nspline)";
        fn shape_agent_c(t: *mut JoinTables) -> c_int = "join_agent_shape(t->flight, t->nflight, t->agent, t->nagent)";
        fn shape_route_c(t: *mut JoinTables) -> c_int = "join_route_shape(t->agent, t->nagent, t->route, t->nroute)";
        fn shape_param_c(t: *mut JoinTables) -> c_int = "join_param_shape(t->agent, t->nagent, t->param, t->nparam)";
        fn shape_dock_c(t: *mut JoinTables) -> c_int = "join_dock_shape(t->dock, t->ndock)";
        fn shape_steer_c(t: *mut JoinTables) -> c_int = "join_steer_shape(t->flight, t->nflight, t->steer, t->nsteer, t->steerpt, t->nsteerpt)";
        fn shape_solver_c(t: *mut JoinTables) -> c_int = "join_solver_shape(t->solver, t->nsolver)";
        fn shape_bullet_c(t: *mut JoinTables) -> c_int = "join_bullet_shape(t->bullet, t->nbullet)";
        fn shape_grav_c(t: *mut JoinTables) -> c_int = "join_grav_shape(t->grav, t->ngrav, t->gravc, t->ngravc, t->gravs, t->ngravs)";
        fn shape_splm_c(t: *mut JoinTables) -> c_int = "join_splm_shape(t->splm, t->nsplm, t->splme, t->nsplme, t->splmseg, t->nsplmseg)";
        fn shape_gravn_c(t: *mut JoinTables) -> c_int = "join_gravn_shape(t->gravn, t->ngravn)";
        fn shape_gravp_c(t: *mut JoinTables) -> c_int = "join_gravp_shape(t->gravp, t->ngravp)";
        fn shape_gravq_c(t: *mut JoinTables) -> c_int = "join_gravq_shape(t->gravq, t->ngravq)";
        fn shape_jobe_c(t: *mut JoinTables) -> c_int = "join_jobe_shape(t->jobe, t->njobe)";
        fn shape_evqt_c(t: *mut JoinTables) -> c_int = "join_evqt_shape(t->evqt, t->nevqt)";
        fn shape_gravd_c(t: *mut JoinTables) -> c_int = "join_gravd_shape(t->gravd, t->ngravd)";
        fn shape_viewk_c(t: *mut JoinTables) -> c_int = "join_viewk_shape(t->viewk, t->nviewk, t->viewkc, t->nviewkc)";
        fn shape_noct_c(t: *mut JoinTables) -> c_int = "join_noct_shape(t->noct, t->nnoct)";
        fn shape_pcsv_c(t: *mut JoinTables) -> c_int = "join_solver_shape(t->pcsv, t->npcsv)";
        fn shape_hwcf_c(t: *mut JoinTables) -> c_int = "join_hwcf_shape(t->hwcf, t->nhwcf)";
        fn tables_nnoct_c(t: *mut JoinTables) -> u32 = "t->nnoct";
        fn lstn_order_c(t: *mut JoinTables, i: u32) -> c_int = "join_lstn_cmp(&t->lstn[i - 1], &t->lstn[i])";
        fn fobj_order_c(t: *mut JoinTables, i: u32) -> c_int = "join_fobj_cmp(&t->fobj[i - 1], &t->fobj[i])";
        fn bclk_entries_c() -> u32 = "BCLK_ENTRIES";
        fn part_gate_kind_c() -> u32 = "JOIN_SEC_GATE";
        fn part_ids_kind_c() -> u32 = "JOIN_SEC_IDS";
        fn part_ids_record_c() -> usize = "sizeof(join_id_rec)";
        fn hold_ids_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->ids = (void *)block, t->nids = count)";
        fn part_wake_kind_c() -> u32 = "JOIN_SEC_WAKE";
        fn part_wake_record_c() -> usize = "sizeof(join_wake_rec)";
        fn hold_wake_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->wake = (void *)block, t->nwake = count)";
        fn part_wakevec_kind_c() -> u32 = "JOIN_SEC_WAKEVEC";
        fn part_wakevec_record_c() -> usize = "sizeof(join_vec_rec)";
        fn hold_wakevec_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->vec = (void *)block, t->nvec = count)";
        fn part_mdheap_kind_c() -> u32 = "JOIN_SEC_MDHEAP";
        fn part_mdheap_record_c() -> usize = "sizeof(join_md_rec)";
        fn hold_mdheap_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->md = (void *)block, t->nmd = count)";
        fn part_modules_kind_c() -> u32 = "JOIN_SEC_MODULES";
        fn part_ctx_kind_c() -> u32 = "JOIN_SEC_CTX";
        fn part_ctx_record_c() -> usize = "sizeof(join_ctx_rec)";
        fn hold_ctx_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->ctx = (void *)block, t->nctx = count)";
        fn part_lua_kind_c() -> u32 = "JOIN_SEC_LUA";
        fn part_health_kind_c() -> u32 = "JOIN_SEC_HEALTH";
        fn part_health_record_c() -> usize = "sizeof(join_health_rec)";
        fn hold_health_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->health = (void *)block, t->nhealth = count)";
        fn part_pose_kind_c() -> u32 = "JOIN_SEC_POSE";
        fn part_pose_record_c() -> usize = "sizeof(join_pose_rec)";
        fn hold_pose_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->pose = (void *)block, t->npose = count)";
        fn part_shield_kind_c() -> u32 = "JOIN_SEC_SHIELD";
        fn part_shield_record_c() -> usize = "sizeof(join_shield_rec)";
        fn hold_shield_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->shield = (void *)block, t->nshield = count)";
        fn part_nav_kind_c() -> u32 = "JOIN_SEC_NAV";
        fn part_nav_record_c() -> usize = "sizeof(join_nav_rec)";
        fn hold_nav_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->nav = (void *)block, t->nnav = count)";
        fn part_attn_kind_c() -> u32 = "JOIN_SEC_ATTN";
        fn part_attn_record_c() -> usize = "sizeof(join_attn_rec)";
        fn hold_attn_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->attn = (void *)block, t->nattn = count)";
        fn part_keys_kind_c() -> u32 = "JOIN_SEC_KEYS";
        fn part_keys_record_c() -> usize = "sizeof(join_key_rec)";
        fn hold_keys_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->keys = (void *)block, t->nkeys = count)";
        fn part_path_kind_c() -> u32 = "JOIN_SEC_PATH";
        fn part_path_record_c() -> usize = "sizeof(join_path_rec)";
        fn hold_path_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->path = (void *)block, t->npath = count)";
        fn part_region_kind_c() -> u32 = "JOIN_SEC_REGION";
        fn part_region_record_c() -> usize = "sizeof(join_region_rec)";
        fn hold_region_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->region = (void *)block, t->nregion = count)";
        fn part_flight_kind_c() -> u32 = "JOIN_SEC_FLIGHT";
        fn part_flight_record_c() -> usize = "sizeof(join_flight_rec)";
        fn hold_flight_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->flight = (void *)block, t->nflight = count)";
        fn part_spline_kind_c() -> u32 = "JOIN_SEC_SPLINE";
        fn part_spline_record_c() -> usize = "sizeof(join_spline_rec)";
        fn hold_spline_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->spline = (void *)block, t->nspline = count)";
        fn part_agent_kind_c() -> u32 = "JOIN_SEC_AGENT";
        fn part_agent_record_c() -> usize = "sizeof(join_agent_rec)";
        fn hold_agent_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->agent = (void *)block, t->nagent = count)";
        fn part_route_kind_c() -> u32 = "JOIN_SEC_ROUTE";
        fn part_route_record_c() -> usize = "sizeof(join_route_rec)";
        fn hold_route_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->route = (void *)block, t->nroute = count)";
        fn part_param_kind_c() -> u32 = "JOIN_SEC_PARAM";
        fn part_param_record_c() -> usize = "sizeof(join_param_rec)";
        fn hold_param_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->param = (void *)block, t->nparam = count)";
        fn part_dock_kind_c() -> u32 = "JOIN_SEC_DOCK";
        fn part_dock_record_c() -> usize = "sizeof(join_dock_rec)";
        fn hold_dock_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->dock = (void *)block, t->ndock = count)";
        fn part_steer_kind_c() -> u32 = "JOIN_SEC_STEER";
        fn part_steer_record_c() -> usize = "sizeof(join_steer_rec)";
        fn hold_steer_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->steer = (void *)block, t->nsteer = count)";
        fn part_steerpt_kind_c() -> u32 = "JOIN_SEC_STEERPT";
        fn part_steerpt_record_c() -> usize = "sizeof(join_route_rec)";
        fn hold_steerpt_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->steerpt = (void *)block, t->nsteerpt = count)";
        fn part_solver_kind_c() -> u32 = "JOIN_SEC_SOLVER";
        fn part_solver_record_c() -> usize = "sizeof(join_solver_rec)";
        fn hold_solver_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->solver = (void *)block, t->nsolver = count)";
        fn part_bullet_kind_c() -> u32 = "JOIN_SEC_BULLET";
        fn part_bullet_record_c() -> usize = "sizeof(join_bullet_rec)";
        fn hold_bullet_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->bullet = (void *)block, t->nbullet = count)";
        fn part_grav_kind_c() -> u32 = "JOIN_SEC_GRAV";
        fn part_grav_record_c() -> usize = "sizeof(join_grav_rec)";
        fn hold_grav_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->grav = (void *)block, t->ngrav = count)";
        fn part_gravc_kind_c() -> u32 = "JOIN_SEC_GRAVC";
        fn part_gravc_record_c() -> usize = "sizeof(join_gravc_rec)";
        fn hold_gravc_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->gravc = (void *)block, t->ngravc = count)";
        fn part_gravs_kind_c() -> u32 = "JOIN_SEC_GRAVS";
        fn part_gravs_record_c() -> usize = "sizeof(join_gravs_rec)";
        fn hold_gravs_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->gravs = (void *)block, t->ngravs = count)";
        fn part_splm_kind_c() -> u32 = "JOIN_SEC_SPLM";
        fn part_splm_record_c() -> usize = "sizeof(join_splm_rec)";
        fn hold_splm_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->splm = (void *)block, t->nsplm = count)";
        fn part_splme_kind_c() -> u32 = "JOIN_SEC_SPLME";
        fn part_splme_record_c() -> usize = "sizeof(join_splme_rec)";
        fn hold_splme_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->splme = (void *)block, t->nsplme = count)";
        fn part_splmseg_kind_c() -> u32 = "JOIN_SEC_SPLMSEG";
        fn part_splmseg_record_c() -> usize = "sizeof(join_spline_rec)";
        fn hold_splmseg_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->splmseg = (void *)block, t->nsplmseg = count)";
        fn part_gravn_kind_c() -> u32 = "JOIN_SEC_GRAVN";
        fn part_gravn_record_c() -> usize = "sizeof(join_gravn_rec)";
        fn hold_gravn_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->gravn = (void *)block, t->ngravn = count)";
        fn part_gravp_kind_c() -> u32 = "JOIN_SEC_GRAVP";
        fn part_gravp_record_c() -> usize = "sizeof(join_gravp_rec)";
        fn hold_gravp_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->gravp = (void *)block, t->ngravp = count)";
        fn part_gravq_kind_c() -> u32 = "JOIN_SEC_GRAVQ";
        fn part_gravq_record_c() -> usize = "sizeof(join_gravq_rec)";
        fn hold_gravq_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->gravq = (void *)block, t->ngravq = count)";
        fn part_jobe_kind_c() -> u32 = "JOIN_SEC_JOBE";
        fn part_jobe_record_c() -> usize = "sizeof(join_jobe_rec)";
        fn hold_jobe_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->jobe = (void *)block, t->njobe = count)";
        fn part_evqt_kind_c() -> u32 = "JOIN_SEC_EVQT";
        fn part_evqt_record_c() -> usize = "sizeof(join_evqt_rec)";
        fn hold_evqt_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->evqt = (void *)block, t->nevqt = count)";
        fn part_gravd_kind_c() -> u32 = "JOIN_SEC_GRAVD";
        fn part_gravd_record_c() -> usize = "sizeof(join_gravd_rec)";
        fn hold_gravd_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->gravd = (void *)block, t->ngravd = count)";
        fn part_viewk_kind_c() -> u32 = "JOIN_SEC_VIEWK";
        fn part_viewk_record_c() -> usize = "sizeof(join_viewk_rec)";
        fn hold_viewk_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->viewk = (void *)block, t->nviewk = count)";
        fn part_viewkc_kind_c() -> u32 = "JOIN_SEC_VIEWKC";
        fn part_viewkc_record_c() -> usize = "sizeof(join_viewkc_rec)";
        fn hold_viewkc_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->viewkc = (void *)block, t->nviewkc = count)";
        fn part_viewf_kind_c() -> u32 = "JOIN_SEC_VIEWF";
        fn part_viewf_record_c() -> usize = "sizeof(join_viewf_rec)";
        fn hold_viewf_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->viewf = (void *)block, t->nviewf = count)";
        fn part_viewp_kind_c() -> u32 = "JOIN_SEC_VIEWP";
        fn part_viewp_record_c() -> usize = "sizeof(join_viewp_rec)";
        fn hold_viewp_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->viewp = (void *)block, t->nviewp = count)";
        fn part_shoot_kind_c() -> u32 = "JOIN_SEC_SHOOT";
        fn part_shoot_record_c() -> usize = "sizeof(join_shoot_rec)";
        fn hold_shoot_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->shoot = (void *)block, t->nshoot = count)";
        fn part_attk_kind_c() -> u32 = "JOIN_SEC_ATTK";
        fn part_attk_record_c() -> usize = "sizeof(join_attk_rec)";
        fn hold_attk_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->attk = (void *)block, t->nattk = count)";
        fn part_livef_kind_c() -> u32 = "JOIN_SEC_LIVEF";
        fn part_livef_record_c() -> usize = "sizeof(join_livef_rec)";
        fn hold_livef_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->livef = (void *)block, t->nlivef = count)";
        fn part_spec_kind_c() -> u32 = "JOIN_SEC_SPEC";
        fn part_spec_record_c() -> usize = "sizeof(join_spec_rec)";
        fn hold_spec_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->spec = (void *)block, t->nspec = count)";
        fn part_navc_kind_c() -> u32 = "JOIN_SEC_NAVC";
        fn part_navc_record_c() -> usize = "sizeof(join_navc_rec)";
        fn hold_navc_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->navc = (void *)block, t->nnavc = count)";
        fn part_jobs_kind_c() -> u32 = "JOIN_SEC_JOBS";
        fn part_jobs_record_c() -> usize = "sizeof(join_jobs_rec)";
        fn hold_jobs_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->jobs = (void *)block, t->njobs = count)";
        fn part_gone_kind_c() -> u32 = "JOIN_SEC_GONE";
        fn part_gone_record_c() -> usize = "sizeof(join_gone_rec)";
        fn hold_gone_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->gone = (void *)block, t->ngone = count)";
        fn part_body_kind_c() -> u32 = "JOIN_SEC_BODY";
        fn part_body_record_c() -> usize = "sizeof(join_body_rec)";
        fn hold_body_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->body = (void *)block, t->nbody = count)";
        fn part_bupd_kind_c() -> u32 = "JOIN_SEC_BUPD";
        fn part_bupd_record_c() -> usize = "sizeof(join_bupd_rec)";
        fn hold_bupd_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->bupd = (void *)block, t->nbupd = count)";
        fn part_ldc_kind_c() -> u32 = "JOIN_SEC_LDC";
        fn part_ldc_record_c() -> usize = "sizeof(join_ldc_rec)";
        fn hold_ldc_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->ldc = (void *)block, t->nldc = count)";
        fn part_navt_kind_c() -> u32 = "JOIN_SEC_NAVT";
        fn part_navt_record_c() -> usize = "sizeof(join_navt_rec)";
        fn hold_navt_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->navt = (void *)block, t->nnavt = count)";
        fn part_nmesh_kind_c() -> u32 = "JOIN_SEC_NMESH";
        fn part_nmesh_record_c() -> usize = "sizeof(join_nmesh_rec)";
        fn hold_nmesh_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->nmesh = (void *)block, t->nnmesh = count)";
        fn part_noct_kind_c() -> u32 = "JOIN_SEC_NOCT";
        fn part_noct_record_c() -> usize = "sizeof(join_noct_rec)";
        fn hold_noct_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->noct = (void *)block, t->nnoct = count)";
        fn part_agtt_kind_c() -> u32 = "JOIN_SEC_AGTT";
        fn part_agtt_record_c() -> usize = "sizeof(join_agtt_rec)";
        fn hold_agtt_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->agtt = (void *)block, t->nagtt = count)";
        fn part_agcb_kind_c() -> u32 = "JOIN_SEC_AGCB";
        fn part_agcb_record_c() -> usize = "sizeof(join_agcb_rec)";
        fn hold_agcb_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->agcb = (void *)block, t->nagcb = count)";
        fn part_pbnk_kind_c() -> u32 = "JOIN_SEC_PBNK";
        fn part_pbnk_record_c() -> usize = "sizeof(join_pbnk_rec)";
        fn hold_pbnk_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->pbnk = (void *)block, t->npbnk = count)";
        fn part_pend_kind_c() -> u32 = "JOIN_SEC_PEND";
        fn part_pend_record_c() -> usize = "sizeof(join_pend_rec)";
        fn hold_pend_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->pend = (void *)block, t->npend = count)";
        fn part_gravb_kind_c() -> u32 = "JOIN_SEC_GRAVB";
        fn part_gravb_record_c() -> usize = "sizeof(join_gravb_rec)";
        fn hold_gravb_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->gravb = (void *)block, t->ngravb = count)";
        fn part_viewl_kind_c() -> u32 = "JOIN_SEC_VIEWL";
        fn part_viewl_record_c() -> usize = "sizeof(join_viewl_rec)";
        fn hold_viewl_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->viewl = (void *)block, t->nviewl = count)";
        fn part_ikv_kind_c() -> u32 = "JOIN_SEC_IKV";
        fn part_ikv_record_c() -> usize = "sizeof(join_ikv_rec)";
        fn hold_ikv_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->ikv = (void *)block, t->nikv = count)";
        fn part_rcnt_kind_c() -> u32 = "JOIN_SEC_RCNT";
        fn part_rcnt_record_c() -> usize = "sizeof(join_rcnt_rec)";
        fn hold_rcnt_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->rcnt = (void *)block, t->nrcnt = count)";
        fn part_ecos_kind_c() -> u32 = "JOIN_SEC_ECOS";
        fn part_ecos_record_c() -> usize = "sizeof(join_ecos_rec)";
        fn hold_ecos_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->ecos = (void *)block, t->necos = count)";
        fn part_shpw_kind_c() -> u32 = "JOIN_SEC_SHPW";
        fn part_shpw_record_c() -> usize = "sizeof(join_shpw_rec)";
        fn hold_shpw_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->shpw = (void *)block, t->nshpw = count)";
        fn part_trdn_kind_c() -> u32 = "JOIN_SEC_TRDN";
        fn part_trdn_record_c() -> usize = "sizeof(join_trdn_rec)";
        fn hold_trdn_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->trdn = (void *)block, t->ntrdn = count)";
        fn part_npca_kind_c() -> u32 = "JOIN_SEC_NPCA";
        fn part_npca_record_c() -> usize = "sizeof(join_npca_rec)";
        fn hold_npca_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->npca = (void *)block, t->nnpca = count)";
        fn part_jobg_kind_c() -> u32 = "JOIN_SEC_JOBG";
        fn part_jobg_record_c() -> usize = "sizeof(join_jobg_rec)";
        fn hold_jobg_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->jobg = (void *)block, t->njobg = count)";
        fn part_code_kind_c() -> u32 = "JOIN_SEC_CODE";
        fn part_code_record_c() -> usize = "sizeof(join_code_rec)";
        fn hold_code_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->code = (void *)block, t->ncode = count)";
        fn part_engr_kind_c() -> u32 = "JOIN_SEC_ENGR";
        fn part_engr_record_c() -> usize = "sizeof(join_engr_rec)";
        fn hold_engr_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->engr = (void *)block, t->nengr = count)";
        fn part_shgr_kind_c() -> u32 = "JOIN_SEC_SHGR";
        fn part_shgr_record_c() -> usize = "sizeof(join_shgr_rec)";
        fn hold_shgr_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->shgr = (void *)block, t->nshgr = count)";
        fn part_bnds_kind_c() -> u32 = "JOIN_SEC_BNDS";
        fn part_bnds_record_c() -> usize = "sizeof(join_bnds_rec)";
        fn hold_bnds_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->bnds = (void *)block, t->nbnds = count)";
        fn part_omgs_kind_c() -> u32 = "JOIN_SEC_OMGS";
        fn part_omgs_record_c() -> usize = "sizeof(join_omgs_rec)";
        fn hold_omgs_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->omgs = (void *)block, t->nomgs = count)";
        fn part_resv_kind_c() -> u32 = "JOIN_SEC_RESV";
        fn part_resv_record_c() -> usize = "sizeof(join_resv_rec)";
        fn hold_resv_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->resv = (void *)block, t->nresv = count)";
        fn part_pcsv_kind_c() -> u32 = "JOIN_SEC_PCSV";
        fn part_pcsv_record_c() -> usize = "sizeof(join_solver_rec)";
        fn hold_pcsv_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->pcsv = (void *)block, t->npcsv = count)";
        fn part_conn_kind_c() -> u32 = "JOIN_SEC_CONN";
        fn part_conn_record_c() -> usize = "sizeof(join_conn_rec)";
        fn hold_conn_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->conn = (void *)block, t->nconn = count)";
        fn part_warp_kind_c() -> u32 = "JOIN_SEC_WARP";
        fn part_warp_record_c() -> usize = "sizeof(join_warp_rec)";
        fn hold_warp_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->warp = (void *)block, t->nwarp = count)";
        fn part_ares_kind_c() -> u32 = "JOIN_SEC_ARES";
        fn part_ares_record_c() -> usize = "sizeof(join_ares_rec)";
        fn hold_ares_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->ares = (void *)block, t->nares = count)";
        fn part_lstn_kind_c() -> u32 = "JOIN_SEC_LSTN";
        fn part_lstn_record_c() -> usize = "sizeof(join_lstn_rec)";
        fn hold_lstn_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->lstn = (void *)block, t->nlstn = count)";
        fn part_undk_kind_c() -> u32 = "JOIN_SEC_UNDK";
        fn part_undk_record_c() -> usize = "sizeof(join_undk_rec)";
        fn hold_undk_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->undk = (void *)block, t->nundk = count)";
        fn part_srcs_kind_c() -> u32 = "JOIN_SEC_SRCS";
        fn part_srcs_record_c() -> usize = "sizeof(join_srcs_rec)";
        fn hold_srcs_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->srcs = (void *)block, t->nsrcs = count)";
        fn part_fobj_kind_c() -> u32 = "JOIN_SEC_FOBJ";
        fn part_fobj_record_c() -> usize = "sizeof(join_fobj_rec)";
        fn hold_fobj_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->fobj = (void *)block, t->nfobj = count)";
        fn part_cuei_kind_c() -> u32 = "JOIN_SEC_CUEI";
        fn part_cuei_record_c() -> usize = "sizeof(join_cuei_rec)";
        fn hold_cuei_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->cuei = (void *)block, t->ncuei = count)";
        fn part_anis_kind_c() -> u32 = "JOIN_SEC_ANIS";
        fn part_anis_record_c() -> usize = "sizeof(join_anis_rec)";
        fn hold_anis_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->anis = (void *)block, t->nanis = count)";
        fn part_anil_kind_c() -> u32 = "JOIN_SEC_ANIL";
        fn part_anil_record_c() -> usize = "sizeof(join_anil_rec)";
        fn hold_anil_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->anil = (void *)block, t->nanil = count)";
        fn part_zref_kind_c() -> u32 = "JOIN_SEC_ZREF";
        fn part_zref_record_c() -> usize = "sizeof(join_zref_rec)";
        fn hold_zref_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->zref = (void *)block, t->nzref = count)";
        fn part_sref_kind_c() -> u32 = "JOIN_SEC_SREF";
        fn part_sref_record_c() -> usize = "sizeof(join_sref_rec)";
        fn hold_sref_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->sref = (void *)block, t->nsref = count)";
        fn part_pmod_kind_c() -> u32 = "JOIN_SEC_PMOD";
        fn part_pmod_record_c() -> usize = "sizeof(join_pmod_rec)";
        fn hold_pmod_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->pmod = (void *)block, t->npmod = count)";
        fn part_need_kind_c() -> u32 = "JOIN_SEC_NEED";
        fn part_need_record_c() -> usize = "sizeof(join_need_rec)";
        fn hold_need_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->need = (void *)block, t->nneed = count)";
        fn part_acct_kind_c() -> u32 = "JOIN_SEC_ACCT";
        fn part_acct_record_c() -> usize = "sizeof(join_acct_rec)";
        fn hold_acct_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->acct = (void *)block, t->nacct = count)";
        fn part_kids_kind_c() -> u32 = "JOIN_SEC_KIDS";
        fn part_kids_record_c() -> usize = "sizeof(join_kids_rec)";
        fn hold_kids_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->kids = (void *)block, t->nkids = count)";
        fn part_door_kind_c() -> u32 = "JOIN_SEC_DOOR";
        fn part_door_record_c() -> usize = "sizeof(join_door_rec)";
        fn hold_door_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->door = (void *)block, t->ndoor = count)";
        fn part_dron_kind_c() -> u32 = "JOIN_SEC_DRON";
        fn part_dron_record_c() -> usize = "sizeof(join_dron_rec)";
        fn hold_dron_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->dron = (void *)block, t->ndron = count)";
        fn part_refp_kind_c() -> u32 = "JOIN_SEC_REFP";
        fn part_refp_record_c() -> usize = "sizeof(join_refp_rec)";
        fn hold_refp_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->refp = (void *)block, t->nrefp = count)";
        fn part_spwn_kind_c() -> u32 = "JOIN_SEC_SPWN";
        fn part_spwn_record_c() -> usize = "sizeof(join_spwn_rec)";
        fn hold_spwn_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->spwn = (void *)block, t->nspwn = count)";
        fn part_dkey_kind_c() -> u32 = "JOIN_SEC_DKEY";
        fn part_dkey_record_c() -> usize = "sizeof(join_dkey_rec)";
        fn hold_dkey_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->dkey = (void *)block, t->ndkey = count)";
        fn part_defr_kind_c() -> u32 = "JOIN_SEC_DEFR";
        fn part_defr_record_c() -> usize = "sizeof(join_defr_rec)";
        fn hold_defr_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->defr = (void *)block, t->ndefr = count)";
        fn part_bclk_kind_c() -> u32 = "JOIN_SEC_BCLK";
        fn part_bclk_record_c() -> usize = "sizeof(join_bclk_rec)";
        fn hold_bclk_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->bclk = (void *)block, t->nbclk = count)";
        fn part_hwcf_kind_c() -> u32 = "JOIN_SEC_HWCF";
        fn part_hwcf_record_c() -> usize = "sizeof(join_hwcf_rec)";
        fn hold_hwcf_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->hwcf = (void *)block, t->nhwcf = count)";
        fn part_turt_kind_c() -> u32 = "JOIN_SEC_TURT";
        fn part_turt_record_c() -> usize = "sizeof(join_turt_rec)";
        fn hold_turt_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->turt = (void *)block, t->nturt = count)";
        fn part_smov_kind_c() -> u32 = "JOIN_SEC_SMOV";
        fn part_smov_record_c() -> usize = "sizeof(join_smov_rec)";
        fn hold_smov_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->smov = (void *)block, t->nsmov = count)";
        fn part_bayf_kind_c() -> u32 = "JOIN_SEC_BAYF";
        fn part_bayf_record_c() -> usize = "sizeof(join_bayf_rec)";
        fn hold_bayf_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->bayf = (void *)block, t->nbayf = count)";
        fn part_rrcs_kind_c() -> u32 = "JOIN_SEC_RRCS";
        fn part_rrcs_record_c() -> usize = "sizeof(join_rrcs_rec)";
        fn hold_rrcs_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->rrcs = (void *)block, t->nrrcs = count)";
        fn part_viewm_kind_c() -> u32 = "JOIN_SEC_VIEWM";
        fn part_viewm_record_c() -> usize = "sizeof(join_viewm_rec)";
        fn hold_viewm_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->viewm = (void *)block, t->nviewm = count)";
        fn part_adapt_kind_c() -> u32 = "JOIN_SEC_ADAPT";
        fn part_adapt_record_c() -> usize = "sizeof(join_adapt_rec)";
        fn hold_adapt_c(t: *mut JoinTables, block: *mut u8, count: u32) =
            "(void)(t->adapt = (void *)block, t->nadapt = count)";
        fn tables_real_c(t: *const JoinTables) -> u64 = "t->gate.real";
        fn tables_save_sha_c(t: *const JoinTables) -> *const u8 = "t->save_sha";
        fn tables_save_bytes_c(t: *const JoinTables) -> u64 = "t->save_bytes";
        fn tables_slot_c(t: *const JoinTables) -> u32 = "t->gate.slot";
        fn tables_flags_c(t: *const JoinTables) -> u32 = "t->flags";
        fn tables_nroute_c(t: *const JoinTables) -> u32 = "t->nroute";
        fn tables_route_head_flags_c(t: *const JoinTables) -> u32 = "t->route[0].flags";
        fn route_forced_flag_c() -> u32 = "JOIN_ROUTE_FORCED";
        fn flag_fence_ticks_c() -> u32 = "JOIN_FLAG_FENCE_TICKS";
        fn flag_storage_ticks_c() -> u32 = "JOIN_FLAG_STORAGE_TICKS";
        fn forced_ref_on_c() -> c_int = "join_forced_ref_on";
        fn fence_ticks_on_c() -> c_int = "join_fence_ticks_on";
        fn storage_ticks_on_c() -> c_int = "join_storage_ticks_on";
        fn join_ids_on_c() -> c_int = "join_ids_on";
        fn join_anit_on_c() -> c_int = "join_anit_on";
        fn tables_agcb_count_c(t: *const JoinTables) -> u32 = "t->nagcb";
        fn tables_portable_out_c(t: *mut JoinTables) -> *mut u8 = "t->gate.portable";
        fn buf_failed_c(b: *mut JoinBuf) -> c_int = "b->failed";
        fn buf_size_c(b: *mut JoinBuf) -> usize = "b->size";
        fn buf_room_c(b: *mut JoinBuf) -> usize = "b->cap";
        fn buf_grow_c(b: *mut JoinBuf, next: usize) -> c_int =
            "({ unsigned char *q = realloc(b->data, next); if (q) { b->data = q; b->cap = next; } q != NULL; })";
        fn buf_fail_c(b: *mut JoinBuf) = "(void)(b->failed = 1)";
        fn buf_data_c(b: *mut JoinBuf) -> *mut u8 = "b->data";
        fn buf_size_set_c(b: *mut JoinBuf, size: usize) = "(void)(b->size = size)";
        fn section_gate_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_GATE, *count = 1, *bytes = (uint64_t)(sizeof(t->gate)), (const unsigned char *)(&t->gate))";
        fn section_ids_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_IDS, *count = t->nids, *bytes = (uint64_t)((uint64_t)t->nids * sizeof(*t->ids)), (const unsigned char *)(t->ids))";
        fn section_wake_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_WAKE, *count = t->nwake, *bytes = (uint64_t)((uint64_t)t->nwake * sizeof(*t->wake)), (const unsigned char *)(t->wake))";
        fn section_wakevec_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_WAKEVEC, *count = t->nvec, *bytes = (uint64_t)((uint64_t)t->nvec * sizeof(*t->vec)), (const unsigned char *)(t->vec))";
        fn section_mdheap_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_MDHEAP, *count = t->nmd, *bytes = (uint64_t)((uint64_t)t->nmd * sizeof(*t->md)), (const unsigned char *)(t->md))";
        fn section_modules_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_MODULES, *count = t->nmodules, *bytes = (uint64_t)(t->modules_len), (const unsigned char *)(t->modules))";
        fn section_ctx_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_CTX, *count = t->nctx, *bytes = (uint64_t)((uint64_t)t->nctx * sizeof(*t->ctx)), (const unsigned char *)(t->ctx))";
        fn section_lua_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_LUA, *count = t->nlua, *bytes = (uint64_t)(t->lua_len), (const unsigned char *)(t->lua))";
        fn section_health_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_HEALTH, *count = t->nhealth, *bytes = (uint64_t)((uint64_t)t->nhealth * sizeof(*t->health)), (const unsigned char *)(t->health))";
        fn section_pose_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_POSE, *count = t->npose, *bytes = (uint64_t)((uint64_t)t->npose * sizeof(*t->pose)), (const unsigned char *)(t->pose))";
        fn section_shield_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SHIELD, *count = t->nshield, *bytes = (uint64_t)((uint64_t)t->nshield * sizeof(*t->shield)), (const unsigned char *)(t->shield))";
        fn section_nav_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_NAV, *count = t->nnav, *bytes = (uint64_t)((uint64_t)t->nnav * sizeof(*t->nav)), (const unsigned char *)(t->nav))";
        fn section_attn_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_ATTN, *count = t->nattn, *bytes = (uint64_t)((uint64_t)t->nattn * sizeof(*t->attn)), (const unsigned char *)(t->attn))";
        fn section_keys_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_KEYS, *count = t->nkeys, *bytes = (uint64_t)((uint64_t)t->nkeys * sizeof(*t->keys)), (const unsigned char *)(t->keys))";
        fn section_path_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_PATH, *count = t->npath, *bytes = (uint64_t)((uint64_t)t->npath * sizeof(*t->path)), (const unsigned char *)(t->path))";
        fn section_region_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_REGION, *count = t->nregion, *bytes = (uint64_t)((uint64_t)t->nregion * sizeof(*t->region)), (const unsigned char *)(t->region))";
        fn section_flight_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_FLIGHT, *count = t->nflight, *bytes = (uint64_t)((uint64_t)t->nflight * sizeof(*t->flight)), (const unsigned char *)(t->flight))";
        fn section_spline_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SPLINE, *count = t->nspline, *bytes = (uint64_t)((uint64_t)t->nspline * sizeof(*t->spline)), (const unsigned char *)(t->spline))";
        fn section_agent_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_AGENT, *count = t->nagent, *bytes = (uint64_t)((uint64_t)t->nagent * sizeof(*t->agent)), (const unsigned char *)(t->agent))";
        fn section_route_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_ROUTE, *count = t->nroute, *bytes = (uint64_t)((uint64_t)t->nroute * sizeof(*t->route)), (const unsigned char *)(t->route))";
        fn section_param_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_PARAM, *count = t->nparam, *bytes = (uint64_t)((uint64_t)t->nparam * sizeof(*t->param)), (const unsigned char *)(t->param))";
        fn section_dock_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_DOCK, *count = t->ndock, *bytes = (uint64_t)((uint64_t)t->ndock * sizeof(*t->dock)), (const unsigned char *)(t->dock))";
        fn section_steer_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_STEER, *count = t->nsteer, *bytes = (uint64_t)((uint64_t)t->nsteer * sizeof(*t->steer)), (const unsigned char *)(t->steer))";
        fn section_steerpt_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_STEERPT, *count = t->nsteerpt, *bytes = (uint64_t)((uint64_t)t->nsteerpt * sizeof(*t->steerpt)), (const unsigned char *)(t->steerpt))";
        fn section_solver_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SOLVER, *count = t->nsolver, *bytes = (uint64_t)((uint64_t)t->nsolver * sizeof(*t->solver)), (const unsigned char *)(t->solver))";
        fn section_bullet_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_BULLET, *count = t->nbullet, *bytes = (uint64_t)((uint64_t)t->nbullet * sizeof(*t->bullet)), (const unsigned char *)(t->bullet))";
        fn section_grav_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_GRAV, *count = t->ngrav, *bytes = (uint64_t)((uint64_t)t->ngrav * sizeof(*t->grav)), (const unsigned char *)(t->grav))";
        fn section_gravc_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_GRAVC, *count = t->ngravc, *bytes = (uint64_t)((uint64_t)t->ngravc * sizeof(*t->gravc)), (const unsigned char *)(t->gravc))";
        fn section_gravs_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_GRAVS, *count = t->ngravs, *bytes = (uint64_t)((uint64_t)t->ngravs * sizeof(*t->gravs)), (const unsigned char *)(t->gravs))";
        fn section_splm_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SPLM, *count = t->nsplm, *bytes = (uint64_t)((uint64_t)t->nsplm * sizeof(*t->splm)), (const unsigned char *)(t->splm))";
        fn section_splme_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SPLME, *count = t->nsplme, *bytes = (uint64_t)((uint64_t)t->nsplme * sizeof(*t->splme)), (const unsigned char *)(t->splme))";
        fn section_splmseg_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SPLMSEG, *count = t->nsplmseg, *bytes = (uint64_t)((uint64_t)t->nsplmseg * sizeof(*t->splmseg)), (const unsigned char *)(t->splmseg))";
        fn section_gravn_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_GRAVN, *count = t->ngravn, *bytes = (uint64_t)((uint64_t)t->ngravn * sizeof(*t->gravn)), (const unsigned char *)(t->gravn))";
        fn section_gravp_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_GRAVP, *count = t->ngravp, *bytes = (uint64_t)((uint64_t)t->ngravp * sizeof(*t->gravp)), (const unsigned char *)(t->gravp))";
        fn section_gravq_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_GRAVQ, *count = t->ngravq, *bytes = (uint64_t)((uint64_t)t->ngravq * sizeof(*t->gravq)), (const unsigned char *)(t->gravq))";
        fn section_jobe_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_JOBE, *count = t->njobe, *bytes = (uint64_t)((uint64_t)t->njobe * sizeof(*t->jobe)), (const unsigned char *)(t->jobe))";
        fn section_evqt_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_EVQT, *count = t->nevqt, *bytes = (uint64_t)((uint64_t)t->nevqt * sizeof(*t->evqt)), (const unsigned char *)(t->evqt))";
        fn section_gravd_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_GRAVD, *count = t->ngravd, *bytes = (uint64_t)((uint64_t)t->ngravd * sizeof(*t->gravd)), (const unsigned char *)(t->gravd))";
        fn section_viewk_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_VIEWK, *count = t->nviewk, *bytes = (uint64_t)((uint64_t)t->nviewk * sizeof(*t->viewk)), (const unsigned char *)(t->viewk))";
        fn section_viewkc_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_VIEWKC, *count = t->nviewkc, *bytes = (uint64_t)((uint64_t)t->nviewkc * sizeof(*t->viewkc)), (const unsigned char *)(t->viewkc))";
        fn section_viewf_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_VIEWF, *count = t->nviewf, *bytes = (uint64_t)((uint64_t)t->nviewf * sizeof(*t->viewf)), (const unsigned char *)(t->viewf))";
        fn section_viewp_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_VIEWP, *count = t->nviewp, *bytes = (uint64_t)((uint64_t)t->nviewp * sizeof(*t->viewp)), (const unsigned char *)(t->viewp))";
        fn section_shoot_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SHOOT, *count = t->nshoot, *bytes = (uint64_t)((uint64_t)t->nshoot * sizeof(*t->shoot)), (const unsigned char *)(t->shoot))";
        fn section_attk_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_ATTK, *count = t->nattk, *bytes = (uint64_t)((uint64_t)t->nattk * sizeof(*t->attk)), (const unsigned char *)(t->attk))";
        fn section_livef_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_LIVEF, *count = t->nlivef, *bytes = (uint64_t)((uint64_t)t->nlivef * sizeof(*t->livef)), (const unsigned char *)(t->livef))";
        fn section_spec_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SPEC, *count = t->nspec, *bytes = (uint64_t)((uint64_t)t->nspec * sizeof(*t->spec)), (const unsigned char *)(t->spec))";
        fn section_navc_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_NAVC, *count = t->nnavc, *bytes = (uint64_t)((uint64_t)t->nnavc * sizeof(*t->navc)), (const unsigned char *)(t->navc))";
        fn section_jobs_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_JOBS, *count = t->njobs, *bytes = (uint64_t)((uint64_t)t->njobs * sizeof(*t->jobs)), (const unsigned char *)(t->jobs))";
        fn section_gone_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_GONE, *count = t->ngone, *bytes = (uint64_t)((uint64_t)t->ngone * sizeof(*t->gone)), (const unsigned char *)(t->gone))";
        fn section_body_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_BODY, *count = t->nbody, *bytes = (uint64_t)((uint64_t)t->nbody * sizeof(*t->body)), (const unsigned char *)(t->body))";
        fn section_bupd_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_BUPD, *count = t->nbupd, *bytes = (uint64_t)((uint64_t)t->nbupd * sizeof(*t->bupd)), (const unsigned char *)(t->bupd))";
        fn section_ldc_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_LDC, *count = t->nldc, *bytes = (uint64_t)((uint64_t)t->nldc * sizeof(*t->ldc)), (const unsigned char *)(t->ldc))";
        fn section_navt_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_NAVT, *count = t->nnavt, *bytes = (uint64_t)((uint64_t)t->nnavt * sizeof(*t->navt)), (const unsigned char *)(t->navt))";
        fn section_nmesh_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_NMESH, *count = t->nnmesh, *bytes = (uint64_t)((uint64_t)t->nnmesh * sizeof(*t->nmesh)), (const unsigned char *)(t->nmesh))";
        fn section_noct_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_NOCT, *count = t->nnoct, *bytes = (uint64_t)((uint64_t)t->nnoct * sizeof(*t->noct)), (const unsigned char *)(t->noct))";
        fn section_agtt_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_AGTT, *count = t->nagtt, *bytes = (uint64_t)((uint64_t)t->nagtt * sizeof(*t->agtt)), (const unsigned char *)(t->agtt))";
        fn section_agcb_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_AGCB, *count = t->nagcb, *bytes = (uint64_t)((uint64_t)t->nagcb * sizeof(*t->agcb)), (const unsigned char *)(t->agcb))";
        fn section_pbnk_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_PBNK, *count = t->npbnk, *bytes = (uint64_t)((uint64_t)t->npbnk * sizeof(*t->pbnk)), (const unsigned char *)(t->pbnk))";
        fn section_pend_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_PEND, *count = t->npend, *bytes = (uint64_t)((uint64_t)t->npend * sizeof(*t->pend)), (const unsigned char *)(t->pend))";
        fn section_gravb_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_GRAVB, *count = t->ngravb, *bytes = (uint64_t)((uint64_t)t->ngravb * sizeof(*t->gravb)), (const unsigned char *)(t->gravb))";
        fn section_viewl_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_VIEWL, *count = t->nviewl, *bytes = (uint64_t)((uint64_t)t->nviewl * sizeof(*t->viewl)), (const unsigned char *)(t->viewl))";
        fn section_ikv_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_IKV, *count = t->nikv, *bytes = (uint64_t)((uint64_t)t->nikv * sizeof(*t->ikv)), (const unsigned char *)(t->ikv))";
        fn section_rcnt_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_RCNT, *count = t->nrcnt, *bytes = (uint64_t)((uint64_t)t->nrcnt * sizeof(*t->rcnt)), (const unsigned char *)(t->rcnt))";
        fn section_ecos_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_ECOS, *count = t->necos, *bytes = (uint64_t)((uint64_t)t->necos * sizeof(*t->ecos)), (const unsigned char *)(t->ecos))";
        fn section_shpw_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SHPW, *count = t->nshpw, *bytes = (uint64_t)((uint64_t)t->nshpw * sizeof(*t->shpw)), (const unsigned char *)(t->shpw))";
        fn section_trdn_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_TRDN, *count = t->ntrdn, *bytes = (uint64_t)((uint64_t)t->ntrdn * sizeof(*t->trdn)), (const unsigned char *)(t->trdn))";
        fn section_npca_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_NPCA, *count = t->nnpca, *bytes = (uint64_t)((uint64_t)t->nnpca * sizeof(*t->npca)), (const unsigned char *)(t->npca))";
        fn section_jobg_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_JOBG, *count = t->njobg, *bytes = (uint64_t)((uint64_t)t->njobg * sizeof(*t->jobg)), (const unsigned char *)(t->jobg))";
        fn section_code_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_CODE, *count = t->ncode, *bytes = (uint64_t)((uint64_t)t->ncode * sizeof(*t->code)), (const unsigned char *)(t->code))";
        fn section_engr_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_ENGR, *count = t->nengr, *bytes = (uint64_t)((uint64_t)t->nengr * sizeof(*t->engr)), (const unsigned char *)(t->engr))";
        fn section_shgr_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SHGR, *count = t->nshgr, *bytes = (uint64_t)((uint64_t)t->nshgr * sizeof(*t->shgr)), (const unsigned char *)(t->shgr))";
        fn section_bnds_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_BNDS, *count = t->nbnds, *bytes = (uint64_t)((uint64_t)t->nbnds * sizeof(*t->bnds)), (const unsigned char *)(t->bnds))";
        fn section_omgs_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_OMGS, *count = t->nomgs, *bytes = (uint64_t)((uint64_t)t->nomgs * sizeof(*t->omgs)), (const unsigned char *)(t->omgs))";
        fn section_resv_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_RESV, *count = t->nresv, *bytes = (uint64_t)((uint64_t)t->nresv * sizeof(*t->resv)), (const unsigned char *)(t->resv))";
        fn section_pcsv_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_PCSV, *count = t->npcsv, *bytes = (uint64_t)((uint64_t)t->npcsv * sizeof(*t->pcsv)), (const unsigned char *)(t->pcsv))";
        fn section_conn_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_CONN, *count = t->nconn, *bytes = (uint64_t)((uint64_t)t->nconn * sizeof(*t->conn)), (const unsigned char *)(t->conn))";
        fn section_warp_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_WARP, *count = t->nwarp, *bytes = (uint64_t)((uint64_t)t->nwarp * sizeof(*t->warp)), (const unsigned char *)(t->warp))";
        fn section_ares_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_ARES, *count = t->nares, *bytes = (uint64_t)((uint64_t)t->nares * sizeof(*t->ares)), (const unsigned char *)(t->ares))";
        fn section_lstn_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_LSTN, *count = t->nlstn, *bytes = (uint64_t)((uint64_t)t->nlstn * sizeof(*t->lstn)), (const unsigned char *)(t->lstn))";
        fn section_undk_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_UNDK, *count = t->nundk, *bytes = (uint64_t)((uint64_t)t->nundk * sizeof(*t->undk)), (const unsigned char *)(t->undk))";
        fn section_srcs_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SRCS, *count = t->nsrcs, *bytes = (uint64_t)((uint64_t)t->nsrcs * sizeof(*t->srcs)), (const unsigned char *)(t->srcs))";
        fn section_fobj_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_FOBJ, *count = t->nfobj, *bytes = (uint64_t)((uint64_t)t->nfobj * sizeof(*t->fobj)), (const unsigned char *)(t->fobj))";
        fn section_cuei_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_CUEI, *count = t->ncuei, *bytes = (uint64_t)((uint64_t)t->ncuei * sizeof(*t->cuei)), (const unsigned char *)(t->cuei))";
        fn section_anis_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_ANIS, *count = t->nanis, *bytes = (uint64_t)((uint64_t)t->nanis * sizeof(*t->anis)), (const unsigned char *)(t->anis))";
        fn section_anil_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_ANIL, *count = t->nanil, *bytes = (uint64_t)((uint64_t)t->nanil * sizeof(*t->anil)), (const unsigned char *)(t->anil))";
        fn section_zref_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_ZREF, *count = t->nzref, *bytes = (uint64_t)((uint64_t)t->nzref * sizeof(*t->zref)), (const unsigned char *)(t->zref))";
        fn section_sref_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SREF, *count = t->nsref, *bytes = (uint64_t)((uint64_t)t->nsref * sizeof(*t->sref)), (const unsigned char *)(t->sref))";
        fn section_pmod_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_PMOD, *count = t->npmod, *bytes = (uint64_t)((uint64_t)t->npmod * sizeof(*t->pmod)), (const unsigned char *)(t->pmod))";
        fn section_need_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_NEED, *count = t->nneed, *bytes = (uint64_t)((uint64_t)t->nneed * sizeof(*t->need)), (const unsigned char *)(t->need))";
        fn section_acct_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_ACCT, *count = t->nacct, *bytes = (uint64_t)((uint64_t)t->nacct * sizeof(*t->acct)), (const unsigned char *)(t->acct))";
        fn section_kids_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_KIDS, *count = t->nkids, *bytes = (uint64_t)((uint64_t)t->nkids * sizeof(*t->kids)), (const unsigned char *)(t->kids))";
        fn section_door_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_DOOR, *count = t->ndoor, *bytes = (uint64_t)((uint64_t)t->ndoor * sizeof(*t->door)), (const unsigned char *)(t->door))";
        fn section_dron_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_DRON, *count = t->ndron, *bytes = (uint64_t)((uint64_t)t->ndron * sizeof(*t->dron)), (const unsigned char *)(t->dron))";
        fn section_refp_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_REFP, *count = t->nrefp, *bytes = (uint64_t)((uint64_t)t->nrefp * sizeof(*t->refp)), (const unsigned char *)(t->refp))";
        fn section_spwn_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SPWN, *count = t->nspwn, *bytes = (uint64_t)((uint64_t)t->nspwn * sizeof(*t->spwn)), (const unsigned char *)(t->spwn))";
        fn section_dkey_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_DKEY, *count = t->ndkey, *bytes = (uint64_t)((uint64_t)t->ndkey * sizeof(*t->dkey)), (const unsigned char *)(t->dkey))";
        fn section_defr_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_DEFR, *count = t->ndefr, *bytes = (uint64_t)((uint64_t)t->ndefr * sizeof(*t->defr)), (const unsigned char *)(t->defr))";
        fn section_bclk_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_BCLK, *count = t->nbclk, *bytes = (uint64_t)((uint64_t)t->nbclk * sizeof(*t->bclk)), (const unsigned char *)(t->bclk))";
        fn section_hwcf_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_HWCF, *count = t->nhwcf, *bytes = (uint64_t)((uint64_t)t->nhwcf * sizeof(*t->hwcf)), (const unsigned char *)(t->hwcf))";
        fn section_turt_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_TURT, *count = t->nturt, *bytes = (uint64_t)((uint64_t)t->nturt * sizeof(*t->turt)), (const unsigned char *)(t->turt))";
        fn section_smov_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_SMOV, *count = t->nsmov, *bytes = (uint64_t)((uint64_t)t->nsmov * sizeof(*t->smov)), (const unsigned char *)(t->smov))";
        fn section_bayf_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_BAYF, *count = t->nbayf, *bytes = (uint64_t)((uint64_t)t->nbayf * sizeof(*t->bayf)), (const unsigned char *)(t->bayf))";
        fn section_rrcs_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_RRCS, *count = t->nrrcs, *bytes = (uint64_t)((uint64_t)t->nrrcs * sizeof(*t->rrcs)), (const unsigned char *)(t->rrcs))";
        fn section_viewm_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_VIEWM, *count = t->nviewm, *bytes = (uint64_t)((uint64_t)t->nviewm * sizeof(*t->viewm)), (const unsigned char *)(t->viewm))";
        fn section_adapt_c(t: *const JoinTables, kind: &mut u32, count: &mut u32, bytes: &mut u64) -> *const u8 =
            "(*kind = JOIN_SEC_ADAPT, *count = t->nadapt, *bytes = (uint64_t)((uint64_t)t->nadapt * sizeof(*t->adapt)), (const unsigned char *)(t->adapt))";
        fn tables_gravq_c(t: *const JoinTables, i: u32) -> *const u8 = "(const unsigned char *)&t->gravq[i]";
        fn cap_fail_write_c() = "(void)join_fail_cap(JOIN_WHY_PACKAGE_WRITE, \"write\")";
    }
    constants {
        JOIN_PORD_MANAGER = pathing_manager::global::INSTANCE.rva;
        JOIN_PORD_LIST = pathing_manager::ORDERS;
        JOIN_PORD_LOCK = pathing_manager::ORDER_LOCK;
        JOIN_PORD_LOCK_IAT = image::global::IMPORT_ENTER_CRITICAL_SECTION.rva;
        JOIN_PORD_UNLOCK_IAT = pathing_manager::global::ORDER_UNLOCK_IMPORT.rva;
        JOIN_SHAPE_UPDATE = body::function::UPDATE_SHAPE.rva;
        JOIN_BOOTEV_CLASSES = events_hold::HELD_CLASSES;
        JOIN_BOOTEV_FN = event_system::function::PROCESS_DUE_EVENTS.rva;
        JOIN_BOOTEV_THUNK = patches_install::BOOTEV_SLOT;
        JOIN_BOOTEV_SITES = patches_install::BOOTEV_SITES.len();
        JOIN_JOBINIT_THUNK = patches_install::JOBINIT_SLOT;
        JOIN_JOBINIT_SITE = patches_install::JOBINIT_SITE.rva;
        JOIN_JOBINIT_FN = job_engine::proposed::function::INIT.rva;
        JOIN_EVQT_RUNTIME = EVQT_RUNTIME;
        JOIN_EVQT_PAYLOAD = EVQT_PAYLOAD;
        JOIN_IDMAP_BITS = ids_map::MAP_BITS;
        JOIN_UNMAPPED_SET = imports_observe::UNMAPPED_SET;
        JOIN_PACKAGE_VERSION = PACKAGE_VERSION;
        JOIN_STRICT = STRICT;
        WORLD_KEY_SAVED = KEY_SAVED;
        SNAPSHOT_VIEW_NAV = VIEW_NAV;
        SNAPSHOT_VIEW_DRIFT = VIEW_DRIFT;
        SNAPSHOT_VIEW_BARE = VIEW_BARE;
        SNAPSHOT_VIEWS = VIEWS;
        WORLD_KEY_NONE = KEY_NONE;
        JOIN_MAX_RECORDS = MAX_RECORDS;
        JOIN_ROOTS = ROOTS;
        JOIN_CUE_DEPTH = cues_name::CUE_DEPTH;
        JOIN_CUE_CREATORS = cues_name::CUE_CREATORS;
        JOIN_CUE_LIST_MAX = keys_cache::LIST_MAX;
        JOIN_CTX_PREV = ai_script_context::LIST_PREV;
        JOIN_CTX_NEXT = ai_script_context::LIST_NEXT;
        JOIN_CTX_SCRIPT = ai_script_context::SCRIPT;
        JOIN_CTX_ENTITY = ai_script_context::ENTITY;
        JOIN_CUE_PARENT = cue::PARENT;
        JOIN_CUE_DEF = cue::DEFINITION;
        JOIN_CUE_CREATOR = cue::CREATOR;
        JOIN_CUE_ROOT = cue::ROOT;
        JOIN_CUE_STATE = cue::STATE;
        JOIN_CUE_CHILDREN = cue::SUB_CUES;
        JOIN_CUE_INSTANCES = cue::CREATED_INSTANCES;
        JOIN_CUE_ACTIVATION = cue::ACTIVATION;
        JOIN_CUE_VTABLE = cue::global::VTABLE.rva;
        JOIN_CUEI_TABLE = script_value_table::global::INSTANCE.rva;
        JOIN_CUEI_TYPE = script_value_table::proposed::TYPE_CUE;
        JOIN_CUEI_POINTER = cue::SCRIPT_REF_BASE;
        WORLD_KEY_CREATED = KEY_CREATED;
        JOIN_DIR_TREE = ai_director::proposed::WAKE_TREE;
        JOIN_TREE_FIRST = ai_wake_tree::proposed::LEFTMOST.offset;
        JOIN_TREE_SIZE = ai_wake_tree::proposed::SIZE;
        JOIN_NODE_KEY = ai_wake_tree::proposed::NODE_KEY;
        JOIN_NODE_CTX = ai_wake_tree::proposed::NODE_CONTEXT.offset;
        JOIN_DIR_VEC = ai_director::WAKE_VECTORS;
        JOIN_DIR_VEC_INDEX = ai_director::WAKE_VECTOR_INDEX;
        JOIN_CTX_MASK = ai_script_context::WAKE_MASK;
        JOIN_CTX_REASON = ai_script_context::WAKE_REASON;
        JOIN_CTX_DUE = ai_script_context::WAKE_TIME;
        JOIN_CTX_VEC = ai_script_context::WAKE_POSITIONS;
        JOIN_ROW_SIDE = ROW_SIDE;
        JOIN_WHY_CAPTURE = WHY_CAPTURE;
        JOIN_WHY_MISMATCH = WHY_MISMATCH;
        JOIN_CTX_NODE = ai_script_context::WAKE_NODE;
        JOIN_MD_HEAP = md_scheduler::HEAP;
        JOIN_MD_RELEASE = md_scheduler::RELEASE_LIST;
        JOIN_MD_QUEUED = md_scheduler::proposed::QUEUED_LIST;
        JOIN_EVENT_CONTEXT = event::CONTEXT;
        MAX_PATH = PATH_UNITS;
        JOIN_KEYS_TABLES = KEYS_TABLES;
        JOIN_KEYS_ATTENTION_ACTOR = KEYS_ATTENTION_ACTOR;
        JOIN_FLIGHT_STATE = FLIGHT_STATE;
        JOIN_AGENT_VALUES = AGENT_VALUES;
        JOIN_AGENT_MADE = AGENT_MADE;
        JOIN_AGENT_FLAGS = AGENT_FLAGS;
        JOIN_DOCK_VECTORS = DOCK_VECTORS;
        JOIN_LIVEF_BITS = LIVEF_BITS;
        JOIN_LDC_STATE = LDC_STATE;
        JOIN_LDC_ACCEL = LDC_ACCEL;
        JOIN_NAVT_VECTORS = NAVT_VECTORS;
        JOIN_AGTT_FIELDS = AGTT_FIELDS;
        JOIN_AGTT_FLAGS = AGTT_FLAGS;
        JOIN_AGTT_WAY = AGTT_WAY;
        JOIN_AGCB_BYTES = AGCB_BYTES;
        JOIN_GRAVB_ROLES = GRAVB_ROLES;
        JOIN_IKV_STATE = IKV_STATE;
        JOIN_IKV_GROUPS = IKV_GROUPS;
        JOIN_IKV_JOINTS = IKV_JOINTS;
        JOIN_SHPW_WORDS = SHPW_WORDS;
        JOIN_NPCA_BYTES = NPCA_BYTES;
        JOIN_BNDS_WORDS = BNDS_WORDS;
        JOIN_OMGS_BYTES = OMGS_BYTES;
        JOIN_RESV_BOX_BYTES = RESV_BOX_BYTES;
        JOIN_UNDK_BYTES = UNDK_BYTES;
        JOIN_ANIS_KEYS = ANIS_KEYS;
        JOIN_DEFR_TRADE = DEFR_TRADE;
        JOIN_DEFR_UNIT = DEFR_UNIT;
        JOIN_DEFR_ARRIVED = trade_cargo_arrived_event::global::VTABLE.rva;
        JOIN_DEFR_RETURN = return_unit_event::global::VTABLE.rva;
    }
    layouts {
        type join_ctx_rec = CtxRecord { owner: owner, script: script, klass: klass, version: version };
        type join_md_rec = MdRecord { name: name, root: root, time: time, activation: activation, seq: seq, kind: kind,
                                      ordinal: ordinal, state: state };
        type join_key_cache = KeyCache { at: at, key: key };
        type join_cuei_rec = CueiRecord { runtime: runtime, ordinal: ordinal, reserved: reserved };
        type join_wake_rec = WakeRecord { owner: owner, script: script, due: due, klass: klass, version: version,
                                          reason: reason, flags: flags };
        type join_vec_rec = VecRecord { owner: owner, script: script, klass: klass, version: version, vector: vector,
                                        position: position, mask: mask, pad: pad };
        type join_id_rec = IdRecord { runtime: runtime, portable: portable, klass: klass, pad: pad };
        type join_gone_rec = GoneRecord { portable: portable };
        type join_health_rec = HealthRecord { portable: portable, hull: hull, value: value, changed: changed,
                                              maximum: maximum, flags: flags, count: count };
        type join_pose_rec = PoseRecord { portable: portable, kind: kind, form: form, xyz: xyz };
        type join_shield_rec = ShieldRecord { portable: portable, delay: delay, rate: rate, factor: factor, mods: mods,
                                              flags: flags };
        type join_nav_bank = NavBank { xyz: xyz, ref: refs, eta: eta, pending_ref: pending_ref,
                                       pending_count: pending_count, mode: mode, arrived: arrived, notified: notified,
                                       layer: layer, pending_state: pending_state };
        type join_nav_rec = NavRecord { portable: portable, refresh: refresh, params_due: params_due,
                                        probe_due: probe_due, relation: relation, params_on: params_on,
                                        probe_on: probe_on, flags: flags, pad: pad, bank: bank };
        type join_attn_rec = AttnRecord { portable: portable, due: due, level: level, flags: flags };
        type join_key_rec = KeyRecord { key: key, table: table, actor: actor };
        type join_region_rec = RegionRecord { region: region, last: last, due: due, field: field, flags: flags };
        type join_flight_rec = FlightRecord { portable: portable, kind: kind, flags: flags, segments: segments,
                                              pairs: pairs, state: state, reserved: reserved };
        type join_dock_rec = DockRecord { portable: portable, kind: kind, flags: flags, time: time,
                                          animation: animation, option: option, reserved: reserved, xyz: xyz };
        type join_agent_rec = AgentRecord { portable: portable, value: value, flag: flag, waypoints: waypoints,
                                            pending: pending, members: members, formation: formation,
                                            waited: waited, made: made };
        type join_viewf_rec = ViewfRecord { portable: portable, flags: flags, attention: attention };
        type join_viewp_rec = ViewpRecord { portable: portable, pose: pose };
        type join_shoot_rec = ShootRecord { portable: portable, lastshot: lastshot, ctl: ctl, aim: aim, ctl_vt: ctl_vt,
                                            wflags: wflags, cflags: cflags, has_ctl: has_ctl, pad: pad, tol: tol };
        type join_attk_rec = AttkRecord { portable: portable, attacker: attacker, times: times, method: method,
                                          pad: pad };
        type join_livef_rec = LivefRecord { portable: portable, set: set, clear: clear };
        type join_spec_rec = SpecRecord { portable: portable, kind: kind, flags: flags, klass: klass, trunc: trunc,
                                          interval: interval, last: last };
        type join_navc_rec = NavcRecord { portable: portable, cache: cache };
        type join_jobs_rec = JobsRecord { hash: hash, value: value, index: index, active: active, waiting: waiting };
        type join_body_rec = BodyRecord { portable: portable, which: which, flags: flags, pose: pose, motion: motion,
                                          pad: pad, pre: pre, delta: delta };
        type join_bupd_rec = BupdRecord { portable: portable, last: last };
        type join_ldc_rec = LdcRecord { portable: portable, state: state, kind: kind, pad: pad };
        type join_navt_rec = NavtRecord { portable: portable, xyz: xyz };
        type join_nmesh_rec = NmeshRecord { v: v };
        type join_agtt_rec = AgttRecord { portable: portable, v: v, fly: fly, flag: flag };
        type join_agcb_rec = AgcbRecord { portable: portable, block: block };
        type join_pbnk_rec = PbnkRecord { portable: portable, flags: flags, pad: pad, bank: bank, tail: tail };
        type join_pend_rec = PendRecord { portable: portable, word: word, pad: pad };
        type join_gravb_rec = GravbRecord { portable: portable, role: role, v: v };
        type join_viewl_rec = ViewlRecord { portable: portable, live: live, player: player, pad: pad };
        type join_ikv_rec = IkvRecord { portable: portable, group: group, joint: joint, pad: pad, state: state };
        type join_rcnt_rec = RcntRecord { portable: portable, count: count, pad: pad };
        type join_ecos_rec = EcosRecord { portable: portable, next: next, last: last };
        type join_shpw_rec = ShpwRecord { portable: portable, word: word };
        type join_trdn_rec = TrdnRecord { portable: portable, next: next };
        type join_npca_rec = NpcaRecord { portable: portable, flags: flags, index: index, stamps: stamps };
        type join_jobg_rec = JobgRecord { hash: hash, word: word };
        type join_code_rec = CodeRecord { counter: counter, seed: seed };
        type join_engr_rec = EngrRecord { portable: portable, ramp_time: ramp_time, ramp_word: ramp_word,
                                          travel_time: travel_time, travel_factor: travel_factor, pad: pad };
        type join_shgr_rec = ShgrRecord { container: container, ship: ship, key: key, pad: pad, value: value,
                                          changed: changed };
        type join_bnds_rec = BndsRecord { portable: portable, word: word, pad: pad };
        type join_omgs_rec = OmgsRecord { portable: portable, which: which, pad: pad, data: data };
        type join_resv_rec = ResvRecord { zone: zone, owner: owner, index: index, box: space, expiry: expiry };
        type join_conn_rec = ConnRecord { owner: owner, id: id, peer_owner: peer_owner, peer_id: peer_id };
        type join_warp_rec = WarpRecord { portable: portable, time: time, index: index, flags: flags, xform: xform };
        type join_ares_rec = AresRecord { portable: portable, ref: refs, flags: flags, reserved: reserved, bank: bank };
        type join_lstn_rec = LstnRecord { source: source, owner: owner, script: script, type: event_type, index: index,
                                          kind: kind, flags: flags };
        type join_undk_rec = UndkRecord { portable: portable, ref: refs, flags: flags, reserved: reserved,
                                          state: state };
        type join_srcs_rec = SrcsRecord { owner: owner, script: script, source: source, kind: kind, index: index,
                                          flags: flags, reserved: reserved };
        type join_fobj_rec = FobjRecord { region: region, object: object, field: field, index: index, flags: flags,
                                          reserved: reserved };
        type join_anis_rec = AnisRecord { portable: portable, part: part, stages: stages, flags: flags,
                                          pending: pending, first: first, sig: sig, start: start, w70: w70, w78: w78,
                                          w80: w80, keys: keys, state: state, next: next };
        type join_anil_rec = AnilRecord { portable: portable, part: part, place: place, flag: flag, reserved: reserved,
                                          cls: cls, pad: pad, target: target };
        type join_zref_rec = ZrefRecord { zone: zone, count: count, pad: pad, time: time };
        type join_sref_rec = SrefRecord { kind: kind, pad: pad, value: value };
        type join_pmod_rec = PmodRecord { portable: portable, next: next, since: since };
        type join_need_rec = NeedRecord { portable: portable, ware: ware, amount: amount, which: which, flags: flags,
                                          pad: pad };
        type join_acct_rec = AcctRecord { portable: portable, account: account };
        type join_kids_rec = KidsRecord { parent: parent, child: child, bucket: bucket, index: index };
        type join_door_rec = DoorRecord { portable: portable, flags: flags };
        type join_dron_rec = DronRecord { portable: portable, pending: pending, user: user };
        type join_refp_rec = RefpRecord { portable: portable, ware: ware, buy: buy, sell: sell, which: which,
                                          pad: pad };
        type join_spwn_rec = SpwnRecord { portable: portable, region: region, sector: sector, field: field, area: area,
                                          flags: flags, pad: pad };
        type join_dkey_rec = DkeyRecord { portable: portable, key: key };
        type join_defr_rec = DefrRecord { portable: portable, cls: cls, index: index, time: time, stamp: stamp,
                                          word: word, seller: seller, buyer: buyer, partner: partner, amount: amount,
                                          flags: flags };
        type join_bclk_rec = BclkRecord { id: id, over_tick: over_tick, motion: motion, slot: slot, start: start,
                                          whole: whole };
        type join_turt_rec = TurtRecord { portable: portable, next: next };
        type join_smov_rec = SmovRecord { portable: portable, xf: xf };
        type join_bayf_rec = BayfRecord { portable: portable, flag: flag, pad: pad };
        type join_viewm_rec = ViewmRecord { portable: portable, motion: motion };
        type join_adapt_rec = AdaptRecord { entry_start: entry_start, cursor: cursor, tick_rate_epoch: tick_rate_epoch,
                                            tick_rate_start: tick_rate_start, protocol_version: protocol_version,
                                            kmax: kmax, epoch: epoch, k: k, lag: lag, pilot_delay: pilot_delay,
                                            dropped_mask: dropped_mask, follows: follows, tick_hz: tick_hz,
                                            flags: flags };
        type join_evqt_rec = EvqtRecord { portable: portable, cls: cls, type: event_type, index: index, flags: flags,
                                          time: time };
    }
    opaque {
        type join_tables = JoinTables;
        type join_buf = JoinBuf;
        type join_engine = JoinEngine;
        type join_gate_rec = JoinGate;
    }
}
