//! The frame hook (C's gate_tick_body and gate_tick): one main-thread frame. An inactive gate hands the frame
//! to X4; X4 ending the game stops it first. Then the module checks (two ordered tables, every Nth tick with
//! native_gate_overhead_off), the main thread adopted, the registry / identity / created / snapshot stops,
//! the boot's phases and admissions, stop 2 (not the main thread, loading, no table), stop 3 (a site lost,
//! named), the snapshot's binding, the render-only gap's admission; then the completed step: the dt check
//! (stop 4), the creations, joins and boundaries of the frame just run, the portable capture; the report
//! (NGSTATE, the wire text byte for byte) and its permit: protocols 4 / 5 (or render-only frames until the
//! step is due), or protocol 2 / 3's wait (drift 5, a closed window 6, the relay's timeout 7, the socket 8,
//! NGSTOP 1, a refused permit 56; resent every 100 ms); then the step. Every stop runs X4's frame once.
//! Every module's call and state is C's, through imports; the timing counters stay C's (gate_timing.h).
use x4::c::{CVar, LargeInteger, Opaque, c_char, c_int};
use x4::{Address, CText, Row, image, os};

use super::answers_get::{boot_limit_ms, wire_pair};
use super::checks_tick::{self, Step};
use super::closes_find::close_find;
use super::gates_start::TABLE_LOADING;
use super::sites_swap::boot_next;
use super::steps_run::{self, TickFn};
use super::types::TABLE_RVA;
use super::{c_api, checks_split, pins_turn, stops_finish, terms_check};
use crate::core::net::wire::{PERMIT_MAX, STATE_MAX};
use crate::perf::pipe_events::as_move_worker;

/// The relay's answers (NGGO / NGSTOP) are written into buffers of this size (C's).
pub const ANSWER_BYTES: usize = 128;
/// The report is sent again while waiting when not sent for this long (ms).
const RESEND_MS: u64 = 100;

/// Before the boot: the world identities, the created identities, the snapshot.
const BEFORE_BOOT: &[Step] = &[
    Step::Stop(c_api::world_identity_stop_due_c, 72),
    Step::StopBy(c_api::created_stop_due_c, c_api::created_stop_reason_c),
    Step::Stop(snapshot_stop_due, 74),
];

/// The boot's admissions at its first live frame, in C's order (each refusal counted where C counts it).
const BOOT_ADMIT: &[Step] = &[
    Step::Stop(c_api::ai_sched_release_refused_c, 84),
    // Imports are over: lookups go lock-free.
    Step::Call(c_api::world_identity_seal_c),
    // Later creations get created identities; with native_gate_created_load the load's too, here.
    Step::StopBy(c_api::created_begin_refused_c, c_api::created_stop_reason_c),
    Step::StopBy(c_api::rid_seal_refused_c, c_api::rid_stop_reason_c),
    Step::Stop(gravidar_drain_refused, 83),
    Step::Stop(c_api::ai_sched_admit_refused_c, 84),
    Step::Stop(c_api::boot_hold_admit_refused_c, 86),
    // Gravidar idle after the boot drain: active units back to their constructor times.
    Step::StopBy(c_api::gdl_admit_refused_c, c_api::gdl_stop_reason_c),
    // A job's ship that waits at its shipyard stands on one list on every PC, whoever loaded.
    Step::Call(c_api::join_jobs_once_c),
    // Hot join: a joiner's world gets the session's side table and gate state; ticks count on.
    Step::StopBy(join_admit_refused, c_api::join_stop_reason_c),
];

