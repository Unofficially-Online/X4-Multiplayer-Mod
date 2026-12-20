//! Client-local UI pose feed and listener-table guard (`X4MP_OWN_UI`, default `2` serve; `=0` disables).
//! `X4MP_OWN_UI=1` (verify): compares UI Move pose asks on MoveWorker against the prior step's finished copy.
//! `X4MP_OWN_UI=2` (serve, default): answers UI helper pose asks from a published `FRONT` copy (recording `BACK` on
//! MoveWorker and prefetching missed keys before publish) and guards the 7 listener-table routines under the
//! shared event lock while a helper job is in flight. Shares `PlayerController::GetTransform` via `perf/pose_guard`.
mod hook;
mod listeners;
mod x4_needs;

use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Global, Row, gate, os};

use crate::determinism::attention::view_points::c_api::ui_move_depth;
use crate::perf::switches;
use crate::presentation::ui::replay::ui_replay::ui_thread;
use x4_needs::POSE_FLOATS;

/// Unread sentinel before reading `X4MP_OWN_UI` from the environment.
const UNREAD: u32 = u32::MAX;
/// Configured switch value (0 off, 1 verify, 2 serve).
static SWITCH: AtomicU32 = AtomicU32::new(UNREAD);
/// Active mode once armed after tick 0 (0 off, 1 verify, 2 serve).
static MODE: AtomicU32 = AtomicU32::new(0);
/// Armed once after tick 0 (avoids retrying failed installs every tick).
static TRIED: AtomicBool = AtomicBool::new(false);
/// Keys (controller, flag) kept; more are counted as overflow.
const SLOTS: usize = 8;

/// One pose: the ask's time (double bits) and the 16 floats written.
#[derive(Clone, Copy)]
struct Pose {
    /// Step of the UI Move that asked.
    tick: u64,
    /// The ask's time (a double: the entry homes it with an 8-byte store), its bits.
    time: u64,
    /// The answer.
    value: [u32; POSE_FLOATS],
}

/// Two copies per key: `cur` is written during this step's UI Move, `done` is the finished copy.
#[derive(Clone, Copy)]
struct Entry {
    /// Controller; 0 = empty.
    controller: usize,
    /// The fourth argument, kept whole.
    flag: usize,
    /// Written now.
    cur: Option<Pose>,
    /// Finished at the end of an earlier step's UI Move (the newest such).
    done: Option<Pose>,
}

/// An empty slot.
const EMPTY: Entry = Entry { controller: 0, flag: 0, cur: None, done: None };

/// A key the helper asked without a copy in FRONT.
#[derive(Clone, Copy)]
struct Want {
    /// Controller; 0 = empty.
    controller: usize,
    /// The fourth argument.
    flag: usize,
    /// The helper's ask time (double bits).
    time: u64,
}

/// An empty want.
const EMPTY_WANT: Want = Want { controller: 0, flag: 0, time: 0 };
/// Written by the helper during its job, read and cleared by the frame thread at the hand-over (helper idle).
static WANT: Global<[Want; SLOTS]> = Global::new([EMPTY_WANT; SLOTS]);
/// Only the frame thread touches the table (verify mode answers nothing from it).
static TABLE: Global<[Entry; SLOTS]> = Global::new([EMPTY; SLOTS]);
/// Mode 2: written only on the frame thread (`cur` = the newest answer it computed).
static BACK: Global<[Entry; SLOTS]> = Global::new([EMPTY; SLOTS]);
/// Mode 2: written only by `publish` while the helper is idle; read only on the helper.
static FRONT: Global<[Entry; SLOTS]> = Global::new([EMPTY; SLOTS]);

