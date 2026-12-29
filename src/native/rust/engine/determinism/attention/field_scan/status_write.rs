//! The FIELD_SCAN status row (C's fsc_status and its three parts).
use core::sync::atomic::Ordering::Relaxed;

use x4::c::c_int;
use x4::{CText, Cell, Row};

use super::c_api;
use super::state::STATE;
use super::types::{Context, fault, mode, odd, why};

/// A counter over every thread's context: the sum, or the highest (C's FSC_SUM / FSC_MAX).
fn contexts_sum(member: impl Fn(&Context) -> &Cell<u64>, highest: bool) -> u64 {
    let mut total = 0u64;
    for context in &STATE.contexts {
        let v = member(context).get();
        total = if highest { if v > total { v } else { total } } else { total.wrapping_add(v) };
    }
    total
}

/// An idle_by / idle_out entry over every context (C's FSC_SUM(idle_by[w]) and FSC_SUM(idle_out[w])).
fn idle_sum(out: bool, reason: u32) -> u64 {
    let mut total = 0u64;
    for context in &STATE.contexts {
        let row = if out { &context.idle_out } else { &context.idle_by };
        total = total.wrapping_add(row.at(reason as usize));
    }
    total
}

/// A volatile LONG64 counter as the row prints it (C's conversion to uint64_t).
fn counter(value: &core::sync::atomic::AtomicI64) -> u64 {
    value.load(Relaxed) as u64
}

/// The fields calls= to grid= (C's fsc_status_calls).
fn calls_write(row: &mut Row<'_>) {
    row.u64("calls", contexts_sum(|c| &c.calls, false));
    row.u64("small", contexts_sum(|c| &c.small, false));
    row.u64("idle", contexts_sum(|c| &c.idle, false));
    row.u64("rejected", contexts_sum(|c| &c.rejected, false));
    row.u64("scans", contexts_sum(|c| &c.scans, false));
    row.u64("skipped", contexts_sum(|c| &c.skipped, false));
    row.u64("handed", contexts_sum(|c| &c.handed, false));
    row.u64("longest", contexts_sum(|c| &c.longest, true));
    row.u64("built", counter(&STATE.built));
    row.key("none");
    row.append_text("class:");
    row.append_u64(counter(&STATE.no_class));
    row.append_text(",negative:");
    row.append_u64(counter(&STATE.no_negative));
    row.append_text(",geometry:");
    row.append_u64(counter(&STATE.no_geometry));
    row.append_text(",field:");
    row.append_u64(counter(&STATE.no_field));
    row.append_text(",many:");
    row.append_u64(counter(&STATE.no_many));
    row.append_text(",full:");
    row.append_u64(counter(&STATE.no_full));
    row.u64("checked", contexts_sum(|c| &c.checked, false));
    row.u64("would_skip", contexts_sum(|c| &c.would_skip, false));
    row.key("grid");
    row.append_text("fills:");
    row.append_u64(counter(&STATE.grids));
    row.append_text(",checked:");
    row.append_u64(contexts_sum(|c| &c.grid_checked, false));
    row.append_text(",would_skip:");
    row.append_u64(contexts_sum(|c| &c.grid_would_skip, false));
}

/// The fields bad= to position_ppm= (C's fsc_status_bad).
fn bad_write(row: &mut Row<'_>) {
    row.key("bad");
    row.append_text("verdict:");
    row.append_u64(counter(&STATE.bad_verdict));
    row.append_text(",chain:");
    row.append_u64(counter(&STATE.bad_chain));
    row.append_text(",counter:");
    row.append_u64(counter(&STATE.bad_counter));
    row.append_text(",frame:");
    row.append_u64(counter(&STATE.bad_frame));
    row.append_text(",position:");
    row.append_u64(counter(&STATE.bad_position));
    row.u64("position_ppm", contexts_sum(|c| &c.position_ppm, true));
}

/// The fields contended= to full_by= (C's fsc_status_contended).
fn contended_write(row: &mut Row<'_>) {
    row.u64("contended", counter(&STATE.contended));
    row.key("odd");
    for (kind, label) in [
        (odd::CONTAINS, "contains:"),
        (odd::SHAPE, ",shape:"),
        (odd::GROUP, ",group:"),
        (odd::PIECE, ",piece:"),
        (odd::OFFSET, ",offset:"),
        (odd::NEAR, ",near:"),
    ] {
        row.append_text(label);
        row.append_hex(STATE.odd[kind].load(Relaxed) as u32);
    }
    row.key("idle_by");
    for (reason, label) in [(why::FIELD, "field:"), (why::FULL, ",full:"), (why::OTHER, ",other:")] {
        row.append_text(label);
        row.append_u64(idle_sum(false, reason));
        row.append_text("/");
        row.append_u64(idle_sum(true, reason));
    }
    row.key("full_by");
    row.append_text("whole:");
    row.append_u64(counter(&STATE.full_whole));
    row.append_text(",numbers:");
    row.append_u64(counter(&STATE.full_numbers));
}

/// The row; its length (C's fsc_status).
pub fn status_write(row: &mut Row<'_>) -> c_int {
    let fault_now = STATE.fault.load(Relaxed);
    let threads = STATE.contexts.iter().filter(|c| c.owner.load(Relaxed) != 0).count() as u32;
    let failures = STATE
        .bad_verdict
        .load(Relaxed)
        .wrapping_add(STATE.bad_chain.load(Relaxed))
        .wrapping_add(STATE.bad_counter.load(Relaxed))
        .wrapping_add(STATE.bad_frame.load(Relaxed))
        .wrapping_add(STATE.bad_position.load(Relaxed)) as u64;
    let mode_now = STATE.mode.get();
    row.text(
        "mode",
        if mode_now == mode::SKIP {
            "skip"
        } else if mode_now == mode::CHECK {
            "check"
        } else {
            "off"
        },
    );
    let name =
        if (0..fault::KINDS).contains(&fault_now) { c_api::fault_name(fault_now) } else { CText::of(c"?") };
    row.ctext("fault", name);
    row.key("fault_at");
    row.append_u64(counter(&STATE.fault_index));
    row.append_text("/");
    row.append_u64(counter(&STATE.fault_count));
    row.u64("failures", failures);
    calls_write(row);
    bad_write(row);
    row.uint("threads", threads);
    contended_write(row);
    row.key("fine");
    row.append_text("fills:");
    row.append_u64(counter(&STATE.fines));
    row.append_text(",boxed:");
    row.append_u64(counter(&STATE.fine_boxed));
    row.append_text(",marked:");
    let marked = if STATE.fines.load(Relaxed) != 0 {
        STATE.fine_marked.load(Relaxed) / STATE.fines.load(Relaxed)
    } else {
        0
    };
    row.append_u64(marked as u64);
    row.append_text(",checked:");
    row.append_u64(contexts_sum(|c| &c.fine_checked, false));
    row.append_text(",would_skip:");
    row.append_u64(contexts_sum(|c| &c.fine_would_skip, false));
    row.u64("flat", counter(&STATE.flats));
    row.end()
}