/// After the frame's creations: its passes joined, its runtime IDs, the camera's sites, the boundaries.
const STEP_JOINS: &[Step] = &[
    // fold the frame's all-ship actor RNG tallies
    Step::Call(c_api::actor_all_frame_c),
    // Mass traffic and region passes: the passes kicked at the end of the frame just run complete here
    // (the gate's frame join, mt_join_frame: X4MP_TRAFFIC_NOWAIT may defer it; loading is 0 here, stop 2).
    Step::StopBy(c_api::mt_join_refused_c, c_api::mt_stop_reason_c),
    // Object nav octrees (native_gate_nav_octree): the frame's builds joined here.
    Step::StopBy(c_api::noct_join_refused_c, c_api::noct_stop_reason_c),
    // Interior nav helpers (native_gate_nav_mesh): the frame's builds joined here, before the runtime IDs.
    Step::StopBy(c_api::nmesh_join_refused_c, c_api::nmesh_stop_reason_c),
    // Runtime IDs: every thread that allocates in the frame has joined.
    Step::StopBy(c_api::rid_frame_refused_c, c_api::rid_stop_reason_c),
    // The simulation camera's sites, at the first join after its stand-in is set.
    Step::StopBy(c_api::rc_join_refused_c, c_api::rc_stop_reason_c),
    // What a mining area asked for in this step is there before a save.
    Step::Call(c_api::areaj_settle_c),
    // Hot join: the join save, side table and package after step T, before its report. Never stops.
    Step::Call(c_api::join_boundary_c),
    // periodic save (native_gate_save_every): never stops
    Step::Call(c_api::psave_boundary_c),
];

/// C's `snapshot_configured && (snapshot_failures || (stats.issued >= join_tick_base() + 4 &&
/// snapshot_enrolled != 12))`.
extern "C" fn snapshot_stop_due() -> i32 {
    i32::from(
        c_api::snapshot_configured_c() != 0
            && (c_api::snapshot_failed_c() != 0 || c_api::snapshot_unenrolled_c() != 0),
    )
}

/// The joiner's admission, with the MoveWorker's thread identity (that thread waits): X4's destructors take a listener
/// or a source out of the lists for that thread alone; on the main thread the dead one stayed and was called.
extern "C" fn join_admit_refused() -> i32 {
    as_move_worker(|| c_api::join_admit_refused_c())
}

/// The Gravidar boot drain refused (gravidar_time_sync only), counted as a time failure.
extern "C" fn gravidar_drain_refused() -> i32 {
    let refused = c_api::gravidar_drain_refused_c() != 0;
    if refused {
        c_api::gravidar_time_failure_c();
    }
    i32::from(refused)
}

/// Microseconds from `begin` to `end` (C's ft_us).
fn us(begin: i64, end: i64) -> u64 {
    c_api::elapsed_us_c(LargeInteger(begin), LargeInteger(end))
}

/// C's `counter += value` on a uint64_t timing counter.
fn add(counter: &CVar<u64>, value: u64) {
    counter.set(counter.get().wrapping_add(value));
}

/// The step admitted: the game time it started from kept, the next step issued.
fn issue() {
    c_api::previous_game_set_c(c_api::stats_game_c());
    c_api::stats_issue_c();
}

/// C's `*(int *)(table + 0x130)`: set while X4 loads a game.
fn table_loading(table: usize) -> bool {
    Address::new(table).offset(TABLE_LOADING).load_plain::<i32>() != 0
}

/// The report into `out`: snprintf's length (cut at the buffer's end, ended by 0).
pub fn report_text(out: &mut [u8]) -> usize {
    let mut row = Row::begin(out);
    report_row(&mut row);
    row.len()
}

/// The report for C (the test program): `capacity` bytes at `out`.
pub fn report_text_c(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    report_row(&mut row);
    c_int::try_from(row.len()).unwrap_or(c_int::MAX)
}

