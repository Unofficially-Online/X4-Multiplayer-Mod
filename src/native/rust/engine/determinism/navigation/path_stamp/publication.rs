//! The stamps' walk while the pathing pass still runs (X4MP_PIPE_PATH, perf/pipe_path; from own path 4 of 18 Dec).
//! The pass signals its batch layout after its agent sync, and the read bank is still the one the last swap left.
//! So the ordered controller walk can be finished before Move refreshes a controller lazily, and the pass's
//! completion token is not needed for it. In path_release's order: the list and the plain stamps (beside the
//! radar pass), then, the radar joined, X4's refresh for the controllers that post events.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::navigation_controller;
use x4::thread::{Handle, WAIT_SIGNALLED, wait_any};
use x4::{Address, Ordering, Row, image, os};

use super::state::STATE;
use super::{c_api, list_compute, rest_apply, stamps_write, types};

/// Walks finished beside the pass.
static WALKS: AtomicU64 = AtomicU64::new(0);
/// Passes that were over without a layout (X4's inline fallback): the ordinary walk follows.
static OVER: AtomicU64 = AtomicU64::new(0);
/// Time waited for the layout, ns.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// The list and the plain stamps, ns.
static PLAIN_NS: AtomicU64 = AtomicU64::new(0);
/// X4's refresh for the rest, ns.
static REST_NS: AtomicU64 = AtomicU64::new(0);
/// Refused walks (each stops the session).
static FAILED: AtomicU64 = AtomicU64::new(0);

/// What the wait for the layout found.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Layout {
    /// The batches are laid out; the pass still holds its token.
    Ready,
    /// The pass is over and laid out nothing: its token was TAKEN here.
    Over,
    /// Neither came in time, or there is nothing to wait for.
    Failed,
}

/// The counters back to 0 (the arm).
pub(crate) fn reset() {
    for count in [&WALKS, &OVER, &WAIT_NS, &PLAIN_NS, &REST_NS, &FAILED] {
        count.store(0, Relaxed);
    }
}

/// The layout first, the token only when there is no layout (Windows answers the lowest signalled index).
fn layout(lists: Option<Handle>, done: Option<Handle>, ms: u32) -> Layout {
    let (Some(lists), Some(done)) = (lists, done) else { return Layout::Failed };
    match wait_any(&[lists, done], ms) {
        WAIT_SIGNALLED => Layout::Ready,
        answer if answer == WAIT_SIGNALLED + 1 => Layout::Over,
        _ => Layout::Failed,
    }
}

/// Path stamp is on and this step walks (what list_compute::wait asks before it makes the list).
fn walks() -> bool {
    STATE.switches.mode.load(Ordering::Relaxed) == types::MODE_ON
        && c_api::path_det_mask() & c_api::PATH_DET_REFRESH_MASK != 0
        && c_api::path_det_early_every() == 0
}

/// The frame thread, the pass released: its layout, then the list and the plain stamps.
pub(crate) fn plain(manager: Address, done: Option<Handle>, ms: u32) -> Layout {
    let start = os::now_ns();
    let found = if walks() { layout(c_api::ppar_lists_event(), done, ms) } else { Layout::Failed };
    let ready = os::now_ns();
    WAIT_NS.fetch_add(ready.saturating_sub(start), Relaxed);
    match found {
        Layout::Over => {
            OVER.fetch_add(1, Relaxed);
            STATE.counts.inline.bump();
        }
        Layout::Failed => {
            FAILED.fetch_add(1, Relaxed);
        }
        Layout::Ready => {
            let vtable = image::address(navigation_controller::global::VTABLE.rva);
            list_compute::make_list(manager, vtable);
            stamps_write::joined(manager, vtable);
            PLAIN_NS.fetch_add(os::now_ns().saturating_sub(ready), Relaxed);
        }
    }
    found
}

/// After the radar's join: X4's refresh for the rest. False: the plain stamps were not made, or the refresh
/// refused; the whole walk needs a finished pass, so the session stops.
pub(crate) fn rest(manager: Address) -> bool {
    let start = os::now_ns();
    let ok = STATE.step.open.is_set() && rest_apply::frame(manager);
    REST_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    (if ok { &WALKS } else { &FAILED }).fetch_add(1, Relaxed);
    ok
}

/// The read_* fields.
pub(crate) fn status(row: &mut Row<'_>) {
    row.u64("read_early", WALKS.load(Relaxed));
    row.u64("read_over", OVER.load(Relaxed));
    row.u64("read_wait_ns", WAIT_NS.load(Relaxed));
    row.u64("read_plain_ns", PLAIN_NS.load(Relaxed));
    row.u64("read_rest_ns", REST_NS.load(Relaxed));
    row.u64("read_bad", FAILED.load(Relaxed));
}

/// Private events only (the arm runs it): no event is no layout, the layout wins over the token and leaves it,
/// a token alone is taken once.
pub(crate) fn check() -> bool {
    let Some(lists) = x4::thread::event_create(false, false) else { return false };
    let Some(done) = x4::thread::event_create(false, true) else {
        lists.close();
        return false;
    };
    let ok = layout(None, Some(done), 0) == Layout::Failed
        && layout(Some(lists), None, 0) == Layout::Failed
        && lists.set()
        && layout(Some(lists), Some(done), 0) == Layout::Ready
        && layout(Some(lists), Some(done), 0) == Layout::Over
        && layout(Some(lists), Some(done), 0) == Layout::Failed;
    let closed = lists.close();
    done.close() && closed && ok
}
