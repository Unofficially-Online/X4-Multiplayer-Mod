//! The assembly line: presentation of step N beside the simulation of step N + 1.
//! `line`: the helper, the handing over, the joins; the stations use it (X4MP_PIPE_ANIM). It has no switch of its own.
//! `fences`: the last points a part may still run at.
//! `out`: what the line can save at most, measured by leaving a part out.
mod fences;
pub(crate) mod line;
pub(crate) mod out;

use x4::Row;

/// A part of it is in use.
pub(crate) fn requested() -> bool {
    out::requested() || line::used()
}

/// Frame thread, step `tick` begins.
pub(crate) fn step_begin(tick: u64) {
    out::step_begin(tick);
}

/// X4's entries and calls back.
pub(crate) fn restore() -> bool {
    out::restore() & line::restore()
}

/// The `PERF_ENGINE` row's fields.
pub(crate) fn fields(row: &mut Row<'_>) {
    if out::requested() {
        out::fields(row);
    }
    if line::used() {
        line::fields(row);
    }
}