/// NGSTATE|5 (adaptive), |4 (lookahead), |3 (blobs) or |2, as C's snprintf formats.
fn report_row(row: &mut Row) {
    let adaptive = c_api::wire_adaptive_c() != 0;
    let ahead = c_api::wire_lookahead_c();
    let version = c_api::wire_version();
    let protocol = if adaptive {
        "NGSTATE|5|"
    } else if ahead != 0 {
        "NGSTATE|4|"
    } else if version == 3 {
        "NGSTATE|3|"
    } else {
        "NGSTATE|2|"
    };
    row.append_text(protocol).append_ctext(c_api::secret_c());
    row.append_char(b'|').append_uint(c_api::stats_slot_c());
    row.append_char(b'|').append_u64(c_api::stats_completed_c());
    row.append_char(b'|').append_hex64(c_api::stats_game_c().to_bits());
    row.append_char(b'|').append_hex64(c_api::stats_real_c().to_bits());
    row.append_char(b'|').append_ctext(c_api::digest_text_c());
    let blobs = adaptive || ahead != 0 || version == 3;
    if blobs {
        row.append_char(b'|').append_uint(c_api::wire_clients_c());
    }
    if adaptive {
        row.append_char(b'|').append_uint(c_api::adapt_epoch_c());
    } else if ahead != 0 {
        row.append_char(b'|').append_uint(ahead);
    }
    let last = if blobs { c_api::blob_proposal_c() } else { c_api::proposal_c() };
    row.append_char(b'|').append_ctext(last);
}

/// NGGO (the next step's permit) or NGSTOP (this step's stop): "|version|secret|slot|step".
fn answer_row(row: &mut Row, head: &str, step: u64) {
    row.append_text(head).append_uint(c_api::wire_version());
    row.append_char(b'|').append_ctext(c_api::secret_c());
    row.append_char(b'|').append_uint(c_api::stats_slot_c());
    row.append_char(b'|').append_u64(step);
}

/// The relay's answers to this report into `permit` and `stop`; their lengths.
fn answer_texts(permit: &mut [u8; ANSWER_BYTES], stop: &mut [u8; ANSWER_BYTES]) -> (usize, usize) {
    let completed = c_api::stats_completed_c();
    let mut go = Row::begin(permit);
    answer_row(&mut go, "NGGO|", completed.wrapping_add(1));
    let go_length = go.len();
    let mut end = Row::begin(stop);
    answer_row(&mut end, "NGSTOP|", completed);
    (go_length, end.len())
}

/// The answers for C (the test program): two buffers of ANSWER_BYTES.
pub fn answer_texts_c(permit: *mut c_char, stop: *mut c_char) {
    let completed = c_api::stats_completed_c();
    answer_row(&mut Row::begin_c(permit, ANSWER_BYTES), "NGGO|", completed.wrapping_add(1));
    answer_row(&mut Row::begin_c(stop, ANSWER_BYTES), "NGSTOP|", completed);
}

/// C's gate_tick: the step watch marks around the frame hook.
pub fn tick(frame: Opaque, loading: u8) {
    c_api::swatch_gate_c(loading);
    body(frame, loading);
    c_api::swatch_loop_c(loading);
}

/// C's gate_tick_body.
fn body(frame: Opaque, loading: u8) {
    let original: TickFn = c_api::tick_original_c();
    if c_api::stats_active_c() == 0 {
        steps_run::original_once(original, frame, loading);
        return;
    }
    if c_api::leave_due_c() != 0 {
        // X4 ends the game: before anything touches its world
        stops_finish::finish(c_api::leave_stop_reason_c());
        steps_run::original_once(original, frame, loading);
        return;
    }
    let entry = os::performance_counter();
    c_api::chome_tick_c(); // core/cpu_home.h
    // Measurement only (native_gate_overhead_off): the modules' per-tick checks on every Nth tick.
    let stride = u64::from(c_api::gate_check_stride.get());
    let stride_due = stride == 1 || (stride != 0 && c_api::issued().is_multiple_of(stride));
    // Cut 4 (checks_split, X4MP_CHECK_STRIDE): off its turn a step runs only the blocks' working rows.
    let split_full = !stride_due || checks_split::open(c_api::issued());
    let checks_due = stride_due && split_full;
    c_api::gate_check_calls.set(c_api::gate_check_calls.get().wrapping_add(1));
    // Cut 3 (pins_turn): the pins in turns while the checks run, the failure flags every frame.
    let stopped = if checks_due {
        let _pins = pins_turn::Scope::open(c_api::gate_check_calls.get());
        checks_tick::stopped(checks_tick::FIRST) || checks_tick::stopped(checks_tick::SECOND)
    } else {
        stride_due
            && (checks_tick::work_only(checks_tick::FIRST) || checks_tick::work_only(checks_tick::SECOND))
    };
    checks_split::close();
    if stopped {
        steps_run::original_once(original, frame, loading);
        return;
    }
    if !admitted(original, frame, loading, entry) {
        steps_run::original_once(original, frame, loading);
    }
}

