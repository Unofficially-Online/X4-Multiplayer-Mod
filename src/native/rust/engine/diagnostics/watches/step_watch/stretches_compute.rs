//! One poll of the watch thread: the main thread's stretch, a hang opened, sampled and closed, the busy notice
//! to the relay (poll.h).
use x4::{Ordering, Row, os};

use super::c_api;
use super::figures_compute::ms;
use super::hang_write;
use super::marks_set;
use super::state::STATE;
use super::teardown_write;
use super::threads_write;
use super::types::{BUSY_AFTER_MS, BUSY_EVERY_MS, BUSY_MAX_MS, Figures, HANGS, PERIOD_MS, SAMPLES};

/// The gate runs a session: active, a step issued, past the boot's adoption.
fn gate_running() -> bool {
    c_api::gate_active() != 0 && c_api::issued() != 0 && !c_api::booting()
}

/// Close the open hang when the gate stopped or a new stretch began; else note its age.
fn open_update(active: bool, since: i64, age: u64) {
    let stretch = &STATE.stretch;
    if stretch.open.get() == 0 {
        return;
    }
    if !active {
        hang_write::close("stopped");
    } else if since != stretch.open_since.get() {
        let ended = if since != 0 { marks_set::name(STATE.marks.at.load(Ordering::SeqCst)) } else { "wait" };
        hang_write::close(ended);
    } else {
        stretch.open_ms.set(age);
    }
}

/// Alive though busy: from 3 s into a stretch, once a second, up to 120 s, the relay holds the slot.
fn busy_tell(since: i64, age: u64, now: i64) {
    let stretch = &STATE.stretch;
    if since != 0
        && (BUSY_AFTER_MS..BUSY_MAX_MS).contains(&age)
        && (stretch.busy_at.get() == 0 || ms(stretch.busy_at.get(), now) >= BUSY_EVERY_MS)
    {
        stretch.busy_at.set(now);
        if c_api::leave_busy_tell(c_api::issued(), age) {
            STATE.counts.busy_sent.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// Before a hang: the base of the + figures and of every thread's look; true when a hang opened now.
fn open_check(since: i64, age: u64) -> bool {
    let stretch = &STATE.stretch;
    let looks = &STATE.looks;
    // The base of the + figures: the last poll that saw the gate's own code or a young stretch.
    if since == 0 || age < u64::from(PERIOD_MS) || stretch.have_base.get() == 0 {
        let mut base = Figures::default();
        c_api::figures_take(&mut base);
        stretch.base.set(base);
        stretch.have_base.set(1);
    }
    // every thread at the stretch's first poll past the period
    if since != 0 && age >= u64::from(PERIOD_MS) && since != looks.base_since.get() {
        looks.base_since.set(since);
        looks.last_set.set(i32::from(c_api::look_last_take()));
        c_api::sorder_hang_base();
    }
    if since == 0 || age < u64::from(STATE.arming.threshold_ms.get()) {
        return false;
    }
    stretch.open.set(1);
    stretch.open_since.set(since);
    stretch.open_tick.set(c_api::issued());
    stretch.open_ms.set(age);
    stretch.open_samples.set(0);
    stretch.open_next.set(1);
    STATE.counts.hangs.fetch_add(1, Ordering::SeqCst);
    if STATE.counts.hangs.load(Ordering::SeqCst) as u64 <= HANGS {
        STATE.counts.logged.fetch_add(1, Ordering::SeqCst);
    } else {
        stretch.open_next.set(0); // counted only
    }
    true
}

/// The open hang's next STEP_HANG line when its age reached the next multiple of the threshold.
fn sample_write(age: u64) {
    let stretch = &STATE.stretch;
    let next = stretch.open_next.get();
    let samples = stretch.open_samples.get();
    if next == 0 || samples >= SAMPLES || age < u64::from(STATE.arming.threshold_ms.get()) * u64::from(next) {
        return;
    }
    let mut figures = Figures::default();
    c_api::figures_take(&mut figures);
    let base = stretch.base.get();
    let tick = stretch.open_tick.get();
    let n = STATE.buffers.line.with_mut(|line| {
        let n = hang_write::text(tick, age, samples + 1, &figures, &base, &mut Row::begin(line));
        hang_write::write(line, n);
        n
    });
    if n > 0 {
        threads_write::sample(tick, samples + 1);
    }
    stretch.open_samples.set(samples + 1);
    stretch.open_next.set(next.wrapping_mul(2));
}

/// One poll of the watch thread (swatch_poll).
pub fn poll() {
    let stretch = &STATE.stretch;
    STATE.counts.polls.fetch_add(1, Ordering::SeqCst);
    teardown_write::poll();
    let active = gate_running();
    // a gate start: the loaded game's modules, its loaders
    if active && stretch.was_active.get() == 0 {
        c_api::modules_take();
        c_api::loaders_find();
    }
    stretch.was_active.set(i32::from(active));
    let since = STATE.marks.since.load(Ordering::SeqCst);
    let now = os::performance_counter();
    let age = if since != 0 { ms(since, now) } else { 0 };
    c_api::relay_wait(active, since, age);
    open_update(active, since, age);
    if !active {
        stretch.have_base.set(0);
        return;
    }
    busy_tell(since, age, now);
    c_api::follow_watched(0, c_api::main_thread());
    c_api::follow_watched(1, c_api::ui_thread());
    c_api::stand(since, age);
    if stretch.open.get() == 0 && !open_check(since, age) {
        return;
    }
    if age as i64 > STATE.counts.longest_ms.load(Ordering::SeqCst) {
        STATE.counts.longest_ms.swap(age as i64, Ordering::SeqCst);
    }
    sample_write(age);
}
