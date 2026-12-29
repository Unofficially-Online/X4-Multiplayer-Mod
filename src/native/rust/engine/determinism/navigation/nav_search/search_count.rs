//! The loop's two clock reads come to us: the start resets the thread's count with its budget from the limit,
//! every step counts one. 'steps' answers "no time passed" within the budget and an age past every limit beyond
//! it; 'observe' keeps X4's clock and notes the step at which X4's own comparison gives up.
use x4::float::to_u64_c;
use x4::{Address, Ordering, os};

use crate::determinism::flight::dock_pause;

use super::c_api;
use super::state::{STATE, mode};
use super::types::{BUDGET_MAX, Mode, PAST, STOP_BUDGET, STOP_CLOCK, ThreadSearch, UNLIMITED};
use x4::data::nav_graph;

/// The steps a search of `limit` seconds may take (u64::MAX: no limit; at least 1, at most 1e18).
pub fn budget(limit: f64) -> u64 {
    // C's !(limit > NAVS_UNLIMITED) || !isfinite(limit): NaN, at or below the unlimited mark, or infinite
    if limit.is_nan() || limit <= UNLIMITED || !limit.is_finite() {
        return u64::MAX;
    }
    let b = limit * STATE.rate.get() as f64 + 0.5;
    if b < 1.0 {
        1
    } else if b > 1e18 {
        BUDGET_MAX
    } else {
        to_u64_c(b)
    }
}

/// Raise `at` to `v` when larger (C's compare-exchange loop).
pub fn raise(at: &x4::AtomicI64, v: i64) {
    at.fetch_max(v, Ordering::SeqCst);
}

/// The end of the thread's loop run (at its next start, or the watch's return): its nodes (a stopped run: those
/// taken before the stop) into the sums; one that ended by itself sets the largest such count.
pub fn close() {
    let search = c_api::search.get();
    if search.open == 0 {
        return;
    }
    let nodes = if search.stop != 0 { search.stop_steps } else { search.steps };
    STATE.steps.fetch_add(nodes as i64, Ordering::SeqCst);
    raise(&STATE.max_steps, nodes as i64);
    if search.stop == 0 {
        raise(&STATE.max_free, nodes as i64);
    }
    c_api::search.modify(|t| {
        t.total = t.total.wrapping_add(nodes);
        t.open = 0;
    });
}

/// What the searches have come to, this thread's last one with them: how many, their nodes, those the budget stopped.
pub(crate) fn counts() -> [i64; 3] {
    close();
    [&STATE.searches, &STATE.steps, &STATE.stops].map(|count| count.load(Ordering::SeqCst))
}

/// The loop's start: the thread's count reset with its budget, then X4's counter read into `out`. `frame`: the
/// loop's rbp, whose limit it reads (none: below every limit). In a ship's pause it gives up at once (`dock_pause`).
pub fn start(frame: Address) -> i64 {
    close();
    let limit = if frame.is_null() {
        UNLIMITED - 1.0
    } else {
        frame.offset(nav_graph::SEARCH_LOOP_FRAME_LIMIT).load_plain::<f64>()
    };
    let budget = if dock_pause::search_begins() { 0 } else { budget(limit) };
    c_api::search.modify(|t| {
        t.steps = 0;
        t.stop = 0;
        t.stop_steps = 0;
        t.limit = limit;
        t.budget = budget;
        t.open = 1;
        t.runs = t.runs.wrapping_add(1);
    });
    STATE.searches.fetch_add(1, Ordering::SeqCst);
    os::performance_counter()
}

/// A step from the loop's `start` count: the count X4 then compares (C writes it to the loop's out-parameter).
pub fn step(start: i64) -> i64 {
    let mode = mode();
    let tick_seconds = STATE.tick_seconds.get();
    let mut stopped_now = false;
    let mut timed_out = false;
    let answer = c_api::search.modify(|t: &mut ThreadSearch| {
        t.steps = t.steps.wrapping_add(1);
        let s = t.steps;
        if mode == Mode::STEPS {
            if s > t.budget {
                if t.stop == 0 {
                    t.stop = STOP_BUDGET;
                    t.stop_steps = s - 1;
                    stopped_now = t.budget != 0; // none: a ship's pause (dock_pause), it did not run into the limit
                }
                return start.wrapping_add(PAST);
            }
            return start;
        }
        let now = os::performance_counter();
        if t.limit > UNLIMITED && t.stop == 0 {
            let age = now.wrapping_sub(start) as f64 * tick_seconds; // X4's 0x108f4ca..0x108f4dd
            if age > t.limit {
                t.stop = STOP_CLOCK;
                t.stop_steps = s - 1;
                timed_out = true;
            }
        }
        now
    });
    if stopped_now {
        STATE.stops.fetch_add(1, Ordering::SeqCst);
    }
    if timed_out {
        STATE.timeouts.fetch_add(1, Ordering::SeqCst);
    }
    answer
}