/// From the main thread's adoption to the step: false when a stop wants X4's frame run once.
fn admitted(original: TickFn, frame: Opaque, loading: u8, entry: i64) -> bool {
    let thread = os::thread_id();
    if c_api::main_thread.get() == 0 {
        c_api::main_thread.set(thread);
    }
    let table = image::address(TABLE_RVA).load_plain::<usize>();
    if checks_tick::stopped(BEFORE_BOOT) {
        return false;
    }
    if c_api::boot_mode.get() != 0 && c_api::boot_phase.get() < 3 {
        c_api::join_boot_frame_c(); // hot join: the joiner's job engine stays off until its admission
        let boot_timeout = boot_limit_ms();
        if thread != c_api::main_thread.get()
            || os::tick_count64().wrapping_sub(c_api::boot_started_c()) > boot_timeout
        {
            stops_finish::finish(26);
            return false;
        }
        let phase = boot_next(c_api::boot_phase.get(), loading != 0 || (table != 0 && table_loading(table)));
        c_api::boot_phase.set(phase);
        if phase < 3 {
            // Zero the idle Gravidar round-robin cursor before the load pass.
            if c_api::ai_sched_boot_refused_c(phase) != 0 {
                stops_finish::finish(84);
            }
            return false;
        }
        if checks_tick::stopped(BOOT_ADMIT) {
            return false;
        }
    }
    if thread != c_api::main_thread.get() || loading != 0 || table == 0 || table_loading(table) {
        stops_finish::finish(2);
        return false;
    }
    if !terms_check::owned() {
        c_api::unowned_detail_set_c(terms_check::unowned());
        stops_finish::finish(3);
        return false;
    }
    if c_api::snapshot_bind_due_c() != 0 && c_api::snapshot_bind_c() == 0 {
        c_api::snapshot_failure_c();
        stops_finish::finish(74);
        return false;
    }
    let now = os::performance_counter();
    c_api::ft_checks.set(us(entry, now));
    add(&c_api::ft_sum_checks, c_api::ft_checks.get());
    if c_api::rf_gap_c() != 0 {
        return gap_admitted(original, frame, loading);
    }
    c_api::stats_times_read_c();
    if c_api::issued() != 0 && c_api::join_skip_dt_once_c() == 0 {
        // dt * the step's speed (SETA, session/seta.h)
        let error = ((c_api::stats_game_c() - c_api::previous_game_c()) - c_api::gate_step_dt_c()).abs();
        if error > c_api::stats_max_dt_error_c() {
            c_api::stats_max_dt_error_set_c(error);
        }
        let behind = c_api::portable_wire_enabled_c() == 0 && c_api::stats_report_tick_c() != c_api::issued();
        if error > 1e-8 || behind {
            stops_finish::finish(4);
            return false;
        }
    }
    c_api::stats_complete_c();
    completed(original, frame, loading, entry)
}

/// The frame just run was render-only: the step's own work is done, only its admission is left.
fn gap_admitted(original: TickFn, frame: Opaque, loading: u8) -> bool {
    let started = c_api::rf_started_c();
    let mut reason = if c_api::rf_after_frame_c() != 0 {
        c_api::rf_admit_c(original, frame, loading)
    } else {
        c_api::rf_stop_reason_c()
    };
    if reason == started {
        return true;
    }
    if reason == 0 && c_api::rf_close_gap_c() == 0 {
        reason = c_api::rf_stop_reason_c();
    }
    if reason != 0 {
        stops_finish::finish(reason);
        return false;
    }
    issue();
    c_api::rf_step_counted_c();
    steps_run::step(original, frame, loading, c_api::rf_ft_begin_c());
    true
}

