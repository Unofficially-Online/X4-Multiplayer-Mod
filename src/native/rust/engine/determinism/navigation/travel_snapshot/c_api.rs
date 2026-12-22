//! Travel snapshot's C exports, the gate's shared variables and the path identity cache interface.
use core::ffi::CStr;

use x4::c::{Opaque, Word, c_char, c_int, c_uint, flag, row};
use crate::win_ffi::{c_long, c_ulong};
use x4::data::{navigation_agent, pathing_batch_job, pathing_manager};
use x4::{Address, CText};

use super::types::{BUDGET_BIT, CAPACITY, KEY_CREATED, KEY_NONE, Member, Receipt, WAIT_MS};
use super::x4_needs::{FLAG, JOB_OFFSET, LOADS, PAD, READ_WORD};
use super::{agents_read, jobs_count, lua_export, pass_apply, pins_verify, sites_install, status_write};

/// Change the stage the gate and the joiner report.
pub fn set_stage(name: &'static CStr) {
    stage.set(name.as_ptr());
}

/// The current stage, including one set directly by C.
pub fn current_stage() -> CText {
    CText::from_c(stage.get())
}

/// An output that C always dereferences, zeroed before the guarded walk.
fn cleared(pointer: *mut u64) -> Word<u64> {
    let word = Word::from_c(pointer).expect("snapshot counter");
    word.set(0);
    word
}

/// Reset in the order of C's chained assignment, then walk into the caller's own counters.
fn snapshot(manager: Address, out: [*mut u64; 6]) -> bool {
    let receipt = Receipt {
        unmapped_flagged: cleared(out[5]),
        unmapped: cleared(out[4]),
        hash: cleared(out[3]),
        fresh: cleared(out[2]),
        flagged: cleared(out[1]),
        agents: cleared(out[0]),
    };
    agents_read::walk(manager, &receipt)
}

/// Take the same walk into MoveWorker's private counters.
pub fn collect(manager: Address, out: &mut [u64; 6]) -> bool {
    let [agents, flagged, fresh, hash, missing, flagged_missing] = out;
    snapshot(manager, [agents, flagged, fresh, hash, missing, flagged_missing])
}

/// A timeout leaves the caller's elapsed time untouched.
fn drain(timeout: u32, waited: *mut u64) -> bool {
    let Some(micros) = jobs_count::drain(timeout) else {
        return false;
    };
    Word::from_c(waited).expect("drain time").set(micros);
    true
}

