//! The picture preparation (X4MP_PICTURE): 0 is off, 2 verifies copied camera/HUD values, 1 also runs GameRender
//! during Move. Mode 3 confines GameRender to the path wait; 4 adds our display scopes, the HUD
//! boxes and the event lock (events_lock). The value packet always joins pre-swap (perf/background's source).
//! Client-local: the picture of the prior step's data, never world state.
pub(crate) mod events_lock;
mod geometry;
mod packets;
mod stats;
pub(crate) mod tripwire;
mod verify;
pub mod wait;

use core::sync::atomic::{AtomicU32, Ordering};

use x4::{Cell, os};

use super::rows::PIC_PREP;
use crate::presentation::render::{render_ahead::picture_read, render_rng::early};
use geometry::Sample;
use packets::DATA;

pub(crate) use stats::fields;
pub(crate) use verify::selftest;

/// Unread until the first background phase, including a plan that starts off.
const UNREAD: u32 = u32::MAX;
/// Independent of whether the shared stage itself is enabled.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);

/// PERFROW has exactly three slots. Both placements of the real callback are active.
fn bucket(mode: u32) -> u32 {
    match mode {
        1 | wait::MODE | wait::SCOPED => 1,
        2 => 2,
        _ => 0,
    }
}

/// Written before pool submission and consumed after all helpers have returned.
#[derive(Clone, Copy)]
struct Work {
    /// Claimed output bank, or NONE when only the engine call is available.
    index: usize,
    /// Last published bank, or NONE.
    prior: usize,
    /// Phase at capture, including for the block clock.
    mode: u32,
    /// Wall time of the whole copy, excluding any parallel work.
    copy_ns: u64,
    /// Only ordinal zero runs the real renderer.
    call: Option<early::Call>,
}

/// Immutable between the shared pool's release and the fixed join.
static PENDING: Cell<Option<Work>> = Cell::new(None);
/// One writer on the pool and one reader after the join.
static FINISHED: Cell<Option<early::Done>> = Cell::new(None);

/// The probe's phase plan (background::plan): mode 4 or off, between completed jobs.
pub(crate) fn plan(on: bool) {
    phase(if on { wait::SCOPED } else { 0 });
}

/// No reuse or display across a phase boundary.
pub(crate) fn phase(mode: u32) {
    packets::clear();
    PIC_PREP.mode(bucket(mode));
    MODE.store(mode, Ordering::Release);
}

/// X4MP_PICTURE_WITH_FRAMES: '1' runs the stage although the gate's extra frames are on (native_gate_render_fps);
/// unset or anything else keeps the old refusal (off until proven). Read once.
static WITH_FRAMES: AtomicU32 = AtomicU32::new(UNREAD);

/// The switch, read from the environment on first use.
pub(crate) fn with_frames() -> bool {
    let value = WITH_FRAMES.load(Ordering::Acquire);
    if value != UNREAD {
        return value == 1;
    }
    let mut text = [0; 4];
    let n = super::switches::setting(c"X4MP_PICTURE_WITH_FRAMES", &mut text);
    let on = frames_switch(n, text[0]);
    WITH_FRAMES.store(u32::from(on), Ordering::Release);
    on
}

/// Unset or `'1'` enables `X4MP_PICTURE_WITH_FRAMES` on experimental; `'0'` disables it.
fn frames_switch(length: u32, first: u8) -> bool {
    matches!((length, first), (0, _) | (1, b'1'))
}

/// The picture mode for the status row (0 off, 4 default; the environment not read yet = 0).
pub(super) fn mode_now() -> u32 {
    match MODE.load(Ordering::Acquire) {
        UNREAD => 0,
        mode => mode,
    }
}

/// Parse `X4MP_PICTURE`: unset defaults to mode 4 (`wait::SCOPED`) on experimental; `'0'` disables; `'1'..='4'` selects; invalid fails closed.
pub(super) fn parse_mode(len: u32, first: u8) -> u32 {
    match (len, first) {
        (0, _) => wait::SCOPED,
        (1, b'1') => 1,
        (1, b'2') => 2,
        (1, b'3') => wait::MODE,
        (1, b'4') => wait::SCOPED,
        _ => 0,
    }
}

/// Read the environment once. The probe sets subsequent phases between completed jobs.
fn selected() -> u32 {
    let mode = MODE.load(Ordering::Acquire);
    if mode != UNREAD {
        return mode;
    }
    let mut text = [0; 4];
    let n = super::switches::setting(c"X4MP_PICTURE", &mut text);
    let mode = parse_mode(n, text[0]);
    phase(mode);
    mode
}