/// The frame just run is complete and its MoveWorker joined: its creations, joins, capture, then the report.
fn completed(original: TickFn, frame: Opaque, loading: u8, entry: i64) -> bool {
    let mut mark = os::performance_counter();
    if c_api::created_frame_refused_c() != 0 {
        stops_finish::finish(c_api::created_stop_reason_c());
        return false;
    }
    let now = os::performance_counter();
    c_api::ft_created.set(us(mark, now));
    mark = now;
    if checks_tick::stopped(STEP_JOINS) {
        return false;
    }
    let now = os::performance_counter();
    c_api::ft_join.set(us(mark, now));
    mark = now;
    if c_api::capture_refused_c(frame, loading) != 0 {
        stops_finish::finish(74);
        return false;
    }
    // Wire crypto covers the protocol 3/4 relay path only; the portable transport is refused.
    if c_api::wcg_armed_c() != 0 && c_api::portable_wire_enabled_c() != 0 {
        stops_finish::finish(c_api::wcg_stop_invalid_c());
        return false;
    }
    if c_api::portable_wire_enabled_c() != 0 {
        c_api::portable_transport_tick_c(original, frame, loading);
        return true;
    }
    c_api::pfresh_seal_c(); // the step is over, its report not written yet
    reported(original, frame, loading, entry, mark)
}

/// The report, the frame timing up to it, the permit (or a stop), then the step.
fn reported(original: TickFn, frame: Opaque, loading: u8, entry: i64, mark: i64) -> bool {
    let mut packet = [0u8; STATE_MAX as usize];
    let mut reply = [0u8; PERMIT_MAX as usize];
    let mut length = c_int::try_from(report_text(&mut packet)).unwrap_or(c_int::MAX);
    // gate.wire_crypto: the first frame runs the handshake; every report then carries its signed inputs.
    if c_api::wcg_armed_c() != 0 && fits(length, packet.len()) {
        let reason = c_api::wcg_prepare_c(packet.as_mut_ptr().cast(), &raw mut length, packet.len());
        if reason != 0 {
            stops_finish::finish(reason);
            return false;
        }
    }
    let start = os::tick_count64();
    let begin = os::performance_counter();
    let last_end = c_api::ft_last_end.get();
    if last_end != 0 {
        c_api::ft_outside.set(us(i64::from_ne_bytes(last_end.to_ne_bytes()), begin));
        add(&c_api::ft_sum_outside, c_api::ft_outside.get());
    }
    c_api::ft_pre.set(us(entry, begin));
    add(&c_api::ft_sum_pre, c_api::ft_pre.get());
    c_api::ft_capture.set(us(mark, begin));
    add(&c_api::ft_sum_capture, c_api::ft_capture.get());
    let reads = c_api::read_local_calls.get();
    c_api::ft_reads.set(reads.wrapping_sub(c_api::ft_reads_last.get()));
    c_api::ft_reads_last.set(reads);
    if !fits(length, packet.len()) {
        stops_finish::finish(56);
    } else if c_api::wire_lookahead_c() != 0 || c_api::wire_adaptive_c() != 0 {
        if !ahead_permitted(original, frame, loading, &packet, length, &mut reply, begin) {
            return true;
        }
    } else {
        wait(&packet, length, &mut reply, start);
    }
    steps_run::step(original, frame, loading, begin);
    true
}

/// C's `length >= 0 && (size_t)length < capacity`.
fn fits(length: c_int, capacity: usize) -> bool {
    usize::try_from(length).is_ok_and(|n| n < capacity)
}