x4::c_api! {
    module "determinism/navigation/travel_snapshot" prefix x4tsnap;
    functions {
        fn tsnap_swap8(site: c_uint, expected: u64, value: u64) -> c_int =
            flag(sites_install::swap_read(site, expected, value));
        fn tsnap_job_run(job: Option<extern "C" fn(Opaque, Opaque)>, slot: Opaque, scratch: Opaque) =
            jobs_count::run(job, slot, scratch);
        #[hook] fn tsnap_job(slot: Opaque, scratch: Opaque) = jobs_count::dispatch(slot, scratch);
        fn tsnap_snapshot(manager: Address, agents: *mut u64, flagged: *mut u64, fresh: *mut u64,
                         hash: *mut u64, unmapped: *mut u64, unmapped_flagged: *mut u64) -> c_int =
            flag(snapshot(manager, [agents, flagged, fresh, hash, unmapped, unmapped_flagged]));
        fn tsnap_drain(timeout_ms: c_uint, waited_us: *mut u64) -> c_int = flag(drain(timeout_ms, waited_us));
        fn tsnap_take(manager: Address) -> c_int = flag(pass_apply::take(manager));
        fn tsnap_before_release(manager: Address) -> c_int = flag(pass_apply::before_release(manager));
        fn tsnap_after_join(manager: Address) -> c_int = flag(pass_apply::after_join(manager));
        fn tsnap_unpatched_hash(rva: c_uint, length: c_ulong, expected: *const c_char) -> c_int =
            flag(pins_verify::unpatched(rva, length, |bytes| x4::mem::hash_ok_c(bytes, expected)));
        fn tsnap_restore() = sites_install::restore();
        fn tsnap_arm() -> c_int = sites_install::arm();
        fn tsnap_owned() -> c_int = flag(sites_install::owned());
        fn tsnap_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, status_write::write_status);
    }
    lua {
        lua_travel_snapshot = lua_export::travel_snapshot;
        lua_travel_snapshot_status = lua_export::travel_snapshot_status;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn ui_thread() -> u32 = "ui_thread";
        fn travel_installed() -> c_int = "travel_installed";
        fn path_installed() -> c_int = "path_installed";
        fn path_options() -> c_uint = "path_options";
        fn path_det_mask() -> c_uint = "path_det_mask";
        fn accept_ui() -> c_int = "accept_ui()";
        fn activate(on: c_long) -> c_long = "InterlockedExchange(&tsnap_active, on)";
        fn active() -> c_long = "tsnap_active";
        fn failures() -> i64 = "tsnap_failures";
        fn job_started() -> i64 = "InterlockedIncrement64(&tsnap_started)";
        fn job_done() -> i64 = "InterlockedIncrement64(&tsnap_done)";
        fn frames() -> u64 = "tsnap_frames";
        fn add_frame() -> u64 = "++tsnap_frames";
        fn started() -> i64 = "InterlockedCompareExchange64(&tsnap_started, 0, 0)";
        fn done() -> i64 = "InterlockedCompareExchange64(&tsnap_done, 0, 0)";
        fn original(i: c_uint) -> Address = "(unsigned char *)&tsnap_lea_original[i]";
        fn patched(i: c_uint) -> Address = "(unsigned char *)&tsnap_lea_patched[i]";
        fn install_load(site: c_uint, i: c_uint) -> c_int =
            "tsnap_swap16(site, tsnap_lea_original[i], tsnap_lea_patched[i])";
        fn restore_load(site: c_uint, i: c_uint) -> c_int =
            "tsnap_swap16(site, tsnap_lea_patched[i], tsnap_lea_original[i])";
        fn load_installed(i: c_uint) -> c_int = "tsnap_lea_installed[i]";
        fn set_load(i: c_uint, on: c_int) -> c_int = "(tsnap_lea_installed[i] = on)";
        fn id_epoch() = "path_det_id_epoch(&tsnap_id_table, &tsnap_id_count, &tsnap_id_created, &tsnap_gen)";
        fn saved(e: &Member, agent: Address, object: Address, id: u64, kind: &mut c_uint,
                 sealed: &mut u8) -> u64 =
            "path_det_saved(e, tsnap_gen, agent, object, id, kind, &tsnap_lookups, &tsnap_id_hits, sealed)";
        fn world_identity_key(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
    }
    c_vars {
        read_original: u64 = "tsnap_read_original";
        read_patched: u64 = "tsnap_read_patched";
        read_installed: c_int = "tsnap_read_installed";
        installed: c_int = "tsnap_installed";
        restored: c_int = "tsnap_restored";
        idle: c_int = "tsnap_idle";
        released: c_int = "tsnap_released";
        stage: *const c_char = "tsnap_stage";
        tick: u64 = "tsnap_tick";
        seq_count: c_uint = "tsnap_seq_count";
        generation: c_uint = "tsnap_gen";
        lookups: u64 = "tsnap_lookups";
        id_hits: u64 = "tsnap_id_hits";
        walk_created: u64 = "tsnap_walk_created";
    }
    constants {
        PATH_DET_CAPACITY = CAPACITY;
        PATH_DET_BUDGET_BIT = BUDGET_BIT;
        WORLD_KEY_NONE = KEY_NONE;
        WORLD_KEY_CREATED = KEY_CREATED;
        TSNAP_WAIT_MS = WAIT_MS;
        TSNAP_SLOT = JOB_OFFSET;
        TSNAP_AGENT_OBJECT = navigation_agent::COMPONENT;
        TSNAP_FLAG = FLAG;
        TSNAP_PAD = PAD;
        TSNAP_DISP_FLAG = FLAG as u8;
        TSNAP_DISP_PAD = PAD as u8;
        TSNAP_FRESH = pathing_manager::UNASSIGNED_LIST;
        TSNAP_BATCHES = pathing_manager::BATCHES;
        TSNAP_BATCHES_END = pathing_manager::BATCHES_END;
        TSNAP_READ_WORD = READ_WORD;
        TSNAP_LEA_A = LOADS[0].0;
        TSNAP_LEA_B = LOADS[1].0;
        TSNAP_JOB_THUNK = pathing_batch_job::proposed::function::RUN.rva;
    }
    layouts {
        type path_det_member = Member {
            node: node, agent: agent, object: object, controller: controller, runtime: runtime, saved: saved,
            admitted: admitted, klass: klass, gen: generation, sealed_miss: sealed_miss
        };
    }
    c_includes {
        "determinism/navigation/travel_snapshot/c_kept.h";
    }
}