/// Asks made by the UI Move on the frame thread.
const ASKS_UI: usize = 0;
/// Same time as the finished copy and the same pose.
const EQUAL: usize = 1;
/// The time moved since the finished copy, and the pose with it (one step of staleness).
const STALE: usize = 2;
/// Same time, another pose.
const MISMATCH: usize = 3;
/// No finished copy for this key yet.
const MISS: usize = 4;
/// More keys than slots.
const OVERFLOW: usize = 5;
/// Asks outside the UI Move or off the frame thread (passed through).
const ASKS_OTHER: usize = 6;
/// A second ask in one step with the same time as the first.
const SAME_TIME_IN_STEP: usize = 7;
/// The time moved but the pose did not.
const STALE_EQUAL_POSE: usize = 8;
/// Installs refused (wrong build bytes, no page, swap failed).
const REFUSED: usize = 9;
/// Successful installs.
const INSTALLS: usize = 10;
/// Distinct (controller, flag) keys seen.
const KEYS: usize = 11;
/// Nanoseconds inside the hook for UI asks (X4 + compare).
const UI_NS: usize = 12;
/// Sum of the time moves of stale asks, nanoseconds of game time.
const DT_NS_SUM: usize = 13;
/// Number of time moves summed.
const DT_N: usize = 14;
/// Helper asks answered from FRONT with the same time.
const SERVED: usize = 15;
/// Helper asks answered from FRONT whose time differs (the pose is older than asked).
const SERVED_STALE: usize = 16;
/// Helper asks with no FRONT entry (passed to X4 under pose_guard).
const HELPER_MISS: usize = 17;
/// Publications of BACK into FRONT.
const PUBLISHED: usize = 18;
/// Keys the helper asked and FRONT lacked, asked again by the frame thread at the next hand-over.
const PREFETCHED: usize = 19;
/// Number of counters.
const ALL: usize = 20;
/// The counters, cumulative over the run.
static N: [AtomicU64; ALL] = [const { AtomicU64::new(0) }; ALL];
/// Row field names, in counter order.
const NAMES: [&str; ALL] = [
    "oui_asks_ui",
    "oui_equal",
    "oui_stale",
    "oui_mismatch",
    "oui_miss",
    "oui_overflow",
    "oui_asks_other",
    "oui_same_time",
    "oui_stale_equal_pose",
    "oui_refused",
    "oui_installs",
    "oui_keys",
    "oui_ui_ns",
    "oui_dt_ns_sum",
    "oui_dt_n",
    "oui_served",
    "oui_served_stale",
    "oui_helper_miss",
    "oui_published",
    "oui_prefetched",
];

/// Parse `X4MP_OWN_UI`: unset defaults to `0` (off; opt-in `=1` verify, `=2` serve + 7 listener hooks); invalid fails closed.
fn parse_mode(len: u32, first: u8) -> u32 {
    if len == 1 && (b'1'..=b'2').contains(&first) { u32::from(first - b'0') } else { 0 }
}

/// Read `X4MP_OWN_UI` once from the environment.
pub(crate) fn requested_mode() -> u32 {
    let value = SWITCH.load(Acquire);
    if value != UNREAD {
        return value;
    }
    let mut text = [0u8; 4];
    let parsed = parse_mode(switches::setting(c"X4MP_OWN_UI", &mut text), text[0]);
    SWITCH.store(parsed, Release);
    parsed
}

/// True when `X4MP_OWN_UI=1|2` was requested in the environment.
pub(crate) fn requested() -> bool {
    requested_mode() != 0
}

/// Install the shared pose hook (and the 7 listener hooks in mode 2) once tick > 0 (after arm-time pins).
pub(crate) fn ensure_armed() {
    let want = requested_mode();
    if want == 0 || MODE.load(Acquire) == want || TRIED.load(Acquire) {
        return;
    }
    // Every arm-time pin over GetTransform's bytes is checked before the first tick; install only after it.
    if gate::tick() == 0 {
        return;
    }
    TRIED.store(true, Release);
    if want >= 2 {
        listeners::install();
    }
    if hook::install() {
        N[INSTALLS].fetch_add(1, Relaxed);
        MODE.store(want, Release);
    } else {
        N[REFUSED].fetch_add(1, Relaxed);
        MODE.store(0, Release);
    }
}

/// At the run's end: disarm and remove the 7 listener hooks (`pose_guard::restore` restores GetTransform).
pub(crate) fn restore() -> bool {
    MODE.store(0, Release);
    TRIED.store(false, Release);
    listeners::remove()
}

