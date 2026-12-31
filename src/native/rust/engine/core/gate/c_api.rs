//! The gate's C interface. The shell gives C callers and tests direct access to the shared hub statics
//! and getters for the kept-pass lock and digest provider. The imports continue to see those same bytes,
//! including the test overrides and the volatile original-byte view.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::c_void;

use crate::win_ffi::{c_long, c_ulong};
use x4::c::*;
use x4::crt::CBlock;
use x4::lua::LuaState;
use x4::{Address, CText};

use super::actors_sample;
use super::answers_get;
use super::boots_install;
use super::closes_find;
use super::counters_poll;
use super::digest_compute::{self, DIGEST_LENGTH_MAX};
use super::frames_tick;
use super::gates_start;
use super::links_close;
use super::memory_read;
use super::methods_answer;
use super::originals_restore;
use super::paths_release;
use super::pins_check;
use super::prefixes_verify;
use super::rates_compute;
use super::sections_read;
use super::session_reuse;
use super::sites_swap;
use super::state::{self, STATE};
use super::steps_run;
use super::stops_finish;
use super::terms_check;
use super::thunks_make::{self, PageCalls};
use super::types::{
    ACTOR_CAPACITY, ACTOR_DYNAMIC_FIRST, BOOT_LIMIT_MS, CALL_RVA, EXCEPTION_ACCESS_VIOLATION,
    EXCEPTION_GUARD_PAGE, FP_VIEW_IMAGE_SPAN, GateStats, HASH_KEPT_BYTES, HASH_KEPT_PROBES, HASH_KEPT_SLOTS,
    HASH_KEPT_TOTAL, HTCLOSE, HashKept, LOCKSTEP_RNG_SCHEMA, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE,
    MODULE_FROM_ADDRESS, MODULE_PIN, PAGE_EXECUTE_READ, PAGE_READWRITE, PATH_THREAD_MAIN,
    PATH_THREAD_MOVEWORKER, PATH_THREAD_NONE, PATH_THREAD_OTHER, PATH_THREAD_PASS, PF_COMPARE_EXCHANGE128,
    READ_LOCAL_FAST_MAX, REGISTRY_MD_BIT, REQUEST_OPTION, RF_MARGIN_US, RMID_COST_US, RMID_PHASES,
    ReleasedSession, SC_CLOSE, SHAPE_RECORDS, SOLVER_OPTION, TABLE_RVA, THUNK_PAGE_SIZE, TICK_RVA,
    TRAVEL_POST_PARTS, TRAVEL_PRE_PARTS, VK_F4, WM_CLOSE, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_QUIT,
    WM_SYSCOMMAND, WM_SYSKEYDOWN, WM_SYSKEYUP, WORD_RVA, turn,
};
use super::verify_check;
use super::words_encode;