/// Protocols 4 and 5: the next permit is often held already. With native_gate_render_fps the time until the
/// step is due fills with render-only frames. False when those frames started (the hook returns at once).
fn ahead_permitted(
    original: TickFn,
    frame: Opaque,
    loading: u8,
    packet: &[u8],
    length: c_int,
    reply: &mut [u8],
    begin: i64,
) -> bool {
    let size = usize::try_from(length).unwrap_or(0);
    let text = packet.as_ptr().cast::<c_char>();
    let (out, capacity) = (reply.as_mut_ptr().cast::<c_char>(), reply.len());
    let mut reason = if c_api::rf_fps_c() != 0 {
        c_api::rf_boundary_c(original, frame, loading, text, size, out, capacity, LargeInteger(begin))
    } else if c_api::wire_adaptive_c() != 0 {
        c_api::adapt_frame_c(text, size, out, capacity)
    } else {
        c_api::lookahead_frame_c(text, size, out, capacity)
    };
    if reason == c_api::rf_started_c() {
        return false;
    }
    if reason == 0 && c_api::portable_native_configured_c() != 0 {
        c_api::portable_native_refuse_c(CText::of(c"nonzero_permit"));
        reason = 56;
    }
    if reason != 0 {
        stops_finish::finish(reason);
    } else {
        issue();
        c_api::rf_step_counted_c();
    }
    true
}

/// Protocols 2 and 3: the report sent (again every 100 ms) until the permit, the stop or a failure.
fn wait(packet: &[u8], length: c_int, reply: &mut [u8], start: u64) {
    let size = usize::try_from(length).unwrap_or(0);
    let receive = c_int::try_from(reply.len() - 1).unwrap_or(c_int::MAX);
    let mut last = 0u64;
    loop {
        let now = os::tick_count64();
        let drift = (c_api::game_now_c() - c_api::stats_game_c()).abs();
        if drift > c_api::stats_wait_game_delta_c() {
            c_api::stats_wait_game_delta_set_c(drift);
        }
        if drift > 0.0 {
            stops_finish::finish(5);
            return;
        }
        if close_find() {
            stops_finish::finish(6);
            return;
        }
        if now.wrapping_sub(start) > u64::from(c_api::timeout_ms.get()) {
            stops_finish::finish(7);
            return;
        }
        if last == 0 || now.wrapping_sub(last) >= RESEND_MS {
            c_api::wire_send_c(packet.as_ptr().cast(), size);
            last = now;
            c_api::stats_wait_c();
        }
        c_api::swatch_wait_c();
        let count = c_api::wire_recv_c(reply.as_mut_ptr().cast(), receive);
        c_api::swatch_waited_c();
        let Ok(got) = usize::try_from(count) else {
            if c_api::receive_failed_c() != 0 {
                stops_finish::finish(8);
                return;
            }
            continue;
        };
        let wcg_stop = c_api::wcg_stop_c();
        if wcg_stop != 0 {
            stops_finish::finish(wcg_stop);
            return;
        }
        reply[got] = 0;
        if reply[..got].contains(&0) {
            continue;
        }
        let mut permit = [0u8; ANSWER_BYTES];
        let mut stop = [0u8; ANSWER_BYTES];
        let (_, stop_length) = answer_texts(&mut permit, &mut stop);
        if reply[..got] == stop[..stop_length.min(ANSWER_BYTES - 1)] {
            stops_finish::finish(1);
            return;
        }
        let answer = reply.as_ptr().cast::<c_char>();
        let accepted = if c_api::wire_version() == 3 {
            c_api::permit_blobs_c(answer, got, permit.as_ptr().cast(), c_api::join_own_c())
        } else {
            c_api::permit_inputs_c(answer, permit.as_ptr().cast())
        };
        if accepted < 0 {
            stops_finish::finish(56);
            return;
        }
        if accepted == 0 {
            continue;
        }
        if c_api::portable_native_configured_c() != 0 && (!wire_pair() || c_api::inputs_nonzero_c() != 0) {
            c_api::portable_native_refuse_c(CText::of(c"nonzero_permit"));
            stops_finish::finish(56);
            return;
        }
        issue();
        return;
    }
}