/// Take the prior step's camera and local zone. The camera has ordinal zero.
fn copy(source: u64, view: u32) -> Option<(usize, usize, usize)> {
    let (index, prior) = packets::reserve()?;
    let bank = &DATA[index];
    let mut count = 0;
    let capture = picture_read::capture(view, packets::LIMIT, |id, pose| {
        bank.objects.set_at(count, Sample { id, pose });
        count += 1;
    });
    let Some(scene) = capture else {
        packets::release(index, false);
        return None;
    };
    bank.tick.set(source);
    bank.zone.set(scene.zone);
    bank.count.set(count);
    bank.camera.set(scene.camera);
    stats::capture(count, scene.outside);
    Some((index, prior, count))
}

/// A missing local zone should not prevent measuring GameRender in another camera mode.
fn schedule(tick: u64, mode: u32, started: u64) -> Option<usize> {
    let view = picture_read::published_for(with_frames())?;
    let source = tick.checked_sub(1).filter(|&n| n != 0)?;
    let call = if mode == 1 { early::freeze(tick, view) } else { None };
    let (index, prior, count) = match copy(source, view) {
        Some(data) => data,
        None if call.is_some() => {
            stats::MISSED.fetch_add(1, Ordering::Relaxed);
            packets::clear();
            (packets::NONE, packets::NONE, 0)
        }
        None => return None,
    };
    FINISHED.set(None);
    let copy_ns = os::now_ns().saturating_sub(started);
    PENDING.set(Some(Work { index, prior, mode, copy_ns, call }));
    Some(count + 1)
}

/// Background source, called on the simulation thread after the prior step is complete.
pub fn freeze(tick: u64) -> usize {
    let started = os::now_ns();
    let mode = selected();
    if mode != 0 && stats::healthy() {
        if let Some(n) = schedule(tick, mode, started) {
            return n;
        }
        stats::MISSED.fetch_add(1, Ordering::Relaxed);
    }
    PIC_PREP.block_add(bucket(mode), os::now_ns().saturating_sub(started), 1);
    0
}

/// Exactly one stripe owns the engine call. All other stripes operate on copied values.
pub fn run(first: usize, end: usize) {
    if let Some(work) = PENDING.get() {
        if first == 0 && end != 0 {
            FINISHED.set(work.call.and_then(early::run));
        }
        if work.index != packets::NONE {
            packets::prepare(work.index, work.prior, first, end);
        }
    }
}

/// Fixed pre-swap publication. The background clock accounts for worker CPU separately.
pub fn apply(tick: u64, _span: u64, _cpu: u64) {
    let Some(work) = PENDING.get() else { return };
    let started = os::now_ns();
    PENDING.set(None);
    if let Some(done) = FINISHED.get() {
        early::join(done);
        FINISHED.set(None);
    }
    if work.index != packets::NONE {
        publish(work, tick);
    }
    let elapsed = os::now_ns().saturating_sub(started);
    stats::COPY_NS.fetch_add(work.copy_ns, Ordering::Relaxed);
    PIC_PREP.block_add(bucket(work.mode), work.copy_ns.saturating_add(elapsed), 1);
}

/// Publication of the value-only packet is independent of the engine callback.
fn publish(work: Work, tick: u64) {
    let bank = &DATA[work.index];
    let valid = !bank.failed.load(Ordering::Relaxed)
        && bank.tick.get().checked_add(1) == Some(tick)
        && bank.view.get().is_some()
        && (work.mode != 2 || verify::matches(bank));
    if !valid {
        stats::MISMATCH.fetch_add(1, Ordering::Relaxed);
    }
    let publish = valid && stats::healthy() && MODE.load(Ordering::Acquire) == work.mode;
    packets::release(work.index, publish);
    if publish {
        PIC_PREP.add(1, 0);
    } else {
        packets::clear();
    }
}

/// The event lock back (the stage's stop, no job in flight); false: a site stays ours.
pub(crate) fn restore() -> bool {
    events_lock::restore()
}

/// Main-thread consumer, after a present. There is no simulation fence on the draw path.
pub(crate) fn presented() {
    if bucket(MODE.load(Ordering::Acquire)) != 0 && stats::healthy() {
        packets::receive();
    }
}

#[cfg(test)]
mod switch_tests {
    use super::*;

    /// `X4MP_PICTURE` defaults to mode 4 (`wait::SCOPED`) on experimental, disables on `'0'`, accepts `'1'..='4'`, and rejects malformed text.
    #[test]
    fn picture_switch_defaults_off_and_parses_modes() {
        assert_eq!(parse_mode(0, 0), wait::SCOPED);
        assert_eq!(parse_mode(1, b'0'), 0);
        assert_eq!(parse_mode(1, b'1'), 1);
        assert_eq!(parse_mode(1, b'2'), 2);
        assert_eq!(parse_mode(1, b'3'), wait::MODE);
        assert_eq!(parse_mode(1, b'4'), wait::SCOPED);
        assert_eq!(parse_mode(1, b'5'), 0);
        assert_eq!(parse_mode(2, b'4'), 0);
    }
}
