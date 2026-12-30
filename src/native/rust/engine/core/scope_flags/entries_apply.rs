//! Only the frame thread counts a scope. Every exit, including an exception, leaves it again.
use x4::{guard, os};

use super::c_api as c;
use super::types::{CACHE, RENDER};

/// Count nested entries even when they reenter the same scope.
fn within(index: usize, call: impl FnOnce() -> u64) -> u64 {
    if c::thread_id() != c::ui_thread() {
        return call();
    }
    c::enter(index);
    c::count_entry(index);
    guard::finally(call, || c::leave(index))
}

/// Forward a camera or render call to the original selected at entry.
pub fn plain(index: usize, args: c::PlainArgs) -> u64 {
    let next = c::original(index).as_c_fn::<c::Plain>();
    if index == RENDER && c::thread_id() == c::ui_thread() && c::depth(RENDER) == 0 {
        let start = os::performance_counter();
        let out = within(index, || args.call(next.expect("scope original")));
        let end = os::performance_counter();
        if end >= start {
            crate::perf::step_breakdown::record_phase_qpc(
                crate::perf::step_breakdown::Phase::Render,
                (end - start) as u64,
            );
        }
        return out;
    }
    within(index, || args.call(next.expect("scope original")))
}

/// BuildCache takes a floating-point argument in the third position. On the frame thread perf/bank_writer sees
/// every entry with its depth: it may take a call below the zones for its jobs, and it runs around the outer pass.
pub fn cache(args: c::CacheArgs) -> u64 {
    let next = c::original(CACHE).as_c_fn::<c::BuildCache>();
    if c::thread_id() != c::ui_thread() {
        return args.call(next.expect("cache original"));
    }
    let depth = i64::from(c::depth(CACHE));
    crate::perf::bank_writer::speeds::before(args.component(), depth);
    if crate::perf::bank_writer::defer(args.component(), depth) {
        return 0;
    }
    let (bank, time) = (args.bank(), args.time());
    within(CACHE, || {
        if depth == 0 {
            let built =
                crate::perf::bank_writer::outer(bank, time, || args.call(next.expect("cache original")));
            crate::perf::bank_writer::chain::built(bank, time);
            crate::presentation::ui::map_specs::lives::built();
            built
        } else {
            args.call(next.expect("cache original"))
        }
    })
}
