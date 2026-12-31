//! Test-only LuaJIT 2.1 sampling profiler around `UIController::Move` (`X4MP_MAP_PROFILE`, OFF when unset).
//!
//! Starts `lua51_64.dll!luaJIT_profile_start` once at 1 ms line resolution (`"li1"`) on X4's live UI Lua
//! state (avoiding per-step profiler thread creation) and gates sample recording via a relaxed window around
//! `UIController::Move`. Client-local diagnostic only: never alters simulation state, RNG, or draw order.
//!
//! Switches (both unset by default):
//! - `X4MP_MAP_PROFILE=1`: record samples only while a fullscreen menu (such as the Map) is open.
//! - `X4MP_MAP_PROFILE=2`: record samples on every `UIController::Move`, split into `open` vs `closed`.
//! - `X4MP_MAP_PROFILE_FILE=<path>`: write `<path>.00`, `.01`, ... every 500 sampled moves and on stop.
mod report;
mod table;

use core::ffi::{CStr, c_char, c_int, c_void};
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::c::lua_State;
use x4::{Address, Cell, Row, guard, lua, os};

use super::switches;
use crate::presentation::ui::replay::ui_replay::step_driver;
use crate::presentation::ui::ui_frames;
use report::Summary;
use table::{BUCKET_CLOSED, BUCKET_OPEN, TEXT_LEN};

/// LuaJIT profiler callback ABI (`luaJIT_profile_callback`).
type Callback = extern "C" fn(*mut c_void, *mut c_void, c_int, c_int);
/// `luaJIT_profile_start(L, mode, cb, data)`.
type StartFn = extern "C" fn(*mut c_void, *const c_char, Callback, *mut c_void);
/// `luaJIT_profile_stop(L)`.
type StopFn = extern "C" fn(*mut c_void);
/// `luaJIT_profile_dumpstack(L, fmt, depth, len) -> const char *`.
type DumpFn = extern "C" fn(*mut c_void, *const c_char, c_int, *mut usize) -> *const c_char;

/// Resolved `lua51_64.dll` profiler exports.
#[derive(Clone, Copy)]
struct Api {
    /// `luaJIT_profile_start`.
    start: StartFn,
    /// `luaJIT_profile_stop`.
    stop: StopFn,
    /// `luaJIT_profile_dumpstack`.
    dump: DumpFn,
}

/// Unread switch sentinel.
const UNREAD: u32 = u32::MAX;
/// Mode `1`: sample only while a fullscreen menu / Map is open.
const OPEN_ONLY: u32 = 1;
/// Mode `2`: sample every `UIController::Move` (`open` and `closed` buckets).
const ALL_MOVES: u32 = 2;
/// Stack frames dumped per sample, the running function first.
const DEPTH: c_int = 6;
/// One frame is `func@file:line`; `Z` last cuts the separator behind the last frame (`Z` first cuts that whole frame).
const FRAME: &CStr = c"f@lZ;";
/// LuaJIT's tick, asked for as `i1`.
const TICK_NS: u64 = 1_000_000;

/// Parsed `X4MP_MAP_PROFILE` switch (`0` off, `1` open-only, `2` all moves).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Resolved LuaJIT profiler API (`None` until first arm).
static API: Cell<Option<Api>> = Cell::new(None);
/// `lua_State *` currently being profiled (`0` when stopped).
static PROFILED_STATE: AtomicUsize = AtomicUsize::new(0);
/// Active recording bucket (`0` outside `UIController::Move`, `1` open, `2` closed).
static ACTIVE_BUCKET: AtomicU32 = AtomicU32::new(0);
/// Thread ID currently inside `UIController::Move` (`0` when outside).
static MOVER_TID: AtomicU32 = AtomicU32::new(0);
/// Profiled moves while a fullscreen menu was open.
static OPEN_MOVES: AtomicU64 = AtomicU64::new(0);
/// Cumulative `UIController::Move` nanoseconds while open.
static OPEN_NS: AtomicU64 = AtomicU64::new(0);
/// Profiled moves while no fullscreen menu was open.
static CLOSED_MOVES: AtomicU64 = AtomicU64::new(0);
/// Cumulative `UIController::Move` nanoseconds while closed.
static CLOSED_NS: AtomicU64 = AtomicU64::new(0);
/// Start timestamp of the active profiled `UIController::Move` window (`0` outside).
static ENTER_NS: AtomicU64 = AtomicU64::new(0);
/// No sample has come in the open window yet.
static FRESH: AtomicBool = AtomicBool::new(false);
/// Count of `luaJIT_profile_start` activations.
static STARTS: AtomicU64 = AtomicU64::new(0);