x4::c_api! {
    module "core/gate" prefix x4gate;
    state {
        hash_kept_lock: SRWLOCK = STATE.hash_kept_lock;
        digest_alg: *mut void = STATE.digest_alg;
    }
    hubs {
        stats: GateStats = state::STATS;
        image: Address = state::IMAGE;
        thunk: Address = state::THUNK;
        original_word: u64 = state::ORIGINAL_WORD;
        patched_word: u64 = state::PATCHED_WORD;
        connection: usize = state::CONNECTION;
        secret: [c_char; 33] = state::SECRET;
        digest: [c_char; 65] = state::DIGEST;
        proposal: [c_char; 9] = state::PROPOSAL;
        inputs: [[c_char; 9]; 2] = state::INPUTS;
        wire_version: c_uint = state::WIRE_VERSION;
        wire_clients: c_uint = state::WIRE_CLIENTS;
        wire_lookahead: c_uint = state::WIRE_LOOKAHEAD;
        blob_proposal: [c_char; 481] = state::BLOB_PROPOSAL;
        blob_staged: [c_char; 481] = state::BLOB_STAGED;
        blob_inputs: [[c_char; 481]; 8] = state::BLOB_INPUTS;
        blob_staged_tick: u64 = state::BLOB_STAGED_TICK;
        blob_staged_set: c_int = state::BLOB_STAGED_SET;
        ui_thread: c_ulong = state::UI_THREAD;
        main_thread: c_ulong = state::MAIN_THREAD;
        timeout_ms: c_uint = state::TIMEOUT_MS;
        first_wait_ms: c_uint = state::FIRST_WAIT_MS;
        installed: c_int = state::INSTALLED;
        used: c_int = state::USED;
        gate_check_stride: c_uint = state::GATE_CHECK_STRIDE;
        gate_check_turns: c_uint = state::GATE_CHECK_TURNS;
        gate_check_calls: u64 = state::GATE_CHECK_CALLS;
        previous_game: f64 = state::PREVIOUS_GAME;
        path_original: u128 = state::PATH_ORIGINAL;
        path_patched: u128 = state::PATH_PATCHED;
        path_installed: c_int = state::PATH_INSTALLED;
        path_restored: c_int = state::PATH_RESTORED;
        path_joins: u64 = state::PATH_JOINS;
        path_options: c_uint = state::PATH_OPTIONS;
        rng_seeds: u64 = state::RNG_SEEDS;
        path_pass_open: Volatile<c_long> = state::PATH_PASS_OPEN;
        boot_mode: c_int = state::BOOT_MODE;
        boot_phase: c_int = state::BOOT_PHASE;
        boot_adopted: c_int = state::BOOT_ADOPTED;
        dt_installed: c_int = state::DT_INSTALLED;
        dt_restored: c_int = state::DT_RESTORED;
        saved_dt_bits: u64 = state::SAVED_DT_BITS;
        fixed_dt_bits: u64 = state::FIXED_DT_BITS;
        boot_started: u64 = state::BOOT_STARTED;
        boot_options: u64 = state::BOOT_OPTIONS;
        remote_port: c_uint = state::REMOTE_PORT;
        relay_address: u32 = state::RELAY_ADDRESS;
        rf_frame_open: Volatile<c_long> = state::RF_FRAME_OPEN;
        rmid_open: Volatile<c_long> = state::RMID_OPEN;
        rmid_period: Volatile<i64> = state::RMID_PERIOD;
        rmid_unit: Volatile<i64> = state::RMID_UNIT;
        rmid_unit_gap: Volatile<i64> = state::RMID_UNIT_GAP;
        rmid_window_mean_us: Volatile<i64> = state::RMID_WINDOW_MEAN_US;
        rmid_s: f64 = state::RMID_S;
        rmid_present: i64 = state::RMID_PRESENT;
        rmid_installed: c_int = state::RMID_INSTALLED;
        hash_kept_table: [HashKept; HASH_KEPT_SLOTS] = state::HASH_KEPT_TABLE;
        hash_calls: Volatile<i64> = state::HASH_CALLS;
        hash_kept_hits: Volatile<i64> = state::HASH_KEPT_HITS;
        hash_hashed: Volatile<i64> = state::HASH_HASHED;
        hash_kept_full: Volatile<i64> = state::HASH_KEPT_FULL;
        hash_kept_bytes: u64 = state::HASH_KEPT_BYTES;
        pin_stride: c_uint = state::PIN_STRIDE;
        pin_stride_full: Volatile<i64> = state::PIN_STRIDE_FULL;
        pin_stride_skipped: Volatile<i64> = state::PIN_STRIDE_SKIPPED;
        pin_stride_gap: Volatile<i64> = state::PIN_STRIDE_GAP;
        read_local_fast: c_int = state::READ_LOCAL_FAST;
        gate_play_mode: c_int = state::GATE_PLAY_MODE;
        fp_view_image: Volatile<*const u8> = state::FP_VIEW_IMAGE;
        fp_view_lo: Volatile<*const u8> = state::FP_VIEW_LO;
        fp_view_hi: Volatile<*const u8> = state::FP_VIEW_HI;
        gate_unowned_detail: CText = state::GATE_UNOWNED_DETAIL;
        path_boot_passes: [u64; 3] = state::PATH_BOOT_PASSES;
        actor_find_override: Option<unsafe extern "C" fn(Opaque, u64, c_uint) -> Opaque> =
            state::ACTOR_FIND_OVERRIDE;
        gate_module_pinned: Volatile<c_long> = state::GATE_MODULE_PINNED;
        crash_note_guarded_count: Volatile<c_long> = state::CRASH_NOTE_GUARDED_COUNT;
        released_session: ReleasedSession = state::RELEASED_SESSION;
    }
    functions {
        fn hash_ok(data: *const c_void, length: c_ulong, expected: *const c_char) -> c_int =
            flag(pins_check::hash_ok(Address::new(data as usize), length, CText::from_c(expected)));
        fn digest_hex(data: *const c_void, length: usize, out: *mut c_char) -> c_int =
            digest(data, length, out);
        fn x4_select_running() = verify_check::select_running();
        fn verify() -> c_int = flag(verify_check::verify());
        fn file_ok() -> c_int = flag(verify_check::file_ok());
        fn swap_word(expected: u64, value: u64) -> c_int = flag(sites_swap::swap_word(expected, value));
        fn swap_path(expected: u128, value: u128) -> c_int = flag(sites_swap::swap_path(expected, value));
        fn swap_dt_branch(expected: u16, value: u16) -> c_int =
            flag(sites_swap::swap_dt_branch(expected, value));
        fn restore_dt() = sites_swap::restore_dt();
        fn install_dt() -> c_int = flag(sites_swap::install_dt());
        fn trate_dt_write(hz: c_uint) -> c_int = flag(sites_swap::trate_dt_write(hz));
        fn boot_next(phase: c_int, loading: c_int) -> c_int = sites_swap::boot_next(phase, loading != 0);
        fn accept_ui() -> c_int = flag(sites_swap::accept_ui());
        fn wire_pair() -> c_int = flag(answers_get::wire_pair());
        fn check_turn(k: c_uint) -> c_int = flag(answers_get::check_turn(k));
        fn path_thread_class() -> c_uint = answers_get::path_thread_class();
        fn path_thread_name(c: c_uint) -> CText = answers_get::path_thread_name(c);
        fn boot_limit_ms() -> u64 = answers_get::boot_limit_ms();
        fn world_nav_live_prefixes() -> c_int = flag(prefixes_verify::prefixes_verify());
        fn closed_window() -> c_int = flag(closes_find::close_find());
        fn gate_rate_switched(from: c_uint, to: c_uint) = rates_compute::rate_switched_compute(from, to);
        fn gate_rate_frame_us() -> u64 = rates_compute::frame_cost_compute();
        fn join_catching_up() -> c_int = flag(answers_get::join_catching_up());
        fn gate_original_once(original: Option<extern "C" fn(Opaque, u8)>, frame: Opaque, loading: u8) =
            steps_run::original_once(original, frame, loading);
        fn gate_step(
            original: Option<extern "C" fn(Opaque, u8)>,
            frame: Opaque,
            loading: u8,
            ft_begin: LargeInteger
        ) = steps_run::step(original, frame, loading, ft_begin.0);
        fn pjoin_replay_got(i: c_uint) -> u64 = answers_get::replay_id_get(i);
        fn join_package_line(name: *const c_char, out: *mut c_char, capacity: usize) -> c_int =
            package_line(name, out, capacity);
        fn read_local(source: *const c_void, dest: *mut c_void, bytes: usize) -> c_int =
            flag(memory_read::read_local(address_of(source), slice_mut(dest.cast::<u8>(), bytes)));
        fn sample_read(source: *const c_void, dest: *mut c_void, bytes: usize) -> c_int =
            flag(memory_read::sample_read(address_of(source), slice_mut(dest.cast::<u8>(), bytes)));
        fn hex_words(out: *mut c_char, capacity: usize, words: *const u32, count: c_uint) -> c_int =
            hex_text(out, capacity, words, count);
        fn fp_patch_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(originals_restore::overlaps(address_of(source), bytes));
        fn fp_view_exec_span(base: *const u8, lo: *mut u32, hi: *mut u32) -> c_int = exec_span(base, lo, hi);
        fn fp_patch_view(source: *const c_void, copy: *mut c_void, bytes: usize) =
            originals_restore::patch_view(address_of(source), slice_mut(copy.cast::<u8>(), bytes));
        fn close_connection() = links_close::close_connection();
        fn gate_sites_owned() -> c_int = flag(terms_check::owned());
        fn gate_sites_unowned() -> CText = terms_check::unowned();
        fn make_thunk_using(
            allocate: Option<extern "C" fn(Opaque, usize, c_ulong, c_ulong) -> Opaque>,
            protect: Option<extern "C" fn(Opaque, usize, c_ulong, *mut c_ulong) -> c_int>,
            flush: Option<extern "C" fn(Opaque, *const c_void, usize) -> c_int>,
            release: Option<extern "C" fn(Opaque, usize, c_ulong) -> c_int>
        ) -> Address = thunks_make::make_thunk_using(&PageCalls { allocate, protect, flush, release });
        fn make_thunk() -> Address = thunks_make::make_thunk();
        fn enable_path_experiment(options: c_uint) -> c_int =
            flag(gates_start::enable_path_experiment(options));
        fn path_release(semaphore: Opaque, count: c_long, previous: *mut c_long) -> c_int =
            paths_release::release(semaphore, count, previous);
        fn finish(reason: c_uint) = stops_finish::finish(reason);
        fn gate_tick(frame: Opaque, loading: u8) = frames_tick::tick(frame, loading);
        fn gate_report_text(packet: *mut c_char, capacity: usize) -> c_int =
            frames_tick::report_text_c(packet, capacity);
        fn gate_reply_texts(permit: *mut c_char, stop: *mut c_char) =
            frames_tick::answer_texts_c(permit, stop);
        fn start_gate(
            slot: c_uint,
            port: c_uint,
            token: *const c_char,
            timeout: c_uint,
            initial_digest: *const c_char,
            boot: c_int
        ) -> c_int = start(slot, port, token, timeout, initial_digest, boot);
        fn gate_release(
            used: c_int,
            active: c_int,
            menu: c_int,
            clean: c_int,
            out: *mut c_char,
            cap: usize
        ) -> c_int = session_reuse::gate_release(used, active, menu, clean, out, cap);
        fn gate_pin_module() -> c_int = flag(gates_start::pin_module());
        fn crash_note_guarded(code: c_ulong) -> c_int = flag(memory_read::crash_note_guarded(code));
    }
    lua {
        lua_check_stride = methods_answer::check_stride;
        lua_check_turns = methods_answer::check_turns;
        lua_fast_reads = methods_answer::fast_reads;
        lua_stop = methods_answer::stop;
        lua_runtime_ids_again = session_reuse::runtime_ids_again;
        lua_spent = session_reuse::spent;
        lua_image_take = session_reuse::image_take;
        lua_unhook = session_reuse::unhook;
        lua_image_status = session_reuse::image_status;
        lua_again_state = session_reuse::again_state;
        lua_again_clock_reset = session_reuse::again_clock_reset;
        lua_players_drop = session_reuse::players_drop;
        lua_release = session_reuse::release;
        lua_play_mode = methods_answer::play_mode;
        lua_unowned = methods_answer::unowned;
        lua_observer_status = methods_answer::observer_status;
        lua_view_slots = methods_answer::view_slots;
        lua_actor = actors_sample::actor;
        lua_start = gates_start::start;
        lua_boot = boots_install::boot;
        lua_load_requested = boots_install::load_requested;
        lua_poll = counters_poll::poll;
        lua_radar_warm = methods_answer::radar_warm;
        lua_radar_warm_status = methods_answer::radar_warm_status;
    }
    imports {
        fn reuse_mode_c() -> c_int = "rid_mode";
        fn reuse_on_c() -> c_int = "rid_again_on";
        fn enable_reuse_c() = "rid_again_on = 1";
        fn evict_reused_c(on: c_int) = "rid_again_evict = on";
        fn foreign_reused_c(on: c_int) = "rid_again_foreign = on";
        fn take_image_c(base: Address) -> c_int = "imr_take(base)";
        fn reuse_menu_c() -> c_int = "imr_at_start_menu()";
        fn unhook_image_c(used_now: c_int, active: c_int, menu: c_int) -> c_int =
            "imr_unhook_session(used_now, active, menu)";
        fn image_status_c(out: *mut c_char, cap: usize) -> c_int = "imr_status(out, cap)";
        fn reuse_active_c() -> c_int = "(int)stats.active";
        fn reuse_on_ui_c() -> c_int = "GetCurrentThreadId() == ui_thread";
        fn reset_speech_c() -> f64 = "sclock_again_reset(used)";
        fn mark_radar_reused_c() = "gravidar_again_reused = 1";
        fn zero_radar_clock_c(armed: c_int) -> c_int = "gravidar_again_zero(armed)";
        fn drop_players_c() -> c_int = "pslot_drop_players()";
        fn reuse_clean_c() -> c_int = "imr.done && !imr.after.ranges";
        fn reuse_stop_watch_c() = "swatch_stop()";
        fn reuse_workers_c() -> c_int = "memc_threads_alive()";
        fn give_back_all_c() = "give_back_all()";
        fn give_back_text_c(out: *mut c_char, cap: usize) -> c_int = "give_back_text(out, cap)";
        fn session_free_c(buffers: *mut c_uint) -> i64 = "memc_session_free(buffers)";
        fn sites_text_c(out: *mut c_char, cap: usize, most: c_uint, held: *mut i64) -> c_int =
            "memc_sites_text(out, cap, most, held)";
        fn virtual_live_c() -> i64 = "memc_virtual_live";
        fn session_lost_c() -> c_uint = "memc_session.lost";
        fn radar_warm_arm_c() -> c_int = "rwarm_arm()";
        fn radar_warm_status_c(out: *mut c_char, cap: usize) -> c_int = "rwarm_status(out, cap)";
        fn status_done_c(name: CText, out: *mut c_char, cap: usize, answer: c_int) -> c_int =
            "srow_done(name, out, cap, answer)";
        fn image_size() -> u32 = "x4_builds[x4_build].image_size";
        fn build_count() -> c_uint = "X4_BUILDS";
        fn build_timestamp(i: c_uint) -> u32 = "x4_builds[i].timestamp";
        fn build_image_size(i: c_uint) -> u32 = "x4_builds[i].image_size";
        fn build_size(i: c_uint) -> u64 = "(uint64_t)x4_builds[i].size";
        fn build_sha(i: c_uint) -> CText = "x4_builds[i].sha256";
        fn running_image_c() -> Address = "(unsigned char *)GetModuleHandleW(NULL)";
        fn module_path_c(path: *mut c_void, size: c_ulong) -> c_ulong =
            "GetModuleFileNameW(NULL, path, size)";
        fn pin_sha_c(rva: usize, length: c_ulong, expected: CText) -> CText =
            "x4_pin_sha(rva, length, expected)";
        fn pin_sha_copy_c(length: c_ulong, expected: CText) -> CText = "x4_pin_sha_copy(length, expected)";
        fn issued() -> u64 = "stats.issued";
        fn tick_dt() -> f64 = "gate_tick_dt()";
        fn tick_hz_valid(hz: c_uint) -> c_int = "gate_tick_hz_valid(hz)";
        fn wire_version() -> c_uint = "wire_version";
        fn wire_clients() -> c_uint = "wire_clients";
        fn thunk_page() -> Address = "thunk";
        fn pass_open_c() -> c_long = "InterlockedCompareExchange(&path_pass_open, 0, 0)";
        fn portable_wire_enabled_c() -> c_uint = "portable_wire_enabled";
        fn portable_wire_startup_ms() -> c_uint = "portable_wire_startup_ms";
        fn join_based_c() -> c_int = "join_rx.based";
        fn join_handover() -> u64 = "join_rx.handover";
        fn join_lua_c() -> *const c_char = "join_rx.t.lua";
        fn join_lua_len_c() -> usize = "join_rx.t.lua_len";
        fn join_replay_max() -> c_uint = "JOIN_IDS_REPLAY_MAX";
        fn join_replay_got(i: c_uint) -> u64 = "join_ids_replay_got[i]";
        fn copy_guarded_c(dest: *mut u8, source: Address, bytes: usize) -> c_int =
            "read_copy_guarded(dest, source, bytes)";
        fn sample_guarded_c(dest: *mut u8, source: Address, bytes: usize) -> c_int =
            "sample_copy_guarded(dest, source, bytes)";
        fn process_read_c(s: Address, d: *mut u8, n: usize) -> c_int =
            "({ SIZE_T got = 0; ReadProcessMemory(GetCurrentProcess(), s, d, n, &got) && got == n; })";
        fn thunk_slot_ready_c(offset: c_uint) -> c_int = "thunk_slot_ready(offset)";
        fn peek_c(k: c_uint, w: *mut u64, l: *mut i64) -> c_int =
            "({ MSG m; int r = PeekMessageW(&m, 0, k, k, 0); if (r) *w = m.wParam, *l = m.lParam; r; })";
        fn own_predict_rate_switched(from: c_uint, to: c_uint) = "opred_rate_switched(from, to)";
        fn pilot_predict_rate_switched(from: c_uint, to: c_uint) = "predict_rate_switched(from, to)";
        fn frames_fps() -> c_uint = "rf_fps";
        fn parked_c() -> c_int = "park_armed";
        fn frames_ready_c() -> c_long = "InterlockedCompareExchange(&rf_ready_flag, 0, 0)";
        fn frames_drawn() -> u64 = "rf_frames";
        fn frames_estimate() -> i64 = "rf_estimate";
        fn mid_estimate() -> i64 = "rmid_estimate";
        fn frames_us(ticks: i64) -> u64 = "rf_us(ticks)";
        fn foreign_overlaps_c(s: Address, n: usize) -> c_int = "foreign_overlaps(s, n)";
        fn foreign_unpatch_c(s: Address, c: *mut u8, n: usize) = "foreign_unpatch_copy(s, c, n)";
        fn osolv_overlaps_c(s: Address, n: usize) -> c_int = "osolv_overlaps(s, n)";
        fn osolv_unpatch_c(s: Address, c: *mut u8, n: usize) = "osolv_unpatch_copy(s, c, n)";
        fn nsolv_overlaps_c(s: Address, n: usize) -> c_int = "nsolv_overlaps(s, n)";
        fn nsolv_unpatch_c(s: Address, c: *mut u8, n: usize) = "nsolv_unpatch_copy(s, c, n)";
        fn xrcp_overlaps_c(s: Address, n: usize) -> c_int = "xrcp_overlaps(s, n)";
        fn xrcp_unpatch_c(s: Address, c: *mut u8, n: usize) = "xrcp_unpatch_copy(s, c, n)";
        fn pcol_overlaps_c(s: Address, n: usize) -> c_int = "pcol_overlaps(s, n)";
        fn pcol_unpatch_c(s: Address, c: *mut u8, n: usize) = "pcol_unpatch_copy(s, c, n)";
        fn pmath_overlaps_c(s: Address, n: usize) -> c_int = "pmath_overlaps(s, n)";
        fn pmath_unpatch_c(s: Address, c: *mut u8, n: usize) = "pmath_unpatch_copy(s, c, n)";
        fn nrw_overlaps_c(s: Address, n: usize) -> c_int = "nrw_overlaps(s, n)";
        fn nrw_unpatch_c(s: Address, c: *mut u8, n: usize) = "nrw_unpatch_copy(s, c, n)";
        fn scw_overlaps_c(s: Address, n: usize) -> c_int = "scw_overlaps(s, n)";
        fn scw_unpatch_c(s: Address, c: *mut u8, n: usize) = "scw_unpatch_copy(s, c, n)";
        fn navs_overlaps_c(s: Address, n: usize) -> c_int = "navs_overlaps(s, n)";
        fn navs_unpatch_c(s: Address, c: *mut u8, n: usize) = "navs_unpatch_copy(s, c, n)";
        fn pdec_overlaps_c(s: Address, n: usize) -> c_int = "pdec_overlaps(s, n)";
        fn pdec_unpatch_c(s: Address, c: *mut u8, n: usize) = "pdec_unpatch_copy(s, c, n)";
        fn pbud_overlaps_c(s: Address, n: usize) -> c_int = "pbud_overlaps(s, n)";
        fn pbud_unpatch_c(s: Address, c: *mut u8, n: usize) = "pbud_unpatch_copy(s, c, n)";
        fn ptf_overlaps_c(s: Address, n: usize) -> c_int = "ptf_overlaps(s, n)";
        fn ptf_unpatch_c(s: Address, c: *mut u8, n: usize) = "ptf_unpatch_copy(s, c, n)";
        fn bpose_overlaps_c(s: Address, n: usize) -> c_int = "bpose_overlaps(s, n)";
        fn bpose_unpatch_c(s: Address, c: *mut u8, n: usize) = "bpose_unpatch_copy(s, c, n)";
        fn fr_len_overlaps_c(s: Address, n: usize) -> c_int = "fr_len_overlaps(s, n)";
        fn fr_len_unpatch_c(s: Address, c: *mut u8, n: usize) = "fr_len_unpatch_copy(s, c, n)";
        fn sinit_overlaps_c(s: Address, n: usize) -> c_int = "sinit_overlaps(s, n)";
        fn sinit_unpatch_c(s: Address, c: *mut u8, n: usize) = "sinit_unpatch_copy(s, c, n)";
        fn ppar_overlaps_c(s: Address, n: usize) -> c_int = "ppar_overlaps(s, n)";
        fn ppar_unpatch_c(s: Address, c: *mut u8, n: usize) = "ppar_unpatch_copy(s, c, n)";
        fn ppass_overlaps_c(s: Address, n: usize) -> c_int = "ppass_overlaps(s, n)";
        fn ppass_unpatch_c(s: Address, c: *mut u8, n: usize) = "ppass_unpatch_copy(s, c, n)";
        fn travel_overlaps_c(s: Address, n: usize) -> c_int = "travel_overlaps(s, n)";
        fn travel_unpatch_c(s: Address, c: *mut u8, n: usize) = "travel_unpatch_copy(s, c, n)";
        fn seta_overlaps_c(s: Address, n: usize) -> c_int = "seta_overlaps(s, n)";
        fn seta_unpatch_c(s: Address, c: *mut u8, n: usize) = "seta_unpatch_copy(s, c, n)";
        fn park_overlaps_c(s: Address, n: usize) -> c_int = "park_overlaps(s, n)";
        fn park_unpatch_c(s: Address, c: *mut u8, n: usize) = "park_unpatch_copy(s, c, n)";
        fn gshadow_overlaps_c(s: Address, n: usize) -> c_int = "gshadow_overlaps(s, n)";
        fn gshadow_unpatch_c(s: Address, c: *mut u8, n: usize) = "gshadow_unpatch_copy(s, c, n)";
        fn gplay_overlaps_c(s: Address, n: usize) -> c_int = "gplay_overlaps(s, n)";
        fn gplay_unpatch_c(s: Address, c: *mut u8, n: usize) = "gplay_unpatch_copy(s, c, n)";
        fn gturn_overlaps_c(s: Address, n: usize) -> c_int = "gturn_overlaps(s, n)";
        fn gturn_unpatch_c(s: Address, c: *mut u8, n: usize) = "gturn_unpatch_copy(s, c, n)";
        fn pvehk_now_overlaps_c(s: Address, n: usize) -> c_int = "pvehk_now_overlaps(s, n)";
        fn pvehk_now_unpatch_c(s: Address, c: *mut u8, n: usize) = "pvehk_now_unpatch_copy(s, c, n)";
        fn fnot_overlaps_c(s: Address, n: usize) -> c_int = "fnot_overlaps(s, n)";
        fn fnot_unpatch_c(s: Address, c: *mut u8, n: usize) = "fnot_unpatch_copy(s, c, n)";
        fn uipev_overlaps_c(s: Address, n: usize) -> c_int = "uipev_overlaps(s, n)";
        fn uipev_unpatch_c(s: Address, c: *mut u8, n: usize) = "uipev_unpatch_copy(s, c, n)";
        fn scf_overlaps_c(s: Address, n: usize) -> c_int = "scf_overlaps(s, n)";
        fn scf_unpatch_c(s: Address, c: *mut u8, n: usize) = "scf_unpatch_copy(s, c, n)";
        fn tsig_overlaps_c(s: Address, n: usize) -> c_int = "tsig_overlaps(s, n)";
        fn tsig_unpatch_c(s: Address, c: *mut u8, n: usize) = "tsig_unpatch_copy(s, c, n)";
        fn phyc_overlaps_c(s: Address, n: usize) -> c_int = "phyc_overlaps(s, n)";
        fn phyc_unpatch_c(s: Address, c: *mut u8, n: usize) = "phyc_unpatch_copy(s, c, n)";
        fn dring_overlaps_c(s: Address, n: usize) -> c_int = "dring_overlaps(s, n)";
        fn dring_unpatch_c(s: Address, c: *mut u8, n: usize) = "dring_unpatch_copy(s, c, n)";
        fn rwalk_overlaps_c(s: Address, n: usize) -> c_int = "rwalk_overlaps(s, n)";
        fn rwalk_unpatch_c(s: Address, c: *mut u8, n: usize) = "rwalk_unpatch_copy(s, c, n)";
        fn txf_overlaps_c(s: Address, n: usize) -> c_int = "txf_overlaps(s, n)";
        fn arng_overlaps_c(s: Address, n: usize) -> c_int = "arng_overlaps(s, n)";
        fn txf_unpatch_c(s: Address, c: *mut u8, n: usize) = "txf_unpatch_copy(s, c, n)";
        fn arng_unpatch_c(s: Address, c: *mut u8, n: usize) = "arng_unpatch_copy(s, c, n)";
        fn lkey_overlaps_c(s: Address, n: usize) -> c_int = "lkey_overlaps(s, n)";
        fn lkey_unpatch_c(s: Address, c: *mut u8, n: usize) = "lkey_unpatch_copy(s, c, n)";
        fn cpf_overlaps_c(s: Address, n: usize) -> c_int = "cpf_overlaps(s, n)";
        fn cpf_unpatch_c(s: Address, c: *mut u8, n: usize) = "cpf_unpatch_copy(s, c, n)";
        fn animld_overlaps_c(s: Address, n: usize) -> c_int = "animld_overlaps(s, n)";
        fn animld_unpatch_c(s: Address, c: *mut u8, n: usize) = "animld_unpatch_copy(s, c, n)";
        fn registry_overlaps_c(s: Address, n: usize) -> c_int = "fp_registry_overlaps(s, n)";
        fn registry_unpatch_c(s: Address, c: *mut u8, n: usize) = "fp_registry_unpatch_copy(s, c, n)";
        fn view_image_c() -> usize = "(uintptr_t)fp_view_image";
        fn view_lo_c() -> usize = "(uintptr_t)fp_view_lo";
        fn view_hi_c() -> usize = "(uintptr_t)fp_view_hi";
        fn view_bounds_set_c(lo: usize, hi: usize) =
            "(void)(fp_view_lo = (const unsigned char *)lo, fp_view_hi = (const unsigned char *)hi)";
        fn view_image_set_c(base: usize) =
            "({ MemoryBarrier(); fp_view_image = (const unsigned char *)base; })";
        fn peer_close_c() = "peer_close()";
        fn connection_take_c() -> u64 =
            "(uint64_t)InterlockedExchange64((volatile LONG64 *)&connection, (LONG64)INVALID_SOCKET)";
        fn socket_close_c(s: u64) = "closesocket((SOCKET)s)";
        fn sockets_cleanup_c() = "WSACleanup()";
        fn patched_word_c() -> u64 = "patched_word";
        fn path_patched_lo_c() -> u64 = "(uint64_t)path_patched";
        fn path_patched_hi_c() -> u64 = "(uint64_t)(path_patched >> 64)";
        fn path_installed_c() -> c_int = "path_installed";
        fn travel_owned_c() -> c_int = "travel_owned()";
        fn ppar_owned_c() -> c_int = "ppar_owned()";
        fn tsnap_owned_c() -> c_int = "tsnap_owned()";
        fn pilot_owned_c() -> c_int = "pilot_owned()";
        fn ship_installed_c() -> c_int = "ship_installed";
        fn ship_entry_c() -> c_uint = "SHIP_ENTRY";
        fn ship_move_at_c() -> u64 = "(uint64_t)(uintptr_t)ship_move";
        fn ship_ml_owned_c() -> c_int = "ship_ml_owned()";
        fn weapon_owned_c() -> c_int = "weapon_owned()";
        fn bullet_owned_c() -> c_int = "bullet_owned()";
        fn bullet_cadence_owned_c() -> c_int = "bullet_cadence_owned()";
        fn speak_timer_owned_c() -> c_int = "speak_timer_owned()";
        fn cr_owned_c() -> c_int = "cr_owned()";
        fn nav_cadence_owned_c() -> c_int = "nav_cadence_owned()";
        fn nav_player_owned_c() -> c_int = "nav_player_owned()";
        fn ss_owned_c() -> c_int = "ss_owned()";
        fn pt_owned_c() -> c_int = "pt_owned()";
        fn wr_owned_c() -> c_int = "wr_owned()";
        fn iorder_owned_c() -> c_int = "iorder_owned()";
        fn uhf_owned_c() -> c_int = "uhf_owned()";
        fn gshadow_owned_c() -> c_int = "gshadow_owned()";
        fn gplay_owned_c() -> c_int = "gplay_owned()";
        fn gturn_owned_c() -> c_int = "gturn_owned()";
        fn sinit_owned_c() -> c_int = "sinit_owned()";
        fn corient_owned_c() -> c_int = "corient_owned()";
        fn tz_owned_c() -> c_int = "tz_owned()";
        fn gwide_owned_c() -> c_int = "gwide_owned()";
        fn view_owned_c() -> c_int = "view_owned()";
        fn mt_owned_c() -> c_int = "mt_owned()";
        fn rc_owned_c() -> c_int = "rc_owned()";
        fn wfire_owned_c() -> c_int = "wfire_owned()";
        fn ptrace_owned_c() -> c_int = "ptrace_owned()";
        fn sorder_owned_c() -> c_int = "sorder_owned()";
        fn cplay_owned_c() -> c_int = "cplay_owned()";
        fn erng_owned_c() -> c_int = "erng_owned()";
        fn eev_owned_c() -> c_int = "eev_owned()";
        fn brng_owned_c() -> c_int = "brng_owned()";
        fn ul_owned_c() -> c_int = "ul_owned()";
        fn noct_owned_c() -> c_int = "noct_owned()";
        fn nmesh_owned_c() -> c_int = "nmesh_owned()";
        fn pmath_owned_c() -> c_int = "pmath_owned()";
        fn nrw_owned_c() -> c_int = "nrw_owned()";
        fn scw_owned_c() -> c_int = "scw_owned()";
        fn navs_owned_c() -> c_int = "navs_owned()";
        fn xrcp_owned_c() -> c_int = "xrcp_owned()";
        fn fpenv_owned_c() -> c_int = "fpenv_owned()";
        fn pdec_owned_c() -> c_int = "pdec_owned()";
        fn pbud_owned_c() -> c_int = "pbud_owned()";
        fn ptf_owned_c() -> c_int = "ptf_owned()";
        fn bpose_owned_c() -> c_int = "bpose_owned()";
        fn ll_owned_c() -> c_int = "ll_owned()";
        fn oc_owned_c() -> c_int = "oc_owned()";
        fn po_owned_c() -> c_int = "po_owned()";
        fn ma_owned_c() -> c_int = "ma_owned()";
        fn eco_owned_c() -> c_int = "eco_owned()";
        fn slotw_owned_c() -> c_int = "slotw_owned()";
        fn attention_installed_c() -> c_int = "attention_installed";
        fn attention_entry_c() -> c_uint = "ATTENTION_ENTRY";
        fn attention_patched_word_c() -> u64 = "attention_patched_word";
        fn death_installed_c() -> c_int = "death_installed";
        fn death_entry_c() -> c_uint = "DEATH_ENTRY";
        fn death_listener_at_c() -> u64 = "(uint64_t)(uintptr_t)death_listener";
        fn death_all_owned_c() -> c_int = "death_all_owned()";
        fn params_installed_c() -> c_int = "params_installed";
        fn params_entry_c() -> c_uint = "PARAMS_ENTRY";
        fn params_patched_word_lo_c() -> u64 = "(uint64_t)params_patched_word";
        fn params_patched_word_hi_c() -> u64 = "(uint64_t)(params_patched_word >> 64)";
        fn nav_installed_c() -> c_int = "nav_installed";
        fn nav_entry_c() -> c_uint = "NAV_ENTRY";
        fn nav_move_at_c() -> u64 = "(uint64_t)(uintptr_t)nav_move";
        fn velocity_installed_c() -> c_int = "velocity_installed";
        fn velocity_entry_c() -> c_uint = "VELOCITY_ENTRY";
        fn velocity_move_at_c() -> u64 = "(uint64_t)(uintptr_t)velocity_move";
        fn shape_installed_c() -> c_int = "shape_installed";
        fn shape_entry_c() -> c_uint = "SHAPE_ENTRY";
        fn shape_patched_word_c() -> u64 = "shape_patched_word";
        fn agent_installed_c() -> c_int = "agent_installed";
        fn agent_rel_c() -> c_uint = "AGENT_REL";
        fn agent_patched_rel_c() -> c_int = "agent_patched_rel";
        fn ai_installed_c() -> c_int = "ai_installed";
        fn ai_word_c() -> c_uint = "AI_WORD";
        fn ai_patched_word_lo_c() -> u64 = "(uint64_t)ai_patched_word";
        fn ai_patched_word_hi_c() -> u64 = "(uint64_t)(ai_patched_word >> 64)";
        fn radar_installed_c() -> c_int = "radar_installed";
        fn radar_entry_c() -> c_uint = "RADAR_ENTRY";
        fn radar_handler_at_c() -> u64 = "(uint64_t)(uintptr_t)radar_handler";
        fn interrupt_installed_c() -> c_int = "interrupt_installed";
        fn interrupt_entry_c() -> c_uint = "INTERRUPT_ENTRY";
        fn interrupt_patched_word_c() -> u64 = "interrupt_patched_word";
        fn script_rng_owned_c() -> c_int = "script_rng_owned()";
        fn md_timed_owned_c() -> c_int = "md_timed_owned()";
        fn boot_hold_owned_c() -> c_int = "boot_hold_owned()";
        fn md_resume_owned_c() -> c_int = "md_resume_owned()";
        fn find_order_owned_c() -> c_int = "find_order_owned()";
        fn region_rng_owned_c() -> c_int = "region_rng_owned()";
        fn ai_wait_owned_c() -> c_int = "ai_wait_owned()";
        fn spawn_rng_owned_c() -> c_int = "spawn_rng_owned()";
        fn gdl_owned_c() -> c_int = "gdl_owned()";
        fn interrupt_step_installed_c() -> c_int = "interrupt_step_installed";
        fn interrupt_step_entry_c() -> c_uint = "INTERRUPT_STEP_ENTRY";
        fn interrupt_step_patched_word_c() -> u64 = "interrupt_step_patched_word";
        fn nested_action_installed_c() -> c_int = "nested_action_installed";
        fn nested_action_word_c() -> c_uint = "NESTED_ACTION_WORD";
        fn nested_action_patched_lo_c() -> u64 = "(uint64_t)nested_action_patched";
        fn nested_action_patched_hi_c() -> u64 = "(uint64_t)(nested_action_patched >> 64)";
        fn npc_exec_installed_c() -> c_int = "npc_exec_installed";
        fn npc_exec_entry_c() -> c_uint = "NPC_EXEC_ENTRY";
        fn npc_exec_patched_word_c() -> u64 = "npc_exec_patched_word";
        fn npc_speak_installed_c() -> c_int = "npc_speak_installed";
        fn npc_speak_entry_c() -> c_uint = "NPC_SPEAK_ENTRY";
        fn npc_speak_patched_word_c() -> u64 = "npc_speak_patched_word";
        fn npc_enqueue_installed_c() -> c_int = "npc_enqueue_installed";
        fn npc_enqueue_entry_c() -> c_uint = "NPC_ENQUEUE_ENTRY";
        fn npc_enqueue_patched_word_c() -> u64 = "npc_enqueue_patched_word";
        fn npc_finish_installed_c() -> c_int = "npc_finish_installed";
        fn npc_finish_entry_c() -> c_uint = "NPC_FINISH_ENTRY";
        fn npc_finish_patched_word_c() -> u64 = "npc_finish_patched_word";
        fn npc_ready_installed_c() -> c_int = "npc_ready_installed";
        fn npc_ready_word_c() -> c_uint = "NPC_READY_WORD";
        fn npc_ready_patched_lo_c() -> u64 = "(uint64_t)npc_ready_patched";
        fn npc_ready_patched_hi_c() -> u64 = "(uint64_t)(npc_ready_patched >> 64)";
        fn npc_deadline_installed_c() -> c_int = "npc_deadline_installed";
        fn npc_deadline_word_c() -> c_uint = "NPC_DEADLINE_WORD";
        fn npc_deadline_patched_lo_c() -> u64 = "(uint64_t)npc_deadline_patched";
        fn npc_deadline_patched_hi_c() -> u64 = "(uint64_t)(npc_deadline_patched >> 64)";
        fn world_identity_installed_c() -> c_int = "world_identity_installed";
        fn world_identity_entry_c() -> c_uint = "WORLD_IDENTITY_ENTRY";
        fn world_identity_patched_word_c() -> u64 = "world_identity_patched_word";
        fn created_installed_c() -> c_int = "created_installed";
        fn created_entry_c() -> c_uint = "CREATED_ENTRY";
        fn created_patched_word_c() -> u64 = "created_patched_word";
        fn rid_installed_c() -> c_int = "rid_installed";
        fn rid_remove_entry_c() -> c_uint = "RID_REMOVE_ENTRY";
        fn rid_patched_word_c() -> u64 = "rid_patched_word";
        fn interrupt_event_installed_c() -> c_int = "interrupt_event_installed";
        fn interrupt_event_entry_c() -> c_uint = "INTERRUPT_EVENT_ENTRY";
        fn interrupt_event_at_c() -> u64 = "(uint64_t)(uintptr_t)interrupt_event";
        fn gravidar_installed_c() -> c_int = "gravidar_installed";
        fn gravidar_word_c() -> c_uint = "GRAVIDAR_WORD";
        fn gravidar_patched_word_c() -> u64 = "gravidar_patched_word";
        fn gravidar_unit_installed_c() -> c_int = "gravidar_unit_installed";
        fn gravidar_unit_entry_c() -> c_uint = "GRAVIDAR_UNIT_ENTRY";
        fn gravidar_unit_at_c() -> u64 = "(uint64_t)(uintptr_t)gravidar_unit";
        fn flight_installed_c() -> c_int = "flight_installed";
        fn flight_entry_c() -> c_uint = "FLIGHT_ENTRY";
        fn flight_update_at_c() -> u64 = "(uint64_t)(uintptr_t)flight_update";
        fn seta_speed_ok_c() -> c_int = "seta_speed_ok()";
        fn flight_ctor_installed_c() -> c_int = "flight_ctor_installed";
        fn flight_ctor_c() -> c_uint = "FLIGHT_CTOR";
        fn flight_ctor_patched_word_c() -> u64 = "flight_ctor_patched_word";
        fn event_order_installed_c() -> c_int = "event_order_installed";
        fn event_order_site_c() -> c_uint = "EVENT_ORDER_SITE";
        fn event_order_patched_word_c() -> u64 = "event_order_patched_word";
        fn used_c() -> c_int = "used";
        fn stop_c() -> c_int = "x4gate_stop()";
        fn unowned_detail_c() -> CText = "gate_unowned_detail";
        fn interrupt_dropped_c() -> u64 = "(uint64_t)interrupt_dropped";
        fn interrupt_step_dropped_c() -> u64 = "(uint64_t)interrupt_step_dropped";
        fn nested_action_dropped_c() -> u64 = "(uint64_t)nested_action_dropped";
        fn npc_action_dropped_c() -> u64 = "(uint64_t)npc_action_dropped";
        fn radar_dropped_c() -> u64 = "(uint64_t)radar_dropped";
        fn radar_unreadable_c() -> u64 = "(uint64_t)radar_unreadable";
        fn bullet_dropped_c() -> u64 = "(uint64_t)bullet_dropped";
        fn death_dropped_c() -> u64 = "(uint64_t)death_dropped";
        fn shape_lifetime_dropped_c() -> u64 = "(uint64_t)shape_lifetime_dropped";
        fn gravidar_contacts_truncated_c() -> u64 = "(uint64_t)gravidar_contacts_truncated";
        fn stats_active_c() -> c_int = "stats.active != 0";
        fn actor_find_c(m: Address, id: u64) -> Address =
            "(actor_find_override ?: (__typeof__(actor_find_override))X4P(0xced70))(m, id, 4)";
        fn actor_number_is_ship_c(actor: f64) -> c_int = "actor_number_is_ship(actor)";
        fn actor_component_c(i: c_uint) -> Address = "(unsigned char *)actor_components[i]";
        fn actor_component_set_c(i: c_uint, o: Address) = "actor_components[i] = o";
        fn actor_id_c(i: c_uint) -> u64 = "actor_ids[i]";
        fn actor_id_set_c(i: c_uint, id: u64) = "actor_ids[i] = id";
        fn snapshot_configured_c() -> c_int = "snapshot_configured != 0";
        fn snapshot_enrolled_c(i: c_uint) -> c_int = "snapshot_actors[i].enrolled != 0";
        fn dynamic_ship_c(a: c_uint) -> c_int = "actor_role(a) == ACTOR_DYNAMIC_SHIP";
        fn dynamic_prepared_c(a: c_uint) -> c_int =
            "dynamic_ships[a - ACTOR_DYNAMIC_FIRST].prepared_tick != 0";
        fn dock_vtable_c() -> c_uint = "DOCK_CONTROLLER_VTABLE";
        fn undock_vtable_c() -> c_uint = "UNDOCK_CONTROLLER_VTABLE";
        fn dock_state_pins_c() -> c_int = "dock_state_pins()";
        fn dock_controller_state_c(c: Address, o: Address, out: *mut c_char) -> c_int =
            "dock_controller_state(c, o, out)";
        fn shield_state_c(o: Address, out: *mut c_char) -> c_int = "shield_state(o, out)";
        fn shield_state_at_c(o: Address, out: *mut c_char, at: *const f64) -> c_int =
            "shield_state_at(o, out, at)";
        fn shield_refresh_native_c(o: Address) -> c_int = "shield_refresh_native(o)";
        fn shield_refresh_failed_c() = "++shield_refresh_failures";
        fn shield_canonical_c() -> c_int = "shield_canonical != 0";
        fn pslot_vtable_is_copy_c(v: usize) -> c_int = "pslot_vtable_is_copy(v)";
        fn gravidar_initial_c() -> c_int = "gravidar_initial != 0";
        fn gravidar_register_c(a: c_uint) -> c_int = "gravidar_register(a)";
        fn leave_tell_c(reason: c_uint) = "leave_tell(reason)";
        fn psave_quit_c(held: c_int) -> c_int = "psave_quit(held, stats.completed)";
        fn stats_reason_c() -> c_uint = "stats.reason";
        fn stats_reason_set_c(reason: c_uint) = "stats.reason = reason";
        fn stats_deactivate_c() = "InterlockedExchange((volatile LONG *)&stats.active, 0)";
        fn stats_unrestored_c() = "stats.restored = 0";
        fn stats_restored_set_c(restored: c_int) = "stats.restored = restored";
        fn portable_restore_lock_c() = "AcquireSRWLockExclusive(&portable_wire_restore_lock)";
        fn portable_restore_unlock_c() = "ReleaseSRWLockExclusive(&portable_wire_restore_lock)";
        fn portable_finish_begin_c() = "portable_wire_finish_started = 1";
        fn portable_epoch_next_c() = "++portable_wire_epoch";
        fn portable_restore_complete_set_c(value: c_long) =
            "InterlockedExchange(&portable_wire_restore_complete, value)";
        fn portable_wire_draining_c() -> c_int = "portable_wire_draining != 0";
        fn timer_resolution_restore_c() = "timer_resolution_restore()";
        fn chome_restore_c() = "chome_restore()";
        fn sprof_restore_c() = "sprof_restore()";
        fn world_record_join_c() = "world_record_join()";
        fn created_stop_c() = "created_stop()";
        fn rf_restore_c() = "rf_restore()";
        fn rmid_restore_c() = "rmid_restore()";
        fn minimize_owned_c() -> c_int = "minimize_owned()";
        fn minimize_restore_c() -> c_int = "minimize_restore()";
        fn minimize_arm_c() -> c_int = "minimize_arm()";
        fn sl_setup_owned_c() -> c_int = "sl_setup_owned()";
        fn sl_setup_stop_c() -> c_int = "sl_setup_stop()";
        fn sl_rebuild_after_stop_c() = "sl_rebuild_after_stop()";
        fn sl_setup_arm_c() -> c_int = "sl_setup_arm()";
        fn park_restore_c() -> c_int = "park_restore()";
        fn uif_restore_c() = "uif_restore()";
        fn uhf_restore_c() = "uhf_restore()";
        fn rdisp_restore_c() = "rdisp_restore()";
        fn rradar_restore_c() = "rradar_restore()";
        fn rahead_restore_c() = "rahead_restore()";
        fn rshot_restore_c() = "rshot_restore()";
        fn rfoot_restore_c() = "rfoot_restore()";
        fn fpred_restore_c() = "fpred_restore()";
        fn render_rng_restore_c() = "render_rng_restore()";
        fn view_restore_c() = "view_restore()";
        fn mt_restore_c() = "mt_restore()";
        fn rc_restore_c() = "rc_restore()";
        fn wfire_restore_c() = "wfire_restore()";
        fn erng_restore_c() = "erng_restore()";
        fn eev_restore_c() = "eev_restore()";
        fn brng_restore_c() = "brng_restore()";
        fn hwp_uninstall_c() = "hwp_uninstall()";
        fn dks_uninstall_c() = "dks_uninstall()";
        fn ptrv_uninstall_c() = "ptrv_uninstall()";
        fn sbody_uninstall_c() = "sbody_uninstall()";
        fn gsw_uninstall_c() = "gsw_uninstall()";
        fn tast_uninstall_c() = "tast_uninstall()";
        fn tboot_uninstall_c() = "tboot_uninstall()";
        fn hudw_uninstall_c() = "hudw_uninstall()";
        fn pbomb_uninstall_c() = "pbomb_uninstall()";
        fn animc_uninstall_c() = "animc_uninstall()";
        fn pcov_uninstall_c() = "pcov_uninstall()";
        fn ul_restore_c() = "ul_restore()";
        fn ux_restore_c() = "ux_restore()";
        fn udv_restore_c() = "udv_restore()";
        fn nrw_restore_c() = "nrw_restore()";
        fn scw_restore_c() = "scw_restore()";
        fn navs_restore_c() = "navs_restore()";
        fn pmath_restore_c() = "pmath_restore()";
        fn xrcp_restore_c() = "xrcp_restore()";
        fn arng_restore_c() = "arng_restore()";
        fn fpenv_restore_c() = "fpenv_restore()";
        fn pdec_restore_c() = "pdec_restore()";
        fn pbud_restore_c() = "pbud_restore()";
        fn scf_restore_c() = "scf_restore()";
        fn tsig_restore_c() = "tsig_restore()";
        fn phyc_restore_c() = "phyc_restore()";
        fn dring_restore_c() = "dring_restore()";
        fn rwalk_restore_c() = "rwalk_restore()";
        fn txf_restore_c() = "txf_restore()";
        fn cache_prefetch_restore_c() = "cache_prefetch_restore()";
        fn holo_steponly_restore_c() = "holo_steponly_restore()";
        fn pose_local_restore_c() = "pose_local_restore()";
        fn wlay_restore_c() = "wlay_restore()";
        fn ptf_restore_c() = "ptf_restore()";
        fn bpose_restore_c() = "bpose_restore()";
        fn nsolv_restore_c() = "nsolv_restore()";
        fn osolv_restore_c() = "osolv_restore()";
        fn ll_restore_c() = "ll_restore()";
        fn oc_restore_c() = "oc_restore()";
        fn po_restore_c() = "po_restore()";
        fn ma_restore_c() = "ma_restore()";
        fn eco_restore_c() = "eco_restore()";
        fn lstr_restore_c() = "lstr_restore()";
        fn lkey_restore_c() = "lkey_restore()";
        fn slotw_restore_c() = "slotw_restore()";
        fn nlh_step_restore_c() = "nlh_step_restore()";
        fn fr_restore_c() = "fr_restore()";
        fn ptrace_restore_c() = "ptrace_restore()";
        fn sorder_restore_c() = "sorder_restore()";
        fn cplay_restore_c() = "cplay_restore()";
        fn animld_uninstall_c() = "animld_uninstall()";
        fn prng_uninstall_c() = "prng_uninstall()";
        fn noct_restore_c() = "noct_restore()";
        fn nmesh_restore_c() = "nmesh_restore()";
        fn hitn_restore_c() = "hitn_restore()";
        fn pfire_restore_c() = "pfire_restore()";
        fn patk_restore_c() = "patk_restore()";
        fn fnot_restore_c() = "fnot_restore()";
        fn uipev_restore_c() = "uipev_restore()";
        fn pilot_restore_c() = "pilot_restore()";
        fn world_wait_restore_c() = "world_wait_restore()";
        fn ai_wait_restore_c() = "ai_wait_restore()";
        fn spawn_rng_restore_c() = "spawn_rng_restore()";
        fn world_identity_restore_c() = "world_identity_restore()";
        fn script_rng_restore_c() = "script_rng_restore()";
        fn md_timed_restore_c() = "md_timed_restore()";
        fn boot_hold_restore_c() = "boot_hold_restore()";
        fn md_resume_restore_c() = "md_resume_restore()";
        fn find_order_restore_c() = "find_order_restore()";
        fn region_rng_restore_c() = "region_rng_restore()";
        fn gdl_restore_c() = "gdl_restore()";
        fn interrupt_restore_c() = "interrupt_restore()";
        fn gravidar_restore_c() = "gravidar_restore()";
        fn gpost_restore_c() = "gpost_restore()";
        fn gwide_restore_c() = "gwide_restore()";
        fn join_jobinit_restore_c() = "join_jobinit_restore()";
        fn join_bootev_restore_c() = "join_bootev_restore()";
        fn join_pcf_restore_c() = "join_pcf_restore()";
        fn join_crowd_restore_c() = "join_crowd_restore()";
        fn mnode_restore_c() -> c_int = "mnode_restore()";
        fn libq_restore_c() -> c_int = "libq_restore()";
        fn shs_restore_c() -> c_int = "shs_restore()";
        fn wback_restore_c() -> c_int = "wback_restore()";
        fn join_fmt_restore_c() = "join_fmt_restore()";
        fn join_fmt_stand_c() = "join_fmt_stand()";
        fn join_parse_restore_c() = "join_parse_restore()";
        fn join_sref_restore_c() = "join_sref_restore()";
        fn join_ids_restore_c() = "join_ids_restore()";
        fn attention_restore_c() = "attention_restore()";
        fn death_restore_c() = "death_restore()";
        fn spl_restore_c() = "spl_restore()";
        fn mfs_restore_c() = "mfs_restore()";
        fn mdv_restore_c() = "mdv_restore()";
        fn mdp_restore_c() = "mdp_restore()";
        fn scl_stop_c() = "scl_stop()";
        fn scm_stop_c() = "scm_stop()";
        fn mdm_restore_c() = "mdm_restore()";
        fn speak_timer_restore_c() = "speak_timer_restore()";
        fn cr_restore_c() = "cr_restore()";
        fn bullet_cadence_restore_c() = "bullet_cadence_restore()";
        fn bullet_restore_c() = "bullet_restore()";
        fn shape_restore_c() = "shape_restore()";
        fn velocity_restore_c() = "velocity_restore()";
        fn ss_restore_c() = "ss_restore()";
        fn sopen_restore_c() = "sopen_restore()";
        fn mrng_restore_c() = "mrng_restore()";
        fn uih_restore_c() = "uih_restore()";
        fn vev_restore_c() = "vev_restore()";
        fn mspec_restore_c() = "mspec_restore()";
        fn hown_restore_c() = "hown_restore()";
        fn fpcb_restore_c() = "fpcb_restore()";
        fn fpcs_restore_c() = "fpcs_restore()";
        fn tlook_restore_c() = "tlook_restore()";
        fn ffig_restore_c() = "ffig_restore()";
        fn laud_restore_c() = "laud_restore()";
        fn slang_restore_c() = "slang_restore()";
        fn hzc_restore_c() = "hzc_restore()";
        fn seta_restore_c() = "seta_restore()";
        fn pt_restore_c() = "pt_restore()";
        fn wr_restore_c() = "wr_restore()";
        fn iorder_restore_c() = "iorder_restore()";
        fn sinit_restore_c() = "sinit_restore()";
        fn corient_restore_c() = "corient_restore()";
        fn tzl_restore_c() = "tzl_restore()";
        fn tz_restore_c() = "tz_restore()";
        fn nav_player_restore_c() = "nav_player_restore()";
        fn nav_cadence_restore_c() = "nav_cadence_restore()";
        fn nav_restore_c() = "nav_restore()";
        fn params_restore_c() = "params_restore()";
        fn weapon_restore_c() = "weapon_restore()";
        fn ship_restore_c() = "ship_restore()";
        fn spline_restore_c() = "spline_restore()";
        fn agent_restore_c() = "agent_restore()";
        fn radar_restore_c() = "radar_restore()";
        fn ai_restore_c() = "ai_restore()";
        fn flight_restore_c() = "flight_restore()";
        fn path_det_restore_c() = "path_det_restore()";
        fn path_det_budget_applied_c() -> c_int = "path_det_budget_applied != 0";
        fn pstamp_restore_c() = "pstamp_restore()";
        fn ppass_restore_c() = "ppass_restore()";
        fn ppass_installed_c() -> c_int = "ppass_installed != 0";
        fn ppar_restore_c() = "ppar_restore()";
        fn ppar_installed_c() -> c_int = "ppar_installed != 0";
        fn travel_restore_c() = "travel_restore()";
        fn travel_installed_c() -> c_int = "travel_installed != 0";
        fn tsnap_restore_c() = "tsnap_restore()";
        fn tsnap_installed_c() -> c_int = "tsnap_installed != 0";
        fn ai_sched_restore_c() = "ai_sched_restore()";
        fn event_rng_stop_c() = "event_rng_stop()";
        fn event_order_restore_c() = "event_order_restore()";
        fn created_restore_c() = "created_restore()";
        fn rid_restore_c() = "rid_restore()";
        fn render_rng_installed_c() -> c_int = "render_rng_installed != 0";
        fn bullet_cadence_installed_c() -> c_int = "bullet_cadence_installed != 0";
        fn speak_timer_installed_c() -> c_int = "speak_timer_installed != 0";
        fn cr_patched_c() -> c_int = "cr_patched != 0";
        fn nav_cadence_installed_c() -> c_int = "nav_cadence_installed != 0";
        fn nav_player_installed_c() -> c_int = "nav_player_installed != 0";
        fn ss_installed_c() -> c_int = "ss_installed != 0";
        fn pt_installed_c() -> c_int = "pt_installed != 0";
        fn wr_installed_c() -> c_int = "wr_installed != 0";
        fn tz_installed_c() -> c_int = "tz_installed != 0";
        fn tzl_installed_c() -> c_int = "tzl_installed != 0";
        fn gwide_unrestored_c() -> c_int = "gwide_armed && !gwide_restored";
        fn gshadow_installed_c() -> c_int = "gshadow_installed != 0";
        fn view_installed_c() -> c_int = "view_installed != 0";
        fn nlh_step_installed_c() -> c_int = "nlh_step_installed != 0";
        fn ptf_installed_c() -> c_int = "ptf_installed != 0";
        fn solver_any_installed_c() -> c_int = "bpose_installed || osolv_installed || nsolv_installed";
        fn fr_installed_c() -> c_int = "fr_installed != 0";
        fn rmid_installed_c() -> c_int = "rmid_installed != 0";
        fn mt_installed_c() -> c_int = "mt_installed != 0";
        fn rc_installed_c() -> c_int = "rc_installed != 0";
        fn wfire_installed_c() -> c_int = "wfire_installed != 0";
        fn erng_installed_c() -> c_int = "erng_installed != 0";
        fn eev_installed_c() -> c_int = "eev_installed != 0";
        fn patk_installed_c() -> c_int = "patk_installed != 0";
        fn brng_installed_c() -> c_int = "brng_installed != 0";
        fn hwp_installed_c() -> c_int = "hwp_installed != 0";
        fn dks_installed_c() -> c_int = "dks_installed != 0";
        fn ptrv_installed_c() -> c_int = "ptrv_installed != 0";
        fn sbody_installed_c() -> c_int = "sbody_installed != 0";
        fn gsw_installed_c() -> c_int = "gsw_installed != 0";
        fn tast_installed_c() -> c_int = "tast_installed != 0";
        fn hudw_installed_c() -> c_int = "hudw_installed != 0";
        fn pbomb_installed_c() -> c_int = "pbomb_installed != 0";
        fn animc_installed_c() -> c_int = "animc_installed != 0";
        fn animld_installed_c() -> c_int = "animld_installed != 0";
        fn prng_installed_c() -> c_int = "prng_installed != 0";
        fn pcov_installed_c() -> c_int = "pcov_installed != 0";
        fn ul_installed_c() -> c_int = "ul_installed != 0";
        fn pmath_installed_c() -> c_int = "pmath_installed != 0";
        fn xrcp_installed_c() -> c_int = "xrcp_installed != 0";
        fn fpenv_installed_c() -> c_int = "fpenv_installed != 0";
        fn pdec_installed_c() -> c_int = "pdec_installed != 0";
        fn ll_installed_c() -> c_int = "ll_installed != 0";
        fn oc_installed_c() -> c_int = "oc_installed != 0";
        fn po_installed_c() -> c_int = "po_installed != 0";
        fn ma_installed_c() -> c_int = "ma_installed != 0";
        fn eco_installed_c() -> c_int = "eco_installed != 0";
        fn slotw_installed_c() -> c_int = "slotw.installed != 0";
        fn ptrace_installed_c() -> c_int = "ptrace_installed != 0";
        fn sorder_installed_c() -> c_int = "sorder_installed != 0";
        fn noct_installed_c() -> c_int = "noct_installed != 0";
        fn nmesh_installed_c() -> c_int = "nmesh_installed != 0";
        fn cplay_installed_c() -> c_int = "cplay_installed != 0";
        fn pilot_unrestored_c() -> c_int = "pilot_armed && !pilot_restored";
        fn pres_unrestored_c() -> c_int = "pres_armed && !pres_restored";
        fn uirep_unrestored_c() -> c_int = "uirep_armed && !uirep_restored";
        fn uiguard_unrestored_c() -> c_int = "uiguard_armed && !uiguard_restored";
        fn hitn_installed_c() -> c_int = "hitn_installed != 0";
        fn script_rng_unrestored_c() -> c_int = "script_rng_armed && !script_rng_restored";
        fn md_timed_unrestored_c() -> c_int = "md_timed_armed && !md_timed_restored";
        fn boot_hold_unrestored_c() -> c_int = "boot_hold_armed && !boot_hold_restored";
        fn md_resume_unrestored_c() -> c_int = "md_resume_armed && !md_resume_restored";
        fn find_order_unrestored_c() -> c_int = "find_order_armed && !find_order_restored";
        fn region_rng_unrestored_c() -> c_int = "region_rng_armed && !region_rng_restored";
        fn gdl_unrestored_c() -> c_int = "gdl_armed && !gdl_restored";
        fn spawn_rng_unrestored_c() -> c_int = "spawn_rng_armed && !spawn_rng_restored";
        fn ai_wait_unrestored_c() -> c_int = "ai_wait_armed && !ai_wait_restored";
        fn speech_deadline_shared_c() -> c_int = "speech_time_armed && npc_deadline_installed";
        fn agent_sample_set_c(i: c_uint, a: Address) = "agent_samples[i].agent = a";
        fn params_enabled_c() -> c_int = "params_enabled != 0";
        fn params_done_c(i: c_uint) -> c_int = "params_done[i] != 0";
        fn agent_identity_c(i: c_uint, a: Address) -> c_int = "agent_identity(i, a)";
        fn params_once_c(a: c_uint, c: Address, p: Address) -> c_int =
            "params_once((params_fn)X4P(0xea1e80), a, c, p)";
        fn flight_register_c(a: c_uint, s: Address) -> c_int = "flight_register(a, s)";
        fn flight_initial_c() -> c_int = "flight_initial != 0";
        fn flight_generation_c(i: c_uint) -> u64 = "flight_samples[i].init_generation";
        fn flight_model_c(i: c_uint) -> Address = "(unsigned char *)flight_samples[i].model";
        fn spline_installed_c() -> c_int = "spline_installed != 0";
        fn spline_entry_c() -> c_uint = "SPLINE_ENTRY";
        fn spline_state_c(m: Address, a: Address, v: *mut u32) -> c_int = "spline_state(m, a, v)";
        fn thunk_prepare_page_c(page: Address) -> c_int = "thunk_prepare_page(page)";
        fn thunk_page_rx_c(page: Address) -> c_int = "thunk_page_rx(page)";
        fn current_process_c() -> Opaque = "GetCurrentProcess()";
        fn api_allocate_c() -> Option<extern "C" fn(Opaque, usize, c_ulong, c_ulong) -> Opaque> =
            "VirtualAlloc";
        fn api_protect_c() -> Option<extern "C" fn(Opaque, usize, c_ulong, *mut c_ulong) -> c_int> =
            "VirtualProtect";
        fn api_flush_c() -> Option<extern "C" fn(Opaque, *const c_void, usize) -> c_int> =
            "FlushInstructionCache";
        fn api_release_c() -> Option<extern "C" fn(Opaque, usize, c_ulong) -> c_int> = "VirtualFree";
        fn cas16_present_c() -> c_int = "IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128)";
        fn path_words_set_c(o: *const u8, p: *const u8) =
            "({ memcpy(&path_original, o, 16); memcpy(&path_patched, p, 16); })";
        fn wire_lookahead_c() -> c_uint = "wire_lookahead";
        fn wcg_armed_c() -> c_int = "wcg.armed != 0";
        fn peer_config_ok_c() -> c_int = "peer_config_ok()";
        fn wire_adaptive_c() -> c_int = "wire_adaptive != 0";
        fn peer_on_c() -> c_int = "peer_on()";
        fn valid_hex_c(s: CText, n: c_uint) -> c_int = "valid_hex(s, n)";
        fn relay_address_c() -> u32 = "relay_address";
        fn module_pin_c(f: c_ulong) -> c_int =
            "({ HMODULE m = 0; GetModuleHandleExW(f, (LPCWSTR)(void *)start_gate, &m); })";
        fn module_pin_held_c(f: c_ulong) -> c_int =
            "({ HMODULE m = 0; GetModuleHandleExW(f, (LPCWSTR)(void *)start_gate, &m) && m; })";
        fn sockets_start_c() -> c_int = "({ WSADATA w; WSAStartup(MAKEWORD(2, 2), &w); })";
        fn connection_open_c() -> u64 = "(uint64_t)(connection = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP))";
        fn disable_udp_connreset_c() =
            "({ BOOL off = FALSE; DWORD unused = 0; WSAIoctl(connection, SIO_UDP_CONNRESET, &off, sizeof(off), NULL, 0, &unused, NULL, NULL); })";
        fn receive_timeout_c(ms: c_ulong) -> c_int =
            "setsockopt(connection, SOL_SOCKET, SO_RCVTIMEO, (const char *)&ms, sizeof(ms))";
        fn relay_connect_c(remote: *const u8) -> c_int =
            "connect(connection, (const struct sockaddr *)remote, 16)";
        fn thunk_set_c(page: Address) = "thunk = page";
        fn patched_word_set_c(w: u64) = "patched_word = w";
        fn stats_start_c(slot: c_uint) = "({ memset(&stats, 0, sizeof(stats)); stats.slot = slot; })";
        fn secret_set_c(t: CText) = "strcpy(secret, t)";
        fn digest_set_c(d: CText) = "strcpy(digest, d)";
        fn lookahead_reset_c() = "lookahead_reset()";
        fn adapt_reset_c() = "adapt_reset()";
        fn initial_digest_set_c(d: CText) = "strcpy(initial_state_digest, d)";
        fn stats_activate_c() = "stats.active = 1";
        fn used_set_c() = "used = 1";
        fn boot_started_set_c() = "boot_started = GetTickCount64()";
        fn load_traffic_begin_c() = "rc_lt_begin()";
        fn load_nodes_c() = "(void)mnode_load()";
        fn crash_note_armed_c() -> c_long = "InterlockedCompareExchange(&crash_note_armed, 0, 0)";
        fn pgone_install_c() = "(void)pgone_install()";
        fn stats_slot_c() -> c_uint = "stats.slot";
        fn secret_is_c(t: CText) -> c_int = "!strcmp(secret, t)";
        fn initial_digest_is_c(d: CText) -> c_int = "!strcmp(initial_state_digest, d)";
        fn params_enable_c() = "params_enabled = 1";
        fn world_identity_install_c() -> c_int = "world_identity_install()";
        fn flight_install_c(s: c_int, f: c_int, r: c_int, i: c_int) -> c_int = "flight_install(s, f, r, i)";
        fn ai_install_c(s: c_int) -> c_int = "ai_install(s)";
        fn interrupt_install_c(s: c_int) -> c_int = "interrupt_install(s)";
        fn radar_install_c() -> c_int = "radar_install()";
        fn gravidar_install_c(s: c_int, i: c_int) -> c_int = "gravidar_install(s, i)";
        fn agent_install_c(s: c_int, f: c_int) -> c_int = "agent_install(s, f)";
        fn spline_install_c(r: c_int, j: c_int) -> c_int = "spline_install(r, j)";
        fn ship_install_c(s: c_int) -> c_int = "ship_install(s)";
        fn weapon_install_c(s: c_int) -> c_int = "weapon_install(s)";
        fn params_install_c() -> c_int = "params_install()";
        fn nav_install_c(s: c_int, i: c_int) -> c_int = "nav_install(s, i)";
        fn velocity_install_c() -> c_int = "velocity_install()";
        fn shape_install_c(s: c_int, i: c_int, d: c_int, f: c_int) -> c_int = "shape_install(s, i, d, f)";
        fn bullet_install_c(s: c_int) -> c_int = "bullet_install(s)";
        fn death_install_c(s: c_int) -> c_int = "death_install(s)";
        fn attention_install_c(s: c_int, i: c_int) -> c_int = "attention_install(s, i)";
        fn poll_c(out: *mut GateStats) -> c_int = "x4gate_poll(out)";
        fn push_inputs_c(l: LuaState) = "push_inputs(l)";
        fn bind_tonumber_c(p: Opaque) = "p_lua_tonumber = p";
        fn bind_tolstring_c(p: Opaque) = "p_lua_tolstring = p";
        fn bind_pushnumber_c(p: Opaque) = "p_lua_pushnumber = p";
        fn bind_pushnil_c(p: Opaque) = "p_lua_pushnil = p";
        fn bind_pushlstring_c(p: Opaque) = "p_lua_pushlstring = p";
        fn bind_createtable_c(p: Opaque) = "p_lua_createtable = p";
        fn bind_setfield_c(p: Opaque) = "p_lua_setfield = p";
        fn bind_pushcclosure_c(p: Opaque) = "p_lua_pushcclosure = p";
        fn bind_rawseti_c(p: Opaque) = "p_lua_rawseti = p";
        fn bind_touserdata_c(p: Opaque) = "p_lua_touserdata = p";
        fn push_method_c(l: LuaState, callbacks: Opaque, index: usize) =
            "p_lua_pushcclosure(l, ((const lua_CFunction *)callbacks)[index], 0)";
        fn note_process_exit_c() = "crash_note_process_exit()";
        fn fixture_view_c(i: c_uint) -> u8 = "join_rx.t.gate.fixture[i]";
        fn bound_view_c(i: c_uint) -> u8 = "snapshot_bound_views[i]";
        fn snapshot_stage_c() -> CText = "snapshot_prepare_stage";
        fn snapshot_attempt_actor_c() -> c_uint = "snapshot_attempt_actor";
        fn snapshot_attempt_tick_c() -> u64 = "snapshot_attempt_tick";
        fn snapshot_attempt_ui_c() -> c_uint = "snapshot_attempt_ui";
        fn snapshot_attempt_main_c() -> c_uint = "snapshot_attempt_main";
        fn snapshot_attempt_view_c() -> c_uint = "snapshot_attempt_view";
        fn snapshot_attempt_time_c() -> u64 = "snapshot_attempt_time";
        fn snapshot_attempt_model_c() -> c_uint = "snapshot_attempt_model";
        fn bound_banks_read_c() -> u32 = "snapshot_bound_banks.read";
        fn bound_banks_write_c() -> u32 = "snapshot_bound_banks.write";
        fn prepared_banks_read_c() -> u32 = "snapshot_prepared_banks.read";
        fn prepared_banks_write_c() -> u32 = "snapshot_prepared_banks.write";
        fn snapshot_check_c() -> CText = "snapshot_check";
        fn actor_is_ship_c(a: c_uint) -> c_int = "actor_is_ship(a)";
        fn actor_is_dock_c(a: c_uint) -> c_int = "actor_is_dock(a)";
        fn shape_docking_c() -> c_int = "shape_docking";
        fn shape_extra_record_c(d: c_uint, r: c_uint) -> c_int = "shape_extra[d][r].record != NULL";
        fn shape_init_total_c(i: c_uint, j: c_uint) -> u64 = "shape_samples[i][j].init_total";
        fn shape_total_calls_c(i: c_uint, j: c_uint) -> u64 = "shape_samples[i][j].total_calls";
        fn framegen_frame_c() = "framegen_frame()";
        fn rmid_draw_due_c(force: c_int) = "rmid_draw_due(force)";
        fn sclock_frame_c() = "sclock_frame()";
        fn speak_order_frame_c() = "speak_order_frame()";
        fn portable_counted_c() -> c_int = "portable_native_configured && boot_phase == 3";
        fn portable_finish_started_c() -> c_uint = "portable_wire_finish_started";
        fn portable_native_call_c() = "InterlockedIncrement64(&portable_native_calls)";
        fn portable_wire_lock_c() = "AcquireSRWLockExclusive(&portable_wire_lock)";
        fn portable_wire_unlock_c() = "ReleaseSRWLockExclusive(&portable_wire_lock)";
        fn portable_native_return_c() = "InterlockedIncrement64(&portable_native_returns)";
        fn portable_restore_complete_c() -> c_long =
            "InterlockedCompareExchange(&portable_wire_restore_complete, 0, 0)";
        fn portable_stage_unpublished_c() = "portable_wire_stage = \"restoration_not_published\"";
        fn portable_native_failure_c() = "InterlockedIncrement64(&portable_native_failures)";
        fn swatch_frame_c(loading: u8) = "swatch_mark(SWATCH_FRAME, loading)";
        fn swatch_gate_c(loading: u8) = "swatch_mark(SWATCH_GATE, loading)";
        fn dclk_main_restore_c() = "dclk_main_restore()";
        fn elapsed_us_c(begin: LargeInteger, end: LargeInteger) -> u64 = "ft_us(begin, end)";
        fn pace_origin_clear_c() = "gate_pace.origin = 0";
        fn pace_debt_note(tick: u64) = "gate_pace_debt_note(tick)";
        fn gate_pace_wait_c() = "gate_pace_wait()";
        fn trate_step_c(tick: u64, frequency: i64) -> c_uint = "trate_step(tick, frequency)";
        fn trate_count_c() = "trate_count()";
        fn trate_test_due_c(tick: u64) -> c_int = "trate_test_due(tick)";
        fn itime_start_c() = "itime_start()";
        fn rf_fps_c() -> c_uint = "rf_fps";
        fn rmid_step_begin_c(at: i64) = "rmid_step_begin(at)";
        fn gate_pace_us_c() -> u64 = "gate_pace_us";
        fn rmid_last_mid_us_c() -> u64 = "rmid_last_mid_us";
        fn trate_load_note_c(at: i64, freq: i64, idle_us: u64) = "trate_load_note(at, freq, idle_us)";
        fn trate_load_report_c(out: *mut c_char, cap: usize, now: i64, freq: i64, frame_us: u64) -> c_int =
            "trate_load_report(out, cap, now, freq, secret, stats.slot, stats.issued, frame_us)";
        fn gate_wire_send_c(data: *const c_char, n: usize) = "gate_wire_send(data, n)";
        fn gsw_tick_c() = "gsw_tick()";
        fn fpres_tick_c() = "fpres_tick()";
        fn wlay_pending_c() -> c_long = "InterlockedCompareExchange(&wlay_pending, 0, 0)";
        fn wlay_apply_c(manager: Address) = "(void)wlay_apply(manager)";
        fn path_boot_pass_c(phase: c_int) = "++path_boot_passes[phase]";
        fn accept_ui_c() = "accept_ui()";
        fn rf_frame_open_c() -> c_long = "InterlockedCompareExchange(&rf_frame_open, 0, 0)";
        fn rf_path_release_c(semaphore: Opaque, count: c_long, previous: *mut c_long) -> c_int =
            "rf_path_release(semaphore, count, previous)";
        fn release_semaphore_c(semaphore: Opaque, count: c_long, previous: *mut c_long) -> c_int =
            "ReleaseSemaphore(semaphore, count, previous)";
        fn gate_sim_begin_c() -> i64 = "({ gate_sim_begin(); gate_sim_started.QuadPart; })";
        fn rf_tls_step_c() = "rf_tls_step()";
        fn wlay_armed_c() -> c_int = "wlay_armed != 0";
        fn wlay_check_c() -> c_int = "wlay_check()";
        fn wlay_stop_c() -> c_uint = "WLAY_STOP_REASON";
        fn snapshot_prepare_c() -> c_int = "snapshot_prepare()";
        fn snapshot_failure_c() = "InterlockedIncrement64(&snapshot_failures)";
        fn ai_sched_armed_c() -> c_int = "ai_sched_armed != 0";
        fn ai_sched_frame_c() -> c_int = "ai_sched_frame()";
        fn ai_sched_settle_c() -> c_int = "ai_sched_settle()";
        fn ai_sched_failure_c() = "InterlockedIncrement64(&ai_sched_failures)";
        fn sched_order_c() -> c_int = "(ai_sched_mask & AI_SCHED_ORDER) != 0";
        fn sched_publish_c() -> Opaque = "(void *)ai_sched_publish";
        fn x4_publish_c() -> Opaque = "(void *)(X4P(GRAVIDAR_PUBLISH))";
        fn gwide_sort_c() -> c_int = "gwide_mode == GWIDE_MODE_SORT";
        fn gwide_inner_set_c(publish: Opaque) = "gwide_inner = (gravidar_publish_fn)publish";
        fn gwide_publish_c() -> Opaque = "(void *)gwide_publish";
        fn gwide_permuted_c() -> c_int = "gwide_permuted != 0";
        fn gwide_settle_c() -> c_int = "gwide_settle()";
        fn gwide_stop_c() -> c_uint = "GWIDE_STOP_REASON";
        fn gravidar_pending_c() -> c_int = "gravidar_pending != 0";
        fn gravidar_join_c(worker: Opaque, ms: c_uint) -> c_int = "gravidar_join(worker, ms)";
        fn gravidar_overlap_c() -> c_long = "InterlockedCompareExchange(&gravidar_overlap, 0, 0)";
        fn gravidar_overlap_off_c() -> c_long = "GRAVIDAR_OVERLAP_OFF";
        fn gravidar_overlap_before_c() -> c_long = "GRAVIDAR_OVERLAP_BEFORE";
        fn gravidar_at_pass_c(mode: c_long) -> c_int = "GRAVIDAR_OVERLAP_AT_PASS(mode) != 0";
        fn gravidar_kick_c(publish: Opaque, worker: Opaque, ms: c_uint) -> c_int =
            "gravidar_kick((gravidar_publish_fn)publish, worker, ms)";
        fn gravidar_frame_c(publish: Opaque, worker: Opaque, ms: c_uint) -> c_int =
            "gravidar_frame((gravidar_publish_fn)publish, worker, ms)";
        fn gravidar_pass_kick_c(mode: c_long, publish: Opaque, worker: Opaque, ms: c_uint) -> c_int =
            "gravidar_pass_kick(mode, (gravidar_publish_fn)publish, worker, ms)";
        fn gravidar_first_c() -> c_long = "InterlockedCompareExchange(&gravidar_first, 0, 0)";
        fn gravidar_failure_c() = "InterlockedIncrement64(&gravidar_failures)";
        fn gravidar_hold_end_c() = "gravidar_hold_end()";
        fn step_wait_ms_c(normal: c_uint) -> c_uint = "STEP_WAIT_MS(normal)";
        fn path_det_budget_c() -> c_int = "(path_det_mask & PATH_DET_BUDGET_BIT) != 0";
        fn path_det_refresh_c() -> c_int = "(path_det_mask & PATH_DET_REFRESH_BIT) != 0";
        fn path_det_budget_frame_c(manager: Address) -> c_int = "path_det_budget_frame(manager)";
        fn path_det_failure_c() = "InterlockedIncrement64(&path_det_failures)";
        fn tsnap_active_c() -> c_long = "InterlockedCompareExchange(&tsnap_active, 0, 0)";
        fn tsnap_before_release_c(manager: Address) -> c_int = "tsnap_before_release(manager)";
        fn tsnap_after_join_c(manager: Address) -> c_int = "tsnap_after_join(manager)";
        fn tsnap_failure_c() = "InterlockedIncrement64(&tsnap_failures)";
        fn pilot_armed_c() -> c_int = "pilot_armed != 0";
        fn pilot_before_release_c() -> c_int = "pilot_before_release() || pilot_split_held()";
        fn pilot_failure_c() = "InterlockedIncrement64(&pilot_failures)";
        fn pilot_stop_c() -> c_uint = "pilot_stop_reason()";
        fn pfire_armed_c() -> c_int = "pfire_armed != 0";
        fn pfire_before_release_c() -> c_int = "pilot_split_skip() || pfire_before_release()";
        fn pfire_failure_c() = "InterlockedIncrement64(&pfire_failures)";
        fn pfire_stop_c() -> c_uint = "PFIRE_STOP_REASON";
        fn cr_armed_c() -> c_int = "cr_armed != 0";
        fn cr_before_release_c() -> c_int = "cr_before_release()";
        fn cr_stop_c() -> c_uint = "CR_STOP_REASON";
        fn vpl_armed_c() -> c_int = "vpl_armed != 0";
        fn vpl_pass_c(tick: u64) -> c_int = "vpl_pass(tick)";
        fn vps_stop_c() -> c_uint = "VPS_STOP_REASON";
        fn tz_before_release_c() -> c_int = "tz_before_release()";
        fn tz_after_join_c() -> c_int = "tz_after_join()";
        fn tz_failure_c() = "InterlockedIncrement64(&tz_failures)";
        fn tz_stop_c() -> c_uint = "TZ_STOP_REASON";
        fn scw_phase_drain_c(point: c_uint) -> c_int = "scw_phase_drain(point)";
        fn scw_stop_c() -> c_uint = "SCW_STOP_REASON";
        fn pstamp_before_release_c() = "pstamp_before_release()";
        fn pstamp_wait_c(manager: Address, done: Opaque, ms: c_uint) -> c_ulong =
            "pstamp_wait(manager, X4P(PATH_DET_NAV_VTABLE), done, ms)";
        fn pstamp_joined_c(manager: Address) = "pstamp_joined(manager, X4P(PATH_DET_NAV_VTABLE))";
        fn pstamp_frame_c(manager: Address) -> c_int = "pstamp_frame(manager)";
        fn path_pass_open_set_c(open: c_long) = "InterlockedExchange(&path_pass_open, open)";
        fn lockstep_seed_c(domain: u64, tick: u64) -> u64 = "lockstep_seed(domain, tick, 0, 0, 0, 0)";
        fn rng_seed_count_c() = "++rng_seeds";
        fn path_join_count_c() = "++path_joins";
        fn travel_pre_timing_c(at: *const i64) = "travel_pre_timing((const LARGE_INTEGER *)at)";
        fn travel_post_timing_c(at: *const i64) = "travel_post_timing((const LARGE_INTEGER *)at)";
        fn travel_join_timing_c(entered: u64, released: u64, joined: u64, left: u64) =
            "travel_join_timing(entered, released, joined, left)";
        fn rmid_after_join_c() = "rmid_after_join()";
        fn mt_late_finish_c() = "mt_late_finish(0)";
        fn uif_step_note_c() = "uif_step_note()";
        fn spline_frame_open_c(at: i64) =
            "(InterlockedExchange64(&scw_frame_qpc, at), InterlockedExchange(&scw_frame_open, 1))";
        fn spline_frame_close_c() = "InterlockedExchange(&scw_frame_open, 0)";
        fn seta_step_c(tick: u64) = "seta_step(tick)";
        fn park_step_c(tick: u64) = "park_step(tick, rf_fps || rmid_armed)";
        fn present_step_mark_c() = "rmid_present_mark(RMID_PRESENT_STEP)";
        fn snapshot_bound_c() -> f64 = "(double)snapshot_bound";
        fn snapshot_prepared_c() -> f64 = "(double)snapshot_prepared";
        fn snapshot_enrolled_count_c() -> f64 = "(double)snapshot_enrolled";
        fn snapshot_failures_c() -> f64 = "(double)snapshot_failures";
        fn path_joins_c() -> f64 = "(double)path_joins";
        fn path_restored_c() -> f64 = "(double)path_restored";
        fn rng_seeds_c() -> f64 = "(double)rng_seeds";
        fn boot_phase_c() -> f64 = "(double)boot_phase";
        fn path_boot_passes_menu_c() -> f64 = "(double)(path_boot_passes[0] + path_boot_passes[1])";
        fn path_boot_passes_load_c() -> f64 = "(double)path_boot_passes[2]";
        fn dt_restored_c() -> f64 = "(double)dt_restored";
        fn flight_restored_c() -> f64 = "(double)flight_restored";
        fn flight_calls_c() -> f64 = "(double)flight_calls";
        fn flight_failures_c() -> f64 = "(double)flight_failures";
        fn flight_refreshes_c() -> f64 = "(double)flight_refreshes";
        fn flight_avoidance_truncated_c() -> f64 = "(double)flight_avoidance_truncated";
        fn flight_inits_c() -> f64 = "(double)flight_inits";
        fn flight_ctor_calls_c() -> f64 = "(double)flight_ctor_calls";
        fn flight_ctor_restored_c() -> f64 = "(double)flight_ctor_restored";
        fn flight_registration_inits_c() -> f64 = "(double)flight_registration_inits";
        fn shield_refresh_calls_c() -> f64 = "(double)shield_refresh_calls";
        fn shield_refresh_failures_c() -> f64 = "(double)shield_refresh_failures";
        fn spline_calls_c() -> f64 = "(double)spline_calls";
        fn spline_failures_c() -> f64 = "(double)spline_failures";
        fn spline_restored_c() -> f64 = "(double)spline_restored";
        fn spline_refreshes_c() -> f64 = "(double)spline_refreshes";
        fn spline_joins_c() -> f64 = "(double)spline_joins";
        fn spline_waits_c() -> f64 = "(double)spline_waits";
        fn spline_timeouts_c() -> f64 = "(double)spline_timeouts";
        fn spline_join_all_c() -> f64 = "(double)spline_join_all";
        fn spline_all_joins_c() -> f64 = "(double)spline_all_joins";
        fn spline_all_waits_c() -> f64 = "(double)spline_all_waits";
        fn spline_all_timeouts_c() -> f64 = "(double)spline_all_timeouts";
        fn spline_all_failures_c() -> f64 = "(double)spline_all_failures";
        fn ai_restored_c() -> f64 = "(double)ai_restored";
        fn ai_calls_c() -> f64 = "(double)ai_calls";
        fn ai_failures_c() -> f64 = "(double)ai_failures";
        fn radar_restored_c() -> f64 = "(double)radar_restored";
        fn radar_calls_c() -> f64 = "(double)radar_calls";
        fn radar_failures_c() -> f64 = "(double)radar_failures";
        fn gravidar_restored_c() -> f64 = "(double)gravidar_restored";
        fn gravidar_frames_c() -> f64 = "(double)gravidar_frames";
        fn gravidar_waits_c() -> f64 = "(double)gravidar_waits";
        fn gravidar_timeouts_c() -> f64 = "(double)gravidar_timeouts";
        fn gravidar_calls_c() -> f64 = "(double)gravidar_calls";
        fn gravidar_failures_c() -> f64 = "(double)gravidar_failures";
        fn gravidar_inits_c() -> f64 = "(double)gravidar_inits";
        fn interrupt_seeds_c() -> f64 = "(double)interrupt_seeds";
        fn interrupt_restored_c() -> f64 = "(double)interrupt_restored";
        fn interrupt_calls_c() -> f64 = "(double)interrupt_calls";
        fn interrupt_failures_c() -> f64 = "(double)interrupt_failures";
        fn interrupt_step_calls_c() -> f64 = "(double)interrupt_step_calls";
        fn nested_action_calls_c() -> f64 = "(double)nested_action_calls";
        fn npc_action_calls_c() -> f64 = "(double)npc_action_calls";
        fn npc_trigger_calls_c() -> f64 = "(double)npc_trigger_calls";
        fn npc_cause_calls_c() -> f64 = "(double)npc_cause_calls";
        fn npc_trigger_seen_c() -> f64 = "(double)npc_trigger_seen";
        fn npc_trigger_foreign_thread_c() -> f64 = "(double)npc_trigger_foreign_thread";
        fn npc_trigger_unsupported_c() -> f64 = "(double)npc_trigger_unsupported";
        fn npc_provenance_calls_c() -> f64 = "(double)npc_provenance_calls";
        fn npc_provenance_unresolved_c() -> f64 = "(double)npc_provenance_unresolved";
        fn npc_provenance_unowned_c() -> f64 = "(double)npc_provenance_unowned";
        fn npc_provenance_failures_c() -> f64 = "(double)npc_provenance_failures";
        fn npc_provenance_overflows_c() -> f64 = "(double)npc_provenance_overflows";
        fn npc_pilot_calls_c() -> f64 = "(double)npc_pilot_calls";
        fn npc_pilot_failures_c() -> f64 = "(double)npc_pilot_failures";
        fn npc_pilot_overflows_c() -> f64 = "(double)npc_pilot_overflows";
        fn npc_pilot_foreign_c() -> f64 = "(double)npc_pilot_foreign";
        fn npc_pilot_unmapped_c() -> f64 = "(double)npc_pilot_unmapped";
        fn npc_pilot_unreadable_c() -> f64 = "(double)npc_pilot_unreadable";
        fn npc_pilot_retired_c() -> f64 = "(double)npc_pilot_retired";
        fn npc_pilot_after_unresolved_c() -> f64 = "(double)npc_pilot_after_unresolved";
        fn npc_exec_calls_c() -> f64 = "(double)npc_exec_calls";
        fn npc_exec_restored_c() -> f64 = "(double)npc_exec_restored";
        fn npc_speak_calls_c() -> f64 = "(double)npc_speak_calls";
        fn npc_speak_restored_c() -> f64 = "(double)npc_speak_restored";
        fn npc_speak_seen_c() -> f64 = "(double)npc_speak_seen";
        fn npc_speak_foreign_thread_c() -> f64 = "(double)npc_speak_foreign_thread";
        fn npc_speak_unowned_c() -> f64 = "(double)npc_speak_unowned";
        fn npc_enqueue_calls_c() -> f64 = "(double)npc_enqueue_calls";
        fn npc_enqueue_restored_c() -> f64 = "(double)npc_enqueue_restored";
        fn npc_finish_calls_c() -> f64 = "(double)npc_finish_calls";
        fn npc_finish_restored_c() -> f64 = "(double)npc_finish_restored";
        fn npc_finish_seen_c() -> f64 = "(double)npc_finish_seen";
        fn npc_finish_foreign_thread_c() -> f64 = "(double)npc_finish_foreign_thread";
        fn npc_finish_unowned_c() -> f64 = "(double)npc_finish_unowned";
        fn npc_ready_calls_c() -> f64 = "(double)npc_ready_calls";
        fn npc_ready_seen_c() -> f64 = "(double)npc_ready_seen";
        fn npc_ready_foreign_c() -> f64 = "(double)npc_ready_foreign";
        fn npc_ready_foreign_thread_c() -> f64 = "(double)npc_ready_foreign_thread";
        fn npc_ready_restored_c() -> f64 = "(double)npc_ready_restored";
        fn npc_deadline_calls_c() -> f64 = "(double)npc_deadline_calls";
        fn npc_deadline_seen_c() -> f64 = "(double)npc_deadline_seen";
        fn npc_deadline_foreign_c() -> f64 = "(double)npc_deadline_foreign";
        fn npc_deadline_foreign_thread_c() -> f64 = "(double)npc_deadline_foreign_thread";
        fn npc_deadline_restored_c() -> f64 = "(double)npc_deadline_restored";
        fn nested_action_restored_c() -> f64 = "(double)nested_action_restored";
        fn world_identity_calls_c() -> f64 = "(double)world_identity_calls";
        fn world_hash_scans_c() -> f64 = "(double)world_hash_scans";
        fn world_hash_failures_c() -> f64 = "(double)world_hash_failures";
        fn world_identity_count_c() -> f64 = "(double)world_identity_count";
        fn world_identity_rev_builds_c() -> f64 = "(double)world_identity_rev_builds";
        fn world_identity_rev_build_us_c() -> f64 = "(double)world_identity_rev_build_us";
        fn world_identity_rev_hits_c() -> f64 = "(double)world_identity_rev_hits";
        fn world_identity_rev_walks_c() -> f64 = "(double)world_identity_rev_walks";
        fn world_identity_late_c() -> f64 = "(double)world_identity_late";
        fn world_identity_failures_c() -> f64 = "(double)world_identity_failures";
        fn world_identity_restored_c() -> f64 = "(double)world_identity_restored";
        fn interrupt_step_restored_c() -> f64 = "(double)interrupt_step_restored";
        fn shape_lifetime_calls_c() -> f64 = "(double)shape_lifetime_calls";
        fn agent_restored_c() -> f64 = "(double)agent_restored";
        fn agent_calls_c() -> f64 = "(double)agent_calls";
        fn agent_failures_c() -> f64 = "(double)agent_failures";
        fn ship_restored_c() -> f64 = "(double)ship_restored";
        fn ship_calls_c() -> f64 = "(double)ship_calls";
        fn ship_failures_c() -> f64 = "(double)ship_failures";
        fn params_calls_c() -> f64 = "(double)params_calls";
        fn weapon_restored_c() -> f64 = "(double)weapon_restored";
        fn weapon_calls_c() -> f64 = "(double)weapon_calls";
        fn weapon_failures_c() -> f64 = "(double)weapon_failures";
        fn weapon_registered_c() -> f64 = "(double)weapon_registered";
        fn params_restored_c() -> f64 = "(double)params_restored";
        fn params_trace_calls_c() -> f64 = "(double)params_trace_calls";
        fn params_trace_failures_c() -> f64 = "(double)params_trace_failures";
        fn nav_restored_c() -> f64 = "(double)nav_restored";
        fn nav_calls_c() -> f64 = "(double)nav_calls";
        fn nav_failures_c() -> f64 = "(double)nav_failures";
        fn nav_inits_c() -> f64 = "(double)nav_inits";
        fn velocity_restored_c() -> f64 = "(double)velocity_restored";
        fn velocity_calls_c() -> f64 = "(double)velocity_calls";
        fn velocity_failures_c() -> f64 = "(double)velocity_failures";
        fn attention_restored_c() -> f64 = "(double)attention_restored";
        fn attention_calls_c() -> f64 = "(double)attention_calls";
        fn attention_failures_c() -> f64 = "(double)attention_failures";
        fn attention_inits_c() -> f64 = "(double)attention_inits";
        fn death_restored_c() -> f64 = "(double)death_restored";
        fn death_calls_c() -> f64 = "(double)death_calls";
        fn death_failures_c() -> f64 = "(double)death_failures";
        fn breakup_installed_c() -> f64 = "(double)brk_installed";
        fn breakup_keyed_c() -> f64 = "(double)brk_keyed";
        fn breakup_other_c() -> f64 = "(double)brk_other";
        fn breakup_lost_c() -> f64 = "(double)brk_lost";
        fn bullet_restored_c() -> f64 = "(double)bullet_restored";
        fn bullet_calls_c() -> f64 = "(double)bullet_calls";
        fn bullet_created_c() -> f64 = "(double)bullet_created";
        fn bullet_failures_c() -> f64 = "(double)bullet_failures";
        fn bullet_unknown_c() -> f64 = "(double)bullet_unknown";
        fn bullet_outside_c() -> f64 = "(double)bullet_outside";
        fn bullet_unsupported_c() -> f64 = "(double)bullet_unsupported";
        fn shape_restored_c() -> f64 = "(double)shape_restored";
        fn shape_calls_c() -> f64 = "(double)shape_calls";
        fn shape_failures_c() -> f64 = "(double)shape_failures";
        fn shape_inits_c() -> f64 = "(double)shape_inits";
        fn shape_dock_registered_c() -> f64 = "(double)shape_dock_registered";
        fn shape_extra_registered_c() -> f64 = "(double)shape_extra_registered";
        fn shape_extra_replaced_c() -> f64 = "(double)shape_extra_replaced";
        fn shape_forced_refreshes_c() -> f64 = "(double)shape_forced_refreshes";
        fn radar_stop_due_c() -> c_int = "radar_installed && radar_failures";
        fn gravidar_stop_due_c() -> c_int = "gravidar_installed && gravidar_failures";
        fn gravidar_key_stop_due_c() -> c_int = "gravidar_key_failures || gravidar_time_failures";
        fn interrupt_stop_due_c() -> c_int =
            "(interrupt_installed || interrupt_event_installed) && interrupt_failures";
        fn script_rng_stop_due_c() -> c_int = "script_rng_armed && script_rng_failures";
        fn md_timed_stop_due_c() -> c_int =
            "(md_timed_armed && md_timed_failures) || (boot_hold_armed && boot_hold_failures)";
        fn md_resume_stop_due_c() -> c_int = "md_resume_armed && md_resume_failures";
        fn find_order_stop_due_c() -> c_int = "find_order_armed && find_order_failures";
        fn region_rng_stop_due_c() -> c_int = "region_rng_armed && region_rng_failures";
        fn gdl_stop_due_c() -> c_int = "gdl_armed && gdl_failures";
        fn spawn_rng_stop_due_c() -> c_int = "spawn_rng_armed && spawn_rng_failures";
        fn ai_wait_stop_due_c() -> c_int = "ai_wait_armed && ai_wait_failures";
        fn speech_time_stop_due_c() -> c_int = "speech_time_armed && speech_time_failures";
        fn ai_stop_due_c() -> c_int = "ai_seeded && ai_failures";
        fn agent_stop_due_c() -> c_int = "agent_seeded && agent_failures";
        fn ship_stop_due_c() -> c_int = "ship_seeded && ship_failures";
        fn weapon_stop_due_c() -> c_int = "weapon_seeded && weapon_failures";
        fn params_stop_due_c() -> c_int = "params_installed && params_trace_failures";
        fn nav_stop_due_c() -> c_int = "nav_installed && nav_failures";
        fn velocity_stop_due_c() -> c_int = "velocity_installed && velocity_failures";
        fn shape_stop_due_c() -> c_int = "shape_installed && shape_failures";
        fn bullet_stop_due_c() -> c_int = "bullet_installed && bullet_failures";
        fn death_stop_due_c() -> c_int = "death_installed && death_failures";
        fn attention_stop_due_c() -> c_int = "attention_installed && attention_failures";
        fn flight_stop_due_c() -> c_int = "flight_installed && flight_failures";
        fn spline_stop_due_c() -> c_int = "spline_installed && spline_failures";
        fn path_det_stop_due_c() -> c_int = "path_det_mask && path_det_failures";
        fn travel_stop_due_c() -> c_int = "travel_installed && travel_failures";
        fn ppar_stop_due_c() -> c_int = "ppar_installed && !ppar_check()";
        fn tsnap_stop_due_c() -> c_int = "tsnap_installed && tsnap_failures";
        fn event_order_stop_due_c() -> c_int = "event_order_armed && event_order_failures";
        fn ai_sched_stop_due_c() -> c_int = "ai_sched_armed && ai_sched_failures";
        fn render_rng_stop_due_c() -> c_int = "render_rng_installed && !render_rng_check()";
        fn bullet_cadence_stop_due_c() -> c_int = "bullet_cadence_installed && !bullet_cadence_check()";
        fn speak_timer_stop_due_c() -> c_int = "speak_timer_installed && !speak_timer_check()";
        fn sclock_stop_due_c() -> c_int = "sclock_armed && !sclock_tick()";
        fn nav_cadence_stop_due_c() -> c_int = "nav_cadence_installed && !nav_cadence_check()";
        fn nav_player_stop_due_c() -> c_int = "nav_player_installed && !nav_player_check()";
        fn ss_stop_due_c() -> c_int = "ss_installed && !ss_check()";
        fn pt_stop_due_c() -> c_int = "pt_installed && !pt_check()";
        fn hzc_stop_due_c() -> c_int = "hzc_installed && !hzc_check()";
        fn seta_stop_due_c() -> c_int = "seta_armed && !seta_check()";
        fn park_stop_due_c() -> c_int = "park_armed && !park_check()";
        fn wr_stop_due_c() -> c_int = "wr_installed && !wr_check()";
        fn iorder_stop_due_c() -> c_int = "iorder_installed && !iorder_check()";
        fn uhf_stop_due_c() -> c_int = "uhf.installed && !uhf_check()";
        fn sinit_stop_due_c() -> c_int = "sinit_armed && !sinit_check()";
        fn mspec_stop_due_c() -> c_int = "mspec_installed && !mspec_intact()";
        fn laud_stop_due_c() -> c_int = "laud_installed && !laud_check()";
        fn fpcb_stop_due_c() -> c_int = "fpcb_installed && !fpcb_intact()";
        fn fpcs_stop_due_c() -> c_int = "fpcs.installed && !fpcs_intact()";
        fn fpcs_due_c() -> c_int = "fpcs.installed && GetCurrentThreadId() == ui_thread";
        fn fpcx_cut_guard_c() = "fpcx_cut_guard()";
        fn tlook_stop_due_c() -> c_int = "tlook_installed && !tlook_intact()";
        fn hown_stop_due_c() -> c_int = "hown_installed && !hown_intact()";
        fn corient_stop_due_c() -> c_int = "corient_installed && !corient_check()";
        fn psnd_stop_due_c() -> c_int = "psnd_installed() && !psnd_check()";
        fn psctx_armed_any_stop_due_c() -> c_int = "psctx_armed_any() && !psctx_check()";
        fn ptran_stop_due_c() -> c_int = "ptran_installed && !ptran_check()";
        fn tz_stop_due_c() -> c_int =
            "tz_installed && (check_turn(CHECK_TURN_TZ) || tz_failures) && !tz_check()";
        fn gwide_stop_due_c() -> c_int = "gwide_active && !gwide_check()";
        fn view_stop_due_c() -> c_int =
            "view_installed && (check_turn(CHECK_TURN_VIEW) || view_failures) && !view_check()";
        fn mt_stop_due_c() -> c_int =
            "mt_installed && (check_turn(CHECK_TURN_MT) || mt_failures) && !mt_check()";
        fn rc_stop_due_c() -> c_int =
            "rc_installed && (check_turn(CHECK_TURN_RC) || rc_failures) && !rc_check()";
        fn rc_stop_reason_c() -> c_uint = "rc_stop_reason()";
        fn wfire_stop_due_c() -> c_int = "wfire_installed && !wfire_check()";
        fn brk_tick_c() = "brk_tick()";
        fn erng_stop_due_c() -> c_int = "erng_installed && !erng_check()";
        fn brng_stop_due_c() -> c_int = "brng_installed && !brng_check()";
        fn hwp_stop_due_c() -> c_int = "hwp_installed && !hwp_check()";
        fn dks_stop_due_c() -> c_int = "dks_installed && !dks_check()";
        fn ptrv_stop_due_c() -> c_int = "ptrv_installed && !ptrv_check()";
        fn sbody_stop_due_c() -> c_int = "sbody_installed && !sbody_check()";
        fn gsw_stop_due_c() -> c_int = "gsw_installed && !gsw_check()";
        fn tast_stop_due_c() -> c_int = "tast_installed && !tast_check()";
        fn tboot_stop_due_c() -> c_int = "tboot_installed && !tboot_check()";
        fn hudw_stop_due_c() -> c_int = "hudw_installed && !hudw_check()";
        fn pbomb_stop_due_c() -> c_int = "pbomb_installed && !pbomb_check()";
        fn animc_stop_due_c() -> c_int = "animc_installed && !animc_check()";
        fn pcov_stop_due_c() -> c_int = "pcov_installed && !pcov_check()";
        fn ul_stop_due_c() -> c_int = "ul_installed && !ul_check()";
        fn ux_stop_due_c() -> c_int = "ux_installed && !ux_check()";
        fn udv_stop_due_c() -> c_int = "udv_installed && !udv_check()";
        fn pmath_stop_due_c() -> c_int = "pmath_installed && !pmath_check()";
        fn nrw_stop_due_c() -> c_int = "nrw_installed && !nrw_check()";
        fn scw_stop_due_c() -> c_int = "scw_installed && !scw_check()";
        fn navs_stop_due_c() -> c_int = "navs_installed && !navs_check()";
        fn xrcp_stop_due_c() -> c_int =
            "xrcp_installed && (check_turn(CHECK_TURN_XRCP) || xrcp_failures) && !xrcp_check()";
        fn fpenv_stop_due_c() -> c_int = "fpenv_installed && !fpenv_tick(stats.issued)";
        fn pdec_stop_due_c() -> c_int = "pdec_installed && !pdec_check()";
        fn pbud_stop_due_c() -> c_int = "pbud_installed && !pbud_check()";
        fn ptf_stop_due_c() -> c_int = "ptf_installed && !ptf_check()";
        fn bpose_stop_due_c() -> c_int = "bpose_installed && !bpose_check()";
        fn ll_stop_due_c() -> c_int = "ll_installed && !ll_check()";
        fn oc_stop_due_c() -> c_int =
            "oc_installed && (check_turn(CHECK_TURN_OC) || oc_failures) && !oc_check()";
        fn po_stop_due_c() -> c_int = "po_installed && !po_check()";
        fn ma_stop_due_c() -> c_int = "ma_installed && !ma_check()";
        fn eco_stop_due_c() -> c_int = "eco_installed && !eco_check()";
        fn fr_stop_due_c() -> c_int = "fr_installed && !fr_check()";
        fn lstr_stop_due_c() -> c_int = "lstr_installed && !lstr_check()";
        fn lkey_stop_due_c() -> c_int = "lkey_installed && !lkey_check()";
        fn slotw_stop_due_c() -> c_int = "slotw.installed && !slotw_check()";
        fn event_rng_armed_c() -> c_int = "event_rng_armed != 0";
        fn event_order_live_c() -> c_int =
            "event_order_installed && event_order_armed && !event_order_failures";
        fn event_rng_check_c(order: c_int) -> c_int = "event_rng_check(order)";
        fn ptrace_stop_due_c() -> c_int = "ptrace_installed && !ptrace_check()";
        fn sorder_turn_due_c() -> c_int =
            "sorder_installed && (check_turn(CHECK_TURN_SORDER) || sorder_failures || sorder_cur.pending)";
        fn sorder_check_c() -> c_int = "sorder_check()";
        fn cplay_stop_due_c() -> c_int = "cplay_installed && !cplay_check()";
        fn areaj_stop_due_c() -> c_int =
            "(areaj_defer_on || areaj_in_flight()) && !areaj_release(stats.issued, AREAJ_JOIN_MS)";
        fn animld_stop_due_c() -> c_int = "animld_installed && !animld_check()";
        fn prng_stop_due_c() -> c_int = "prng_installed && !prng_check()";
        fn noct_stop_due_c() -> c_int =
            "noct_installed && (check_turn(CHECK_TURN_NOCT) || noct_failures) && !noct_check()";
        fn nmesh_stop_due_c() -> c_int =
            "nmesh_installed && (check_turn(CHECK_TURN_NMESH) || nmesh_failures) && !nmesh_check()";
        fn predict_stop_due_c() -> c_int = "!predict_check_live()";
        fn rdisp_stop_due_c() -> c_int = "!rdisp_check()";
        fn rradar_stop_due_c() -> c_int = "!rradar_check()";
        fn rshot_stop_due_c() -> c_int = "!rshot_check()";
        fn rfoot_stop_due_c() -> c_int = "!rfoot_check()";
        fn rmid_tick_stop_due_c() -> c_int = "!rmid_tick_check()";
        fn opred_stop_due_c() -> c_int = "!opred_check_live()";
        fn hitn_stop_due_c() -> c_int = "!hitn_check()";
        fn pfire_stop_due_c() -> c_int = "!pfire_check()";
        fn patk_stop_due_c() -> c_int = "!patk_check()";
        fn pilot_stop_due_c() -> c_int = "pilot_armed && pilot_failures && !pilot_split_held()";
        fn pslot_stop_deferred_c() -> c_int = "pslot_stop_deferred()";
        fn pilot_stop_reason_c() -> c_uint = "pilot_stop_reason()";
        fn laud_frame_c() = "laud_frame()";
        fn hown_due_c() -> c_int = "hown_installed && GetCurrentThreadId() == ui_thread";
        fn hown_judge_refresh_c() = "hown_judge_refresh()";
        fn hown_sweep_c() = "hown_sweep()";
        fn scf_check_c() = "scf_check()";
        fn phyc_check_c() = "phyc_check()";
        fn dring_check_c() = "dring_check()";
        fn tsig_check_c() = "tsig_check()";
        fn rwalk_check_c() = "rwalk_check()";
        fn arng_check_c() = "arng_check()";
        fn txf_check_c() = "txf_check()";
        fn cache_prefetch_stop_due_c() -> c_int = "cache_prefetch_stop_due()";
        fn holo_steponly_stop_due_c() -> c_int = "holo_steponly_stop_due()";
        fn pose_local_stop_due_c() -> c_int = "pose_local_stop_due()";
        fn cplay_keep_frame_c() = "cplay_keep_frame(stats.issued)";
        fn tick_original_c() -> Option<extern "C" fn(Opaque, u8)> = "(tick_fn)(X4P(TICK_RVA))";
        fn swatch_loop_c(loading: u8) = "swatch_mark(SWATCH_LOOP, loading)";
        fn leave_due_c() -> c_int = "leave_due()";
        fn leave_stop_reason_c() -> c_uint = "LEAVE_STOP_REASON";
        fn chome_tick_c() = "chome_tick()";
        fn world_identity_stop_due_c() -> c_int = "world_identity_installed && world_identity_failures";
        fn created_stop_due_c() -> c_int = "created_armed && created_failures";
        fn created_stop_reason_c() -> c_uint = "CREATED_STOP_REASON";
        fn snapshot_failed_c() -> c_int = "snapshot_failures != 0";
        fn snapshot_unenrolled_c() -> c_int =
            "stats.issued >= join_tick_base() + 4 && snapshot_enrolled != 12";
        fn join_boot_frame_c() = "join_boot_frame()";
        fn boot_started_c() -> u64 = "boot_started";
        fn ai_sched_boot_refused_c(phase: c_int) -> c_int =
            "ai_sched_armed && !ai_sched_boot(phase) && (InterlockedIncrement64(&ai_sched_failures), 1)";
        fn ai_sched_release_refused_c() -> c_int =
            "ai_sched_armed && !ai_sched_release() && (InterlockedIncrement64(&ai_sched_failures), 1)";
        fn world_identity_seal_c() = "world_identity_seal()";
        fn created_begin_refused_c() -> c_int = "!created_begin()";
        fn rid_seal_refused_c() -> c_int = "!rid_seal()";
        fn rid_stop_reason_c() -> c_uint = "RID_STOP_REASON";
        fn gravidar_drain_refused_c() -> c_int = "gravidar_time_sync && !gravidar_boot_drain()";
        fn gravidar_time_failure_c() = "InterlockedIncrement64(&gravidar_time_failures)";
        fn ai_sched_admit_refused_c() -> c_int =
            "ai_sched_armed && !ai_sched_admit() && (InterlockedIncrement64(&ai_sched_failures), 1)";
        fn boot_hold_admit_refused_c() -> c_int =
            "boot_hold_armed && !boot_hold_admit() && (InterlockedIncrement64(&boot_hold_failures), 1)";
        fn gdl_admit_refused_c() -> c_int =
            "gdl_armed && !gdl_admit() && (InterlockedIncrement64(&gdl_failures), 1)";
        fn gdl_stop_reason_c() -> c_uint = "GDL_STOP_REASON";
        fn join_jobs_once_c() = "join_jobs_once()";
        fn uiguard_admit_wait_c() = "uiguard_admit_wait()";
        fn join_admit_refused_c() -> c_int = "!join_admit()";
        fn join_stop_reason_c() -> c_uint = "JOIN_STOP_REASON";
        fn unowned_detail_set_c(text: CText) = "gate_unowned_detail = text";
        fn snapshot_bind_due_c() -> c_int = "snapshot_configured && !snapshot_bound";
        fn snapshot_bind_c() -> c_int =
            "snapshot_bind((snapshot_find_fn)(X4P(0xced70)), *(void **)(X4P(0x6cf1500)))";
        fn rf_gap_c() -> c_int = "rf_gap != 0";
        fn rf_started_c() -> c_uint = "RF_STARTED";
        fn rf_stop_reason_c() -> c_uint = "RF_STOP_REASON";
        fn rf_after_frame_c() -> c_int = "rf_after_frame()";
        fn rf_admit_c(original: Option<extern "C" fn(Opaque, u8)>, frame: Opaque, loading: u8) -> c_uint =
            "rf_admit(original, frame, loading, rf_reply, sizeof(rf_reply))";
        fn rf_close_gap_c() -> c_int = "rf_close_gap()";
        fn rf_step_counted_c() = "rf_step_counted()";
        fn rf_ft_begin_c() -> i64 = "rf_ft_begin.QuadPart";
        fn previous_game_c() -> f64 = "previous_game";
        fn previous_game_set_c(game: f64) = "previous_game = game";
        fn stats_game_c() -> f64 = "stats.game";
        fn stats_real_c() -> f64 = "stats.real";
        fn stats_issue_c() = "++stats.issued";
        fn stats_times_read_c() =
            "(stats.game = *(double *)(X4P(GAME_RVA)), stats.real = *(double *)(X4P(REAL_RVA)))";
        fn game_now_c() -> f64 = "*(double *)(X4P(GAME_RVA))";
        fn join_skip_dt_once_c() -> c_int = "join_skip_dt_once()";
        fn gate_step_dt_c() -> f64 = "gate_step_dt()";
        fn stats_max_dt_error_c() -> f64 = "stats.max_dt_error";
        fn stats_max_dt_error_set_c(error: f64) = "stats.max_dt_error = error";
        fn stats_report_tick_c() -> u64 = "stats.report_tick";
        fn stats_complete_c() = "stats.completed = stats.issued";
        fn stats_completed_c() -> u64 = "stats.completed";
        fn stats_wait_game_delta_c() -> f64 = "stats.wait_game_delta";
        fn stats_wait_game_delta_set_c(drift: f64) = "stats.wait_game_delta = drift";
        fn stats_wait_c() = "++stats.waits";
        fn created_frame_refused_c() -> c_int = "!created_frame(stats.completed)";
        fn actor_all_frame_c() = "actor_all_frame(stats.completed)";
        fn mt_join_refused_c() -> c_int = "mt_installed && !mt_join_frame(stats.completed, MT_TIMEOUT_MS, 0)";
        fn mt_stop_reason_c() -> c_uint = "MT_STOP_REASON";
        fn noct_join_refused_c() -> c_int =
            "noct_installed && !noct_join(stats.completed, NOCT_JOIN_MS) && (noct_open_builds(), 1)";
        fn noct_stop_reason_c() -> c_uint = "NOCT_STOP_REASON";
        fn nmesh_join_refused_c() -> c_int =
            "nmesh_installed && !nmesh_join(stats.completed, NMESH_JOIN_MS) && (nmesh_open_builds(), 1)";
        fn nmesh_stop_reason_c() -> c_uint = "NMESH_STOP_REASON";
        fn rid_frame_refused_c() -> c_int = "!rid_frame(stats.completed)";
        fn rc_join_refused_c() -> c_int = "rc_installed && !rc_join_point(stats.completed)";
        fn areaj_settle_c() = "areaj_settle(stats.completed)";
        fn join_boundary_c() = "join_boundary(stats.completed)";
        fn join_pool_step_c() = "join_pool_step(stats.issued)";
        fn psave_boundary_c() = "psave_boundary(stats.completed)";
        fn capture_refused_c(frame: Opaque, loading: u8) -> c_int =
            "portable_needs_rotation() || !portable_native_capture(stats.completed, frame, loading)";
        fn wcg_stop_invalid_c() -> c_uint = "WCG_STOP_INVALID";
        fn portable_transport_tick_c(
            original: Option<extern "C" fn(Opaque, u8)>,
            frame: Opaque,
            loading: u8
        ) = "portable_transport_tick(original, frame, loading)";
        fn pfresh_seal_c() = "pfresh_seal(stats.completed, blob_proposal)";
        fn secret_c() -> CText = "secret";
        fn digest_text_c() -> CText = "digest";
        fn blob_proposal_c() -> CText = "blob_proposal";
        fn proposal_c() -> CText = "proposal";
        fn wire_clients_c() -> c_uint = "wire_clients";
        fn adapt_epoch_c() -> c_uint = "adapt_epoch";
        fn wcg_prepare_c(packet: *mut c_char, length: *mut c_int, capacity: usize) -> c_uint =
            "wcg_prepare(packet, length, capacity)";
        fn rf_boundary_c(
            original: Option<extern "C" fn(Opaque, u8)>,
            frame: Opaque,
            loading: u8,
            packet: *const c_char,
            length: usize,
            reply: *mut c_char,
            capacity: usize,
            begin: LargeInteger
        ) -> c_uint = "rf_boundary(original, frame, loading, packet, length, reply, capacity, begin)";
        fn adapt_frame_c(
            packet: *const c_char,
            length: usize,
            reply: *mut c_char,
            capacity: usize
        ) -> c_uint =
            "adapt_frame(packet, length, reply, capacity)";
        fn lookahead_frame_c(
            packet: *const c_char,
            length: usize,
            reply: *mut c_char,
            capacity: usize
        ) -> c_uint =
            "lookahead_frame(packet, length, reply, capacity)";
        fn portable_native_configured_c() -> c_int = "portable_native_configured != 0";
        fn portable_native_refuse_c(stage: CText) =
            "(portable_native_stage = stage, InterlockedIncrement64(&portable_native_failures))";
        fn wire_send_c(packet: *const c_char, length: usize) = "gate_wire_send(packet, length)";
        fn swatch_wait_c() = "swatch_wait()";
        fn wire_recv_c(reply: *mut c_char, capacity: c_int) -> c_int = "gate_wire_recv(reply, capacity)";
        fn swatch_waited_c() = "swatch_waited()";
        fn receive_failed_c() -> c_int =
            "({ int error = WSAGetLastError(); error != WSAETIMEDOUT && error != WSAEWOULDBLOCK && error != WSAEINTR && error != WSA_IO_PENDING && error != WSAEMSGSIZE && error != WSAENETDOWN && error != WSAENETUNREACH && error != WSAENETRESET && error != WSAECONNABORTED && error != WSAECONNRESET && error != WSAENOBUFS && error != WSAECONNREFUSED && error != WSAEHOSTUNREACH; })";
        fn wcg_stop_c() -> c_uint = "wcg.stop";
        fn join_own_c() -> CText = "join_own(stats.completed, blob_proposal)";
        fn permit_blobs_c(reply: *const c_char, count: usize, permit: *const c_char, own: CText) -> c_int =
            "gate_permit_blobs(reply, count, permit, stats.slot, wire_clients, own, blob_inputs)";
        fn permit_inputs_c(reply: *const c_char, permit: *const c_char) -> c_int =
            "gate_permit_inputs(reply, permit, stats.slot, proposal, inputs[0], inputs[1])";
        fn inputs_nonzero_c() -> c_int = "strcmp(inputs[0], \"00000000\") || strcmp(inputs[1], \"00000000\")";
    }
    c_vars {
        #[thread_own] crash_note_guard_depth: c_uint = "crash_note_guard_depth";
        x4_build: c_uint = "x4_build";
        image: Address = "image";
        hash_kept_table: [HashKept; HASH_KEPT_SLOTS] = "hash_kept_table";
        hash_kept_lock: SRWLOCK = "hash_kept_lock";
        hash_calls: Volatile<i64> = "hash_calls";
        hash_kept_hits: Volatile<i64> = "hash_kept_hits";
        hash_hashed: Volatile<i64> = "hash_hashed";
        hash_kept_full: Volatile<i64> = "hash_kept_full";
        hash_kept_bytes: u64 = "hash_kept_bytes";
        pin_stride: c_uint = "pin_stride";
        pin_stride_full: Volatile<i64> = "pin_stride_full";
        pin_stride_skipped: Volatile<i64> = "pin_stride_skipped";
        pin_stride_gap: Volatile<i64> = "pin_stride_gap";
        read_local_fast: c_int = "read_local_fast";
        read_local_calls: u64 = "read_local_calls";
        saved_dt_bits: u64 = "saved_dt_bits";
        fixed_dt_bits: u64 = "fixed_dt_bits";
        dt_installed: c_int = "dt_installed";
        dt_restored: c_int = "dt_restored";
        boot_mode: c_int = "boot_mode";
        boot_phase: c_int = "boot_phase";
        boot_adopted: c_int = "boot_adopted";
        ui_thread: c_ulong = "ui_thread_move";
        main_thread: c_ulong = "main_thread";
        gate_check_turns: c_uint = "gate_check_turns";
        gate_check_calls: u64 = "gate_check_calls";
        rmid_period: Volatile<i64> = "rmid_period";
        rmid_unit: Volatile<i64> = "rmid_unit";
        rmid_unit_gap: Volatile<i64> = "rmid_unit_gap";
        rmid_period_cur: Volatile<i64> = "rmid_period_cur";
        rmid_period_ph: [i64; RMID_PHASES] = "rmid_period_ph";
        rmid_unit_ph: [i64; RMID_PHASES] = "rmid_unit_ph";
        gate_check_stride: c_uint = "gate_check_stride";
        gate_play_mode: c_int = "gate_play_mode";
        original_word: u64 = "original_word";
        installed: c_int = "installed";
        timeout_ms: c_uint = "timeout_ms";
        path_installed: c_int = "path_installed";
        path_restored: c_int = "path_restored";
        path_options: c_uint = "path_options";
        remote_port: c_uint = "remote_port";
        boot_options: u64 = "boot_options";
        portable_wire_lock: SRWLOCK = "portable_wire_lock";
        portable_wire_restore_lock: SRWLOCK = "portable_wire_restore_lock";
        trate_armed: c_int = "trate_armed";
        trate_test_ms: c_uint = "trate_test_ms";
        trate_test_steps: u64 = "trate_test_steps";
        rf_last_start: i64 = "rf_last_start";
        ft_wait: u64 = "ft_wait";
        ft_frame: u64 = "ft_frame";
        ft_sum_wait: u64 = "ft_sum_wait";
        ft_sum_frame: u64 = "ft_sum_frame";
        ft_frames: u64 = "ft_frames";
        ft_last_end: u64 = "ft_last_end";
        ft_checks: u64 = "ft_checks";
        ft_sum_checks: u64 = "ft_sum_checks";
        ft_created: u64 = "ft_created";
        ft_join: u64 = "ft_join";
        ft_outside: u64 = "ft_outside";
        ft_sum_outside: u64 = "ft_sum_outside";
        ft_pre: u64 = "ft_pre";
        ft_sum_pre: u64 = "ft_sum_pre";
        ft_capture: u64 = "ft_capture";
        ft_sum_capture: u64 = "ft_sum_capture";
        ft_reads: u64 = "ft_reads";
        ft_reads_last: u64 = "ft_reads_last";
    }
    constants {
        #[c_define = "16u"] GATE_CHECK_TURNS = state::DEFAULT_CHECK_TURNS;
        #[c_define = "4096u"] HASH_KEPT_SLOTS = HASH_KEPT_SLOTS;
        #[c_define = "32u"] HASH_KEPT_PROBES = HASH_KEPT_PROBES;
        #[c_define = "(1u << 20)"] HASH_KEPT_BYTES = HASH_KEPT_BYTES;
        #[c_define = "(32u << 20)"] HASH_KEPT_TOTAL = HASH_KEPT_TOTAL;
        #[c_define = "0xfa2d70u"] TICK_RVA = TICK_RVA;
        #[c_define = "600000ULL"] BOOT_LIMIT_MS = BOOT_LIMIT_MS;
        #[c_define = "0"] PATH_THREAD_NONE = PATH_THREAD_NONE;
        #[c_define = "1"] PATH_THREAD_MOVEWORKER = PATH_THREAD_MOVEWORKER;
        #[c_define = "2"] PATH_THREAD_MAIN = PATH_THREAD_MAIN;
        #[c_define = "3"] PATH_THREAD_PASS = PATH_THREAD_PASS;
        #[c_define = "4"] PATH_THREAD_OTHER = PATH_THREAD_OTHER;
        RMID_PHASES = RMID_PHASES;
        RMID_COST_US = RMID_COST_US;
        RF_MARGIN_US = RF_MARGIN_US;
        WM_QUIT = WM_QUIT;
        WM_CLOSE = WM_CLOSE;
        WM_SYSCOMMAND = WM_SYSCOMMAND;
        SC_CLOSE = SC_CLOSE;
        WM_NCLBUTTONDOWN = WM_NCLBUTTONDOWN;
        WM_NCLBUTTONUP = WM_NCLBUTTONUP;
        HTCLOSE = HTCLOSE;
        WM_SYSKEYDOWN = WM_SYSKEYDOWN;
        WM_SYSKEYUP = WM_SYSKEYUP;
        VK_F4 = VK_F4;
        #[c_define = "4096u"] READ_LOCAL_FAST_MAX = READ_LOCAL_FAST_MAX;
        #[c_define = "0x6fa9000u"] FP_VIEW_IMAGE_SPAN = FP_VIEW_IMAGE_SPAN;
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS = MODULE_FROM_ADDRESS;
        GET_MODULE_HANDLE_EX_FLAG_PIN = MODULE_PIN;
        #[c_define = "0"] CHECK_TURN_SINIT = turn::SINIT;
        #[c_define = "1"] CHECK_TURN_TZ = turn::TZ;
        #[c_define = "2"] CHECK_TURN_VIEW = turn::VIEW;
        #[c_define = "3"] CHECK_TURN_MT = turn::MT;
        #[c_define = "4"] CHECK_TURN_RC = turn::RC;
        #[c_define = "5"] CHECK_TURN_XRCP = turn::XRCP;
        #[c_define = "6"] CHECK_TURN_OC = turn::OC;
        #[c_define = "7"] CHECK_TURN_SORDER = turn::SORDER;
        #[c_define = "8"] CHECK_TURN_NOCT = turn::NOCT;
        #[c_define = "9"] CHECK_TURN_NMESH = turn::NMESH;
        #[c_define = "10"] CHECK_TURN_COUNT = turn::COUNT;
        EXCEPTION_ACCESS_VIOLATION = EXCEPTION_ACCESS_VIOLATION;
        EXCEPTION_GUARD_PAGE = EXCEPTION_GUARD_PAGE;
        #[c_define = "0x12ae9d2u"] CALL_RVA = CALL_RVA;
        #[c_define = "0x12ae9d0u"] WORD_RVA = WORD_RVA;
        #[c_define = "0x6cf1570u"] TABLE_RVA = TABLE_RVA;
        THUNK_PAGE_SIZE = THUNK_PAGE_SIZE;
        MEM_COMMIT = MEM_COMMIT;
        MEM_RESERVE = MEM_RESERVE;
        MEM_RELEASE = MEM_RELEASE;
        PAGE_READWRITE = PAGE_READWRITE;
        PAGE_EXECUTE_READ = PAGE_EXECUTE_READ;
        PF_COMPARE_EXCHANGE128 = PF_COMPARE_EXCHANGE128;
        #[c_define = "(1ULL << 50)"] SOLVER_OPTION = SOLVER_OPTION;
        #[c_define = "(1ULL << 51)"] REGISTRY_MD_BIT = REGISTRY_MD_BIT;
        REQUEST_OPTION = REQUEST_OPTION;
        ACTOR_DYNAMIC_FIRST = ACTOR_DYNAMIC_FIRST;
        ACTOR_CAPACITY = ACTOR_CAPACITY;
        SHAPE_RECORDS = SHAPE_RECORDS;
        LOCKSTEP_RNG_SCHEMA = LOCKSTEP_RNG_SCHEMA;
        TRAVEL_PRE_PARTS = TRAVEL_PRE_PARTS;
        TRAVEL_POST_PARTS = TRAVEL_POST_PARTS;
    }
    layouts {
        #[c_typedef] type hash_kept_t = HashKept {
            data: data, bytes: bytes, length: length, expected: expected, pad: pad
        };
        #[c_typedef] type gate_released = ReleasedSession {
            done: done, pad: pad, bytes: bytes, buffers: buffers, tail: tail
        };
        #[c_typedef] type gate_stats = GateStats {
            issued: issued, completed: completed, waits: waits, report_tick: report_tick, game: game,
            real: real, wait_game_delta: wait_game_delta, max_dt_error: max_dt_error, active: active,
            reason: reason, restored: restored, slot: slot
        };
    }
}