/// Called from `pose_guard::pose_hook` before calling X4: answers UI helper asks from FRONT in mode 2.
/// Returns `true` when answered from FRONT (caller skips X4); `false` to proceed through `pose_guard`.
pub(crate) fn try_serve(controller: usize, out: *mut u32, time: f64, flag: usize) -> bool {
    if MODE.load(Acquire) < 2 || out.is_null() || !ui_thread::on_helper() {
        return false;
    }
    let bits = time.to_bits();
    let hit = (0..SLOTS).map(|i| FRONT.at(i)).find(|e| e.controller == controller && e.flag == flag);
    match hit.and_then(|e| e.cur) {
        Some(pose) => {
            N[if pose.time == bits { SERVED } else { SERVED_STALE }].fetch_add(1, Relaxed);
            let _ = x4::Address::new(out as usize).write(pose.value);
            true
        }
        None => {
            N[HELPER_MISS].fetch_add(1, Relaxed);
            want(controller, flag, bits);
            false
        }
    }
}

/// Timestamp taken before `pose_guard::ask` on MoveWorker when `own_ui` is active (0 otherwise).
pub(crate) fn frame_start() -> u64 {
    if MODE.load(Acquire) != 0 && ui_thread::on_move_thread() { os::now_ns() } else { 0 }
}

/// Called from `pose_guard::pose_hook` after X4 writes `*out`: records BACK and runs verify on MoveWorker.
pub(crate) fn observe_frame(controller: usize, out: *mut u32, time: f64, flag: usize, start: u64) {
    let mode = MODE.load(Acquire);
    if mode == 0 || out.is_null() {
        return;
    }
    if !ui_thread::on_move_thread() {
        if !ui_thread::on_helper() {
            N[ASKS_OTHER].fetch_add(1, Relaxed);
        }
        return;
    }
    let value = read_pose(out);
    let bits = time.to_bits();
    if mode >= 2 {
        record_back(controller, flag, bits, value);
    }
    if ui_move_depth() > 0 {
        verify(controller, flag, bits, value);
        if start != 0 {
            N[UI_NS].fetch_add(os::now_ns().saturating_sub(start), Relaxed);
        }
    } else {
        N[ASKS_OTHER].fetch_add(1, Relaxed);
    }
}

/// Mode 2 on the frame thread: keep the newest answer per key.
fn record_back(controller: usize, flag: usize, time: u64, value: [u32; POSE_FLOATS]) {
    let slot = (0..SLOTS)
        .find(|&i| {
            let e = BACK.at(i);
            e.controller == controller && e.flag == flag
        })
        .or_else(|| (0..SLOTS).find(|&i| BACK.at(i).controller == 0));
    if let Some(i) = slot {
        BACK.set_at(
            i,
            Entry { controller, flag, cur: Some(Pose { tick: gate::tick(), time, value }), done: None },
        );
    }
}

/// A key the helper missed (on the helper; the frame thread reads WANT only while the helper is idle).
fn want(controller: usize, flag: usize, time: u64) {
    let slot = (0..SLOTS)
        .find(|&i| {
            let w = WANT.at(i);
            w.controller == controller && w.flag == flag
        })
        .or_else(|| (0..SLOTS).find(|&i| WANT.at(i).controller == 0));
    if let Some(i) = slot {
        WANT.set_at(i, Want { controller, flag, time });
    }
}

/// The 64 bytes GetTransform writes, aligned as X4's own stack copies.
#[repr(C, align(16))]
struct Out([u32; POSE_FLOATS]);

/// On the frame thread before publishing: ask X4 for every key the helper missed, so FRONT holds it from now on.
fn prefetch() {
    if !hook::installed() {
        return;
    }
    for i in 0..SLOTS {
        let w = WANT.at(i);
        if w.controller == 0 {
            continue;
        }
        WANT.set_at(i, EMPTY_WANT);
        let mut out = Out([0; POSE_FLOATS]);
        hook::call_original(w.controller, out.0.as_mut_ptr(), f64::from_bits(w.time), w.flag);
        record_back(w.controller, w.flag, w.time, out.0);
        N[PREFETCHED].fetch_add(1, Relaxed);
    }
}