/// Parse `X4MP_MAP_PROFILE` (`1` or `2`; unset or anything else is `0`).
fn parse(length: u32, first: u8) -> u32 {
    match (length, first) {
        (1, b'1') => OPEN_ONLY,
        (1, b'2') => ALL_MOVES,
        _ => 0,
    }
}

/// Active mode, read once from the environment.
fn mode() -> u32 {
    let known = MODE.load(Acquire);
    if known != UNREAD {
        return known;
    }
    let mut text = [0u8; 4];
    let read = parse(switches::setting(c"X4MP_MAP_PROFILE", &mut text), text[0]);
    MODE.store(read, Release);
    read
}

/// True when `X4MP_MAP_PROFILE` is enabled (`1` or `2`).
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// Resolve all three LuaJIT profiler exports from `lua51_64.dll`.
fn resolve_api() -> Option<Api> {
    if let Some(api) = API.get() {
        return Some(api);
    }
    let api = Api {
        start: lua::export(c"luaJIT_profile_start")?.as_c_fn::<StartFn>()?,
        stop: lua::export(c"luaJIT_profile_stop")?.as_c_fn::<StopFn>()?,
        dump: lua::export(c"luaJIT_profile_dumpstack")?.as_c_fn::<DumpFn>()?,
    };
    API.set(Some(api));
    Some(api)
}

/// Snapshot current summary counters for `report`.
fn summary() -> Summary {
    Summary {
        mode: mode(),
        open_moves: OPEN_MOVES.load(Relaxed),
        open_ns: OPEN_NS.load(Relaxed),
        closed_moves: CLOSED_MOVES.load(Relaxed),
        closed_ns: CLOSED_NS.load(Relaxed),
    }
}

/// How many of `samples` belong to the window. LuaJIT hands over every tick since its last callback, and no callback comes
/// while no Lua runs: the first one in a window also carries the whole time before it (the world's step, the drawing).
fn inside(samples: u64, fresh: bool, elapsed_ns: u64) -> u64 {
    if fresh { samples.min(elapsed_ns / TICK_NS) } else { samples }
}

/// LuaJIT sampling callback, invoked on the active Lua thread at safe hook checkpoints.
extern "C" fn sample_callback(_data: *mut c_void, state: *mut c_void, samples: c_int, vmstate: c_int) {
    let bucket = ACTIVE_BUCKET.load(Relaxed);
    if bucket == 0 || samples <= 0 || MOVER_TID.load(Relaxed) != os::thread_id() {
        return;
    }
    let elapsed = os::now_ns().saturating_sub(ENTER_NS.load(Relaxed));
    let samples = inside(samples as u64, FRESH.swap(false, Relaxed), elapsed);
    if samples == 0 {
        return;
    }
    let Some(api) = API.get() else {
        return;
    };
    let mut len = 0usize;
    let ptr = (api.dump)(state, FRAME.as_ptr(), DEPTH, &mut len);
    let mut buf = [0u8; TEXT_LEN];
    let take = len.min(TEXT_LEN);
    let read_len = if !ptr.is_null() && take != 0 && Address::new(ptr as usize).read_into(&mut buf[..take]) {
        take
    } else {
        0
    };
    table::record(bucket as u8, vmstate, samples, &buf[..read_len]);
}

/// Ensure the LuaJIT profiler is running on `state`, stopping any previous state first.
fn ensure_started(state: *mut lua_State) -> bool {
    let raw = state as usize;
    if raw == 0 {
        return false;
    }
    if PROFILED_STATE.load(Acquire) == raw {
        return true;
    }
    let Some(api) = resolve_api() else {
        return false;
    };
    let prev = PROFILED_STATE.swap(0, Acquire);
    if prev != 0 {
        (api.stop)(prev as *mut c_void);
    }
    (api.start)(state.cast::<c_void>(), c"li1".as_ptr(), sample_callback, core::ptr::null_mut());
    PROFILED_STATE.store(raw, Release);
    STARTS.fetch_add(1, Relaxed);
    true
}

/// Stop profiling `raw` before Lua closes it (invoked from `step_driver`'s `__gc` sentinel).
pub(crate) fn on_state_close(raw: *mut lua_State) {
    let closing = raw as usize;
    if closing == 0 {
        return;
    }
    if PROFILED_STATE.compare_exchange(closing, 0, Acquire, Relaxed).is_ok() {
        ACTIVE_BUCKET.store(0, Relaxed);
        MOVER_TID.store(0, Relaxed);
        if let Some(api) = API.get() {
            (api.stop)(raw.cast::<c_void>());
        }
        report::write_now(summary());
    }
}