/// C's digest_hex: 0 past DIGEST_LENGTH_MAX or when BCrypt refused, else 1 with the hex and its 0 in `out`.
fn digest(data: *const c_void, length: usize, out: *mut c_char) -> c_int {
    if length > DIGEST_LENGTH_MAX {
        return 0;
    }
    let mut hex = [0u8; 65];
    if !digest_compute::digest_hex(x4::mem::own_slice(data.cast(), length), &mut hex) {
        return 0;
    }
    for (to, from) in slice_mut(out, hex.len()).iter_mut().zip(hex) {
        *to = from as c_char;
    }
    1
}

/// The kept-pass record of `slot` in C's table, in place.
fn kept_word(slot: u32) -> Word<HashKept> {
    let table = Address::new(hash_kept_table.as_ptr() as usize);
    Word::at(table.offset(slot as usize * size_of::<HashKept>())).expect("hash_kept_table")
}

/// C's hash_kept_table[slot] (under hash_kept_lock).
pub fn kept_at(slot: u32) -> HashKept {
    kept_word(slot).get()
}

/// C's hash_kept_table[slot] = record (under hash_kept_lock, exclusive).
pub fn kept_store(slot: u32, record: HashKept) {
    kept_word(slot).set(record);
}

/// C's InterlockedIncrement64 on one of the pin counters.
pub fn count(counter: &CVar<i64>) {
    let at = Address::new(counter.as_ptr() as usize);
    loop {
        let seen = at.load_plain::<u64>();
        if at.compare_exchange_u64(seen, seen.wrapping_add(1)) == seen {
            return;
        }
    }
}

