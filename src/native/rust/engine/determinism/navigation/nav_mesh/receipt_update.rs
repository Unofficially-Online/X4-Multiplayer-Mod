//! Main-thread receipt and hot-join catch-up. Each known term is stored once in ascending order.
use x4::Row;

use super::types::{ASYNC, JOIN_WINDOW, SYNC};
use super::{c_api as c, model_read};

/// Locate the first copy if several identical terms were sent.
pub fn find(terms: &[u64], term: u64) -> Option<usize> {
    let at = terms.partition_point(|&value| value < term);
    (terms.get(at) == Some(&term)).then_some(at)
}

/// Allocation failure leaves all existing terms intact and silently drops the new one.
pub fn remember(term: u64) {
    let index = c::with_known(|terms| {
        let at = terms.partition_point(|&value| value < term);
        (terms.get(at) != Some(&term)).then_some(at)
    });
    let Some(index) = index else {
        return;
    };
    let count = c::known_count.get();
    if count == c::known_capacity.get() {
        let capacity = if count == 0 { 64 } else { count.wrapping_mul(2) };
        if !c::grow(capacity) {
            return;
        }
    }
    c::insert_term(index, term);
    c::known_count.set(count.wrapping_add(1));
}

/// Release all history at the start of a new session.
pub fn forget() {
    c::forget_terms();
    c::known_count.set(0);
    c::known_capacity.set(0);
    c::skip_count.set(0);
    c::skip_until.set(0);
    c::skipped.set(0);
    c::slots_quiet.set(0);
}

/// Pin every take in this inclusive window to the corresponding join.
fn set_window(from: u64, until: u64) {
    if c::lock_ready() == 0 {
        return;
    }
    c::enter();
    c::win_on.set(1);
    c::win_from.set(from);
    c::win_until.set(until);
    c::leave();
}

/// Installed async mode accepts a save window even before the lock is ready.
pub fn window(tick: u64) -> bool {
    if c::installed.get() == 0 || c::mode.get() != ASYNC {
        return false;
    }
    set_window(tick, tick.wrapping_add(JOIN_WINDOW));
    true
}

/// Only the two modes that gate the cache thread declare a receipt.
pub fn enabled() -> bool {
    c::installed.get() != 0 && matches!(c::mode.get(), SYNC | ASYNC)
}

/// Keep the known history across admissions, replacing just the list this client must skip once.
pub fn adopt(hash: u64, builds: u64, terms: &[u64], until: u64) -> bool {
    if !c::replace_skip(terms) {
        return false;
    }
    c::skip_count.set(terms.len() as u32);
    c::skip_until.set(until);
    c::skipped.set(0);
    for &term in terms {
        remember(term);
    }
    c::receipt.set(hash);
    c::receipt_builds.set(builds);
    if c::mode.get() == ASYNC {
        set_window(0, until);
    }
    true
}

/// The asynchronous receipt includes the model signature. Keep a truncated prefix on refusal.
pub fn frame(out: &mut [u8]) -> i32 {
    if !enabled() {
        return 0;
    }
    let mut row = Row::begin(out);
    if c::mode.get() == ASYNC {
        row.append_text("NMESH_A1:").append_hex_digits(model_read::hash(), 8).append_text(":");
    } else {
        row.append_text("NMESH_1:");
    }
    row.append_u64(c::receipt_builds.get()).append_text(":").append_hex64(c::receipt.get());
    row.end()
}

/// The object at `object` is there, and in no sector one PC decides for: its builds are that PC's own.
pub fn exists(object: usize) -> i32 {
    i32::from(object != 0 && !crate::perf::sector_owner::object_left_out(object))
}

/// Identity and existence as at the take: a dead object leaves X4's map, and the created identities, later on one PC
/// than on another. Then remember even a term skipped during catch-up.
fn build_term(index: u32, tick: u64) -> Option<u64> {
    let class = u32::from(c::join_class(index));
    let key = c::join_key(index);
    if class == super::types::KEY_NONE {
        c::unkeyed.set(c::unkeyed.get().wrapping_add(1));
    }
    // One PC's own at the take (`exists`) or by now, in the same step on every PC.
    if c::join_here(index) == 0 || c::join_owned(index) != 0 {
        c::gone.set(c::gone.get().wrapping_add(1));
        return None;
    }
    if c::exists_now(c::join_id(index)) == 0 {
        // Ended while its mesh was made, and this PC's map let it go already: it folds.
        c::ended.set(c::ended.get().wrapping_add(1));
    }
    let hash = model_read::fold(0xcbf29ce484222325, key);
    let hash = model_read::fold(hash, u64::from(class));
    let term = model_read::fold(hash, u64::from(c::join_kind(index)));
    remember(term);
    if tick <= c::skip_until.get() && c::skip_once(term) {
        c::skipped.set(c::skipped.get().wrapping_add(1));
        return None;
    }
    Some(term)
}

/// A wrapping sum makes the receipt independent of the worker's completion order.
pub fn include_builds(tick: u64) {
    if c::join_count.get() == 0 {
        return;
    }
    let mut sum = 0u64;
    let mut count = 0u64;
    let mut index = 0;
    while index < c::join_count.get() {
        if let Some(term) = build_term(index, tick) {
            sum = sum.wrapping_add(term);
            count += 1;
        }
        index += 1;
    }
    if count != 0 {
        let hash = model_read::fold(c::receipt.get(), tick);
        c::receipt.set(model_read::fold(model_read::fold(hash, count), sum));
        c::receipt_builds.set(c::receipt_builds.get().wrapping_add(count));
    }
}