/// Open a LuaJIT profiling window around `UIController::Move` (`outer` pass only); `true` when entered.
pub(crate) fn enter(outer: bool) -> bool {
    let m = mode();
    if m == 0 || !outer {
        return false;
    }
    let open = ui_frames::fullscreen_menu_open();
    if m == OPEN_ONLY && !open {
        return false;
    }
    let Some(state) = step_driver::live_state() else {
        return false;
    };
    if !ensure_started(state) {
        return false;
    }
    let bucket = if open { u32::from(BUCKET_OPEN) } else { u32::from(BUCKET_CLOSED) };
    MOVER_TID.store(os::thread_id(), Relaxed);
    ENTER_NS.store(os::now_ns(), Relaxed);
    FRESH.store(true, Relaxed);
    ACTIVE_BUCKET.store(bucket, Release);
    true
}

/// Close an active LuaJIT profiling window opened by `enter` and account elapsed move time.
pub(crate) fn leave() {
    let bucket = ACTIVE_BUCKET.swap(0, Release);
    MOVER_TID.store(0, Relaxed);
    if bucket == 0 {
        return;
    }
    let elapsed = os::now_ns().saturating_sub(ENTER_NS.load(Relaxed));
    if bucket == u32::from(BUCKET_OPEN) {
        OPEN_MOVES.fetch_add(1, Relaxed);
        OPEN_NS.fetch_add(elapsed, Relaxed);
    } else {
        CLOSED_MOVES.fetch_add(1, Relaxed);
        CLOSED_NS.fetch_add(elapsed, Relaxed);
    }
    report::maybe_flush(summary());
}

/// Wrap `UIController::Move` (`outer` pass only) to sample LuaJIT while active.
pub(crate) fn around<R: Default>(outer: bool, body: impl FnOnce() -> R) -> R {
    if !enter(outer) {
        return body();
    }
    guard::finally(body, leave)
}

/// C's `x4mprof_enter` / `x4mprof_leave` (`ui_replay/calls.h` `uirep_ui_move`).
mod to_c {
    x4::c_api_function! { [] x4mprof enter(outer: i32) -> i32 = i32::from(super::enter(outer != 0)) }
    x4::c_api_function! { [] x4mprof leave() = super::leave() }
}

/// Stop the LuaJIT profiler and flush final samples on gate teardown.
pub(crate) fn restore() -> bool {
    let active = PROFILED_STATE.swap(0, Acquire);
    ACTIVE_BUCKET.store(0, Release);
    MOVER_TID.store(0, Relaxed);
    if active != 0 {
        if let Some(api) = API.get() {
            (api.stop)(active as *mut c_void);
        }
        report::write_now(summary());
    }
    true
}

/// Append compact profiler telemetry fields to the `PERF_ENGINE` status row when requested.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !requested() {
        return;
    }
    let totals = table::bucket_totals();
    row.uint("mp_mode", mode())
        .u64("mp_starts", STARTS.load(Relaxed))
        .u64("mp_open_moves", OPEN_MOVES.load(Relaxed))
        .u64("mp_open_us", OPEN_NS.load(Relaxed) / 1000)
        .u64("mp_open_smp", totals[0].samples)
        .u64("mp_open_i", totals[0].vm[0])
        .u64("mp_open_c", totals[0].vm[2])
        .u64("mp_open_g", totals[0].vm[3])
        .u64("mp_open_n", totals[0].vm[4])
        .u64("mp_closed_moves", CLOSED_MOVES.load(Relaxed))
        .u64("mp_closed_smp", totals[1].samples)
        .u64("mp_unique", table::used())
        .u64("mp_dropped", table::dropped());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset, `0`, and unrecognized values leave the profiler disabled.
    #[test]
    fn switch_parses_only_one_and_two() {
        assert_eq!(parse(0, 0), 0);
        assert_eq!(parse(1, b'0'), 0);
        assert_eq!(parse(1, b'1'), OPEN_ONLY);
        assert_eq!(parse(1, b'2'), ALL_MOVES);
        assert_eq!(parse(1, b'3'), 0);
        assert_eq!(parse(2, b'1'), 0);
    }

    /// The first callback of a window keeps only what fits behind its start; later ones keep everything.
    #[test]
    fn the_time_before_the_window_is_not_counted() {
        assert_eq!(inside(33, true, 20_000), 0);
        assert_eq!(inside(33, true, 2_400_000), 2);
        assert_eq!(inside(3, true, 9_000_000), 3);
        assert_eq!(inside(33, false, 20_000), 33);
    }
}