/// The `length` bytes at `at` (a caller's pin range or a kept copy), read in place as C's memcmp / BCrypt
/// read them.
pub fn bytes_at<'a>(at: Address, length: u32) -> &'a [u8] {
    x4::mem::own_slice(at.as_c(), length as usize)
}

/// The first `length` bytes of a C heap block of ours.
pub fn block_bytes<'a>(block: CBlock<u8>, length: u32) -> &'a [u8] {
    x4::mem::own_slice(block.as_ptr(), length as usize)
}

/// The address C keeps for a C heap block (hash_kept_t's bytes).
pub fn block_address(block: CBlock<u8>) -> Address {
    Address::new(block.as_ptr() as usize)
}

/// A C string's bytes up to its 0 (None for NULL).
pub fn text<'a>(expected: CText) -> Option<&'a [u8]> {
    cstr(expected.as_ptr())
}

/// The image base the gate verified (C's image; null before).
pub fn image_base() -> Address {
    image.get()
}

/// The running build's row of the build table (C's x4_build; 0 = X4 9.00).
pub fn build() -> c_uint {
    x4_build.get()
}

/// C's GetModuleHandleW(NULL): the running executable's base (None for NULL).
pub fn running_image() -> Option<Address> {
    let base = running_image_c();
    (!base.is_null()).then_some(base)
}