/// Called by the UI hand-off on the frame thread right before the helper is woken (the helper is idle).
pub(crate) fn publish() {
    if MODE.load(Acquire) >= 2 {
        prefetch();
        FRONT.store(BACK.load());
        N[PUBLISHED].fetch_add(1, Relaxed);
    }
}

/// The 16 floats X4 wrote.
fn read_pose(out: *mut u32) -> [u32; POSE_FLOATS] {
    x4::Address::new(out as usize).read::<[u32; POSE_FLOATS]>().unwrap_or([0; POSE_FLOATS])
}

/// Compare with the finished copy, then record into this step's copy.
fn verify(controller: usize, flag: usize, time: u64, value: [u32; POSE_FLOATS]) {
    N[ASKS_UI].fetch_add(1, Relaxed);
    let tick = gate::tick();
    let slot = (0..SLOTS).find(|&i| {
        let e = TABLE.at(i);
        e.controller == controller && e.flag == flag
    });
    let slot = match slot.or_else(|| (0..SLOTS).find(|&i| TABLE.at(i).controller == 0)) {
        Some(i) => i,
        None => {
            N[OVERFLOW].fetch_add(1, Relaxed);
            return;
        }
    };
    let mut e = TABLE.at(slot);
    if e.controller == 0 {
        e = Entry { controller, flag, ..EMPTY };
        N[KEYS].fetch_add(1, Relaxed);
    }
    // A new step: this key's copy from an earlier step becomes the finished one.
    if let Some(cur) = e.cur
        && cur.tick != tick
    {
        e.done = Some(cur);
        e.cur = None;
    }
    if let Some(cur) = e.cur
        && cur.time == time
    {
        N[SAME_TIME_IN_STEP].fetch_add(1, Relaxed);
    }
    match e.done {
        None => {
            N[MISS].fetch_add(1, Relaxed);
        }
        Some(done) if done.time == time => {
            N[if done.value == value { EQUAL } else { MISMATCH }].fetch_add(1, Relaxed);
        }
        Some(done) => {
            N[if done.value == value { STALE_EQUAL_POSE } else { STALE }].fetch_add(1, Relaxed);
            let dt = f64::from_bits(time) - f64::from_bits(done.time);
            if dt.is_finite() && dt > 0.0 && dt < 10.0 {
                N[DT_NS_SUM].fetch_add((dt * 1.0e9) as u64, Relaxed);
                N[DT_N].fetch_add(1, Relaxed);
            }
        }
    }
    e.cur = Some(Pose { tick, time, value });
    TABLE.set_at(slot, e);
}

/// Appended to the status row once `X4MP_OWN_UI` is requested (compact: always emits core serve/listener fields, omits zero verify-only fields).
pub(crate) fn fields(row: &mut Row<'_>) {
    let mode = MODE.load(Relaxed);
    row.u64("oui_mode", u64::from(mode));
    row.u64("oui_hooked", u64::from(hook::installed()));
    listeners::fields(row);
    for (idx, (name, n)) in NAMES.iter().zip(N.iter()).enumerate() {
        let value = n.load(Relaxed);
        let always = match mode {
            1 => matches!(idx, ASKS_UI | EQUAL | STALE | MISMATCH | MISS | REFUSED),
            _ => matches!(idx, SERVED | SERVED_STALE | HELPER_MISS | PUBLISHED | PREFETCHED),
        };
        if always || value != 0 {
            row.u64(name, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset defaults to mode 0 (opt-in); '0' disables; '1' and '2' select explicitly; invalid text fails closed.
    #[test]
    fn switch_parses() {
        assert_eq!(parse_mode(0, 0), 0);
        assert_eq!(parse_mode(1, b'0'), 0);
        assert_eq!(parse_mode(1, b'1'), 1);
        assert_eq!(parse_mode(1, b'2'), 2);
        assert_eq!(parse_mode(1, b'3'), 0);
        assert_eq!(parse_mode(2, b'2'), 0);
        assert_ne!(x4_needs::rva(), 0);
    }
}