/// C's GetModuleFileNameW(NULL, out, its length): the running executable's path; the characters written (the
/// length when it did not fit, 0 on failure). Asked of C: a test program names X4's executable there.
pub fn module_path(out: &mut [u16]) -> usize {
    module_path_c(out.as_mut_ptr().cast(), out.len() as c_ulong) as usize
}

/// C's x4_pin_sha: the running build's hash for an image pin at `rva` (else `expected`).
pub fn pin_sha(rva: usize, length: u32, expected: CText) -> CText {
    pin_sha_c(rva, length, expected)
}

/// C's x4_pin_sha_copy: the running build's hash for a module's own copy of image bytes (else `expected`).
pub fn pin_sha_copy(length: u32, expected: CText) -> CText {
    pin_sha_copy_c(length, expected)
}

/// C's fp_patch_overlaps: some module's code patch lies inside the `length` bytes at `data`.
pub fn patch_overlaps(data: Address, length: u32) -> bool {
    originals_restore::overlaps(data, length as usize)
}

/// C's memcpy(view, data, length) and fp_patch_view(data, view, length): the bytes as X4's original ones.
pub fn patch_view(data: Address, view: CBlock<u8>, length: u32) {
    let bytes = bytes_at(data, length);
    view.with_mut(|room| {
        room[..bytes.len()].copy_from_slice(bytes);
        originals_restore::patch_view(data, &mut room[..bytes.len()]);
    });
}

/// C's join_package_line over C's name and output buffer (0 for a NULL name).
fn package_line(name: *const c_char, out: *mut c_char, capacity: usize) -> c_int {
    let Some(name) = cstr(name) else {
        return 0;
    };
    flag(answers_get::package_line_get(name, slice_mut(out.cast::<u8>(), capacity)))
}

/// C's InterlockedCompareExchange(&path_pass_open, 0, 0): a pathing pass is open (its release to its join).
pub fn pass_open() -> bool {
    pass_open_c() != 0
}

/// C's portable_wire_enabled: the portable wire is on (its own startup bound).
pub fn portable_wire_enabled() -> bool {
    portable_wire_enabled_c() != 0
}

/// C's join_rx.based: this client joined from a package (a hot joiner).
pub fn join_based() -> bool {
    join_based_c() != 0
}

/// C's join_rx.t.lua over its length: the joiner's package's LUA section (None without one).
pub fn join_lua<'a>() -> Option<&'a [u8]> {
    let lua = join_lua_c();
    if lua.is_null() { None } else { Some(slice(lua.cast::<u8>(), join_lua_len_c())) }
}

/// A C pointer to X4 memory as an address (compared and offset only, never dereferenced here).
fn address_of(source: *const c_void) -> Address {
    Address::new(source as usize)
}

/// C's hex_words over C's output buffer and words.
fn hex_text(out: *mut c_char, capacity: usize, words: *const u32, count: c_uint) -> c_int {
    words_encode::hex_words(slice_mut(out.cast::<u8>(), capacity), slice(words, count as usize)) as c_int
}

/// C's read_copy_guarded: `dest.len()` bytes at `source` under C's __try (an access violation or a guard
/// page fails it).
pub fn copy_guarded(source: Address, dest: &mut [u8]) -> bool {
    copy_guarded_c(dest.as_mut_ptr(), source, dest.len()) != 0
}

/// The sampler's guarded copy shares the crash handler's read depth and catches access violations only.
pub fn sample_guarded(source: Address, dest: &mut [u8]) -> bool {
    sample_guarded_c(dest.as_mut_ptr(), source, dest.len()) != 0
}

/// C's ReadProcessMemory of our own process: all of `dest.len()` bytes at `source` were read.
pub fn process_memory_read(source: Address, dest: &mut [u8]) -> bool {
    process_read_c(source, dest.as_mut_ptr(), dest.len()) != 0
}

/// C's fp_patch_view(source, dest, its length): the bytes read from `source` as X4's original ones.
pub fn patch_view_in_place(source: Address, dest: &mut [u8]) {
    originals_restore::patch_view(source, dest);
}

/// C's fp_view_exec_span over C's out-parameters (left as they were when there is no span).
fn exec_span(base: *const u8, lo: *mut u32, hi: *mut u32) -> c_int {
    let Some((first, end)) = sections_read::exec_span_read(Address::new(base as usize)) else {
        return 0;
    };
    put(lo, first);
    put(hi, end);
    1
}

/// One module's code patch calls: whether it lies in a range, and its undo in a copy of the range.
type Patcher = (fn(Address, usize) -> c_int, fn(Address, *mut u8, usize));

/// How many modules have code patches (fp_patch_overlaps / fp_patch_view's list).
pub const PATCHERS: usize = 37;

/// The modules with code patches, in C's order.
const PATCHER_CALLS: [Patcher; PATCHERS] = [
    (|s, n| foreign_overlaps_c(s, n), |s, c, n| foreign_unpatch_c(s, c, n)),
    (|s, n| osolv_overlaps_c(s, n), |s, c, n| osolv_unpatch_c(s, c, n)),
    (|s, n| nsolv_overlaps_c(s, n), |s, c, n| nsolv_unpatch_c(s, c, n)),
    (|s, n| xrcp_overlaps_c(s, n), |s, c, n| xrcp_unpatch_c(s, c, n)),
    (|s, n| pcol_overlaps_c(s, n), |s, c, n| pcol_unpatch_c(s, c, n)),
    (|s, n| pmath_overlaps_c(s, n), |s, c, n| pmath_unpatch_c(s, c, n)),
    (|s, n| nrw_overlaps_c(s, n), |s, c, n| nrw_unpatch_c(s, c, n)),
    (|s, n| scw_overlaps_c(s, n), |s, c, n| scw_unpatch_c(s, c, n)),
    (|s, n| navs_overlaps_c(s, n), |s, c, n| navs_unpatch_c(s, c, n)),
    (|s, n| pdec_overlaps_c(s, n), |s, c, n| pdec_unpatch_c(s, c, n)),
    (|s, n| pbud_overlaps_c(s, n), |s, c, n| pbud_unpatch_c(s, c, n)),
    (|s, n| ptf_overlaps_c(s, n), |s, c, n| ptf_unpatch_c(s, c, n)),
    (|s, n| bpose_overlaps_c(s, n), |s, c, n| bpose_unpatch_c(s, c, n)),
    (|s, n| fr_len_overlaps_c(s, n), |s, c, n| fr_len_unpatch_c(s, c, n)),
    (|s, n| sinit_overlaps_c(s, n), |s, c, n| sinit_unpatch_c(s, c, n)),
    (|s, n| ppar_overlaps_c(s, n), |s, c, n| ppar_unpatch_c(s, c, n)),
    (|s, n| ppass_overlaps_c(s, n), |s, c, n| ppass_unpatch_c(s, c, n)),
    (|s, n| travel_overlaps_c(s, n), |s, c, n| travel_unpatch_c(s, c, n)),
    (|s, n| seta_overlaps_c(s, n), |s, c, n| seta_unpatch_c(s, c, n)),
    (|s, n| park_overlaps_c(s, n), |s, c, n| park_unpatch_c(s, c, n)),
    (|s, n| gshadow_overlaps_c(s, n), |s, c, n| gshadow_unpatch_c(s, c, n)),
    (|s, n| gplay_overlaps_c(s, n), |s, c, n| gplay_unpatch_c(s, c, n)),
    (|s, n| gturn_overlaps_c(s, n), |s, c, n| gturn_unpatch_c(s, c, n)),
    (|s, n| pvehk_now_overlaps_c(s, n), |s, c, n| pvehk_now_unpatch_c(s, c, n)),
    (|s, n| fnot_overlaps_c(s, n), |s, c, n| fnot_unpatch_c(s, c, n)),
    (|s, n| uipev_overlaps_c(s, n), |s, c, n| uipev_unpatch_c(s, c, n)),
    (|s, n| scf_overlaps_c(s, n), |s, c, n| scf_unpatch_c(s, c, n)),
    (|s, n| tsig_overlaps_c(s, n), |s, c, n| tsig_unpatch_c(s, c, n)),
    (|s, n| phyc_overlaps_c(s, n), |s, c, n| phyc_unpatch_c(s, c, n)),
    (|s, n| rwalk_overlaps_c(s, n), |s, c, n| rwalk_unpatch_c(s, c, n)),
    (|s, n| txf_overlaps_c(s, n), |s, c, n| txf_unpatch_c(s, c, n)),
    (|s, n| dring_overlaps_c(s, n), |s, c, n| dring_unpatch_c(s, c, n)),
    (|s, n| arng_overlaps_c(s, n), |s, c, n| arng_unpatch_c(s, c, n)),
    (|s, n| lkey_overlaps_c(s, n), |s, c, n| lkey_unpatch_c(s, c, n)),
    (|s, n| cpf_overlaps_c(s, n), |s, c, n| cpf_unpatch_c(s, c, n)),
    (|s, n| animld_overlaps_c(s, n), |s, c, n| animld_unpatch_c(s, c, n)),
    // The patch library's installed sites (x4_patches_installed), the Rust modules' included.
    (|s, n| registry_overlaps_c(s, n), |s, c, n| registry_unpatch_c(s, c, n)),
];

/// Module `module`'s code patch lies inside the `bytes` at `source`.
pub fn patcher_overlaps(module: usize, source: Address, bytes: usize) -> bool {
    (PATCHER_CALLS[module].0)(source, bytes) != 0
}

/// Module `module`'s patches undone in `copy` (the bytes read at `source`).
pub fn patcher_unpatch(module: usize, source: Address, copy: &mut [u8]) {
    (PATCHER_CALLS[module].1)(source, copy.as_mut_ptr(), copy.len());
}

/// C's fp_view_image: the image whose executable span was published (null before).
pub fn view_image() -> Address {
    Address::new(view_image_c())
}

/// C's fp_view_lo: the published span's start.
pub fn view_lo() -> Address {
    Address::new(view_lo_c())
}

/// C's fp_view_hi: the published span's end.
pub fn view_hi() -> Address {
    Address::new(view_hi_c())
}

/// C's publication of the span: its bounds, a full barrier, then the image they belong to.
pub fn view_publish(base: Address, lo: Address, hi: Address) {
    view_bounds_set_c(lo.value(), hi.value());
    view_image_set_c(base.value());
}

/// C's start_gate over C's texts (the boot as a flag).
fn start(
    slot: c_uint,
    port: c_uint,
    token: *const c_char,
    timeout: c_uint,
    digest: *const c_char,
    boot: c_int,
) -> c_int {
    let token = CText::from_c(token);
    let digest = CText::from_c(digest);
    gates_start::start_gate(slot, port, token, timeout, digest, boot != 0) as c_int
}

/// C's thunk_prepare_page: the page's stubs written while it is writable.
pub fn thunk_prepare_page(page: Address) -> bool {
    thunk_prepare_page_c(page) != 0
}

/// C's thunk_page_rx: the page is ours, committed and read and execute only.
pub fn thunk_page_rx(page: Address) -> bool {
    thunk_page_rx_c(page) != 0
}

/// C's thunk_slot_ready: the thunk page's slot at `offset` is written and live.
pub fn thunk_slot_ready(offset: u32) -> bool {
    thunk_slot_ready_c(offset) != 0
}

/// C's PeekMessageW for one message kind (PM_NOREMOVE, 0: left queued): the first one's wParam and lParam.
pub fn peek(kind: u32) -> Option<(u64, i64)> {
    let mut w_param = 0u64;
    let mut l_param = 0i64;
    if peek_c(kind, &mut w_param, &mut l_param) != 0 { Some((w_param, l_param)) } else { None }
}

/// C's park_armed: the parked frames hold the drawing (no extra frames).
pub fn parked() -> bool {
    parked_c() != 0
}

/// C's InterlockedCompareExchange(&rf_ready_flag, 0, 0): the last boundary found render-only frames ready.
pub fn frames_ready() -> bool {
    frames_ready_c() != 0
}

/// The midstep frames' period words the step rate scales (C's volatile LONG64s, read and written
/// interlocked).
#[derive(Clone, Copy)]
pub enum MidWord {
    /// C's rmid_period: the steps' period, a moving mean.
    Period,
    /// C's rmid_unit: the display clock's step unit under 'even' pacing.
    Unit,
    /// C's rmid_unit_gap: the same for the gap after the running step.
    UnitGap,
    /// C's rmid_period_cur: the running step's own phase's period.
    Current,
}

/// The address of one of the midstep frames' period words.
fn mid_word(word: MidWord) -> Address {
    let at = match word {
        MidWord::Period => rmid_period.as_ptr(),
        MidWord::Unit => rmid_unit.as_ptr(),
        MidWord::UnitGap => rmid_unit_gap.as_ptr(),
        MidWord::Current => rmid_period_cur.as_ptr(),
    };
    Address::new(at as usize)
}

/// C's InterlockedCompareExchange64(word, 0, 0): the word, read with a full barrier.
pub fn mid_load(word: MidWord) -> i64 {
    mid_word(word).compare_exchange_u64(0, 0) as i64
}

/// C's InterlockedExchange64(word, value).
pub fn mid_store(word: MidWord, value: i64) {
    let _ = mid_word(word).exchange_u64(value as u64);
}
