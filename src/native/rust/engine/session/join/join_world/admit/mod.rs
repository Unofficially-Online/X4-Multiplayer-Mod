//! Applying the session's records to the joiner's objects.
use x4::Row;
use x4::c::CVar;

use super::c_api::{self, Tables};
use records::IdRecord;

pub(super) mod created_paths;
pub(super) mod flight_routes;
pub(super) mod highways_navigation;
pub(super) mod records;
pub(super) mod steering_splines;

/// The per-kind limit for diagnostic rows.
pub const WORLD_ROWS: u32 = 2;
/// The join's total limit for diagnostic rows.
pub const ROWS: u32 = 40;

/// Increment a shared admission counter.
fn add(counter: &CVar<u64>) {
    counter.set(counter.get().wrapping_add(1));
}

/// Reserve a row for this kind only if both sample limits permit it.
pub(super) fn begin_row(rows: &mut u32) -> bool {
    if *rows >= WORLD_ROWS || c_api::nrows_c() >= ROWS {
        return false;
    }
    *rows += 1;
    true
}

/// Format and publish a sample under the same limits as the variadic C callers.
fn world_row(rows: &mut u32, write: impl FnOnce(&mut Row<'_>)) {
    if begin_row(rows) {
        write(&mut c_api::admission_row());
        c_api::add_row_c();
    }
}

/// Order the joiner's identities by portable ID alone.
pub fn id_order(a: &IdRecord, b: &IdRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// Compare two unsigned IDs for C's qsort and bsearch.
pub fn u64_order(a: &u64, b: &u64) -> i32 {
    a.cmp(b) as i32
}

/// Find the runtime ID, preserving the C search's choice among equal keys.
pub fn runtime_of(mine: Tables, portable: u64) -> u64 {
    let (mut lo, mut hi) = (0u32, mine.id_count());
    while lo < hi {
        let mid = lo.wrapping_add(hi) / 2;
        match mine.portable(mid).cmp(&portable) {
            core::cmp::Ordering::Equal => return mine.runtime(mid),
            core::cmp::Ordering::Less => lo = mid + 1,
            core::cmp::Ordering::Greater => hi = mid,
        }
    }
    0
}

/// Resolve a navigation reference, distinguishing an absent reference from a missing object.
pub fn nav_runtime(mine: Tables, portable: u64) -> Option<u64> {
    if portable == 0 {
        return Some(0);
    }
    let mut runtime = runtime_of(mine, portable);
    if runtime == 0 {
        // A part of the world was admitted: the reference may lead out of it.
        runtime = c_api::ref_outside_c(portable);
    }
    (runtime != 0).then_some(runtime)
}

// cx-join3
pub(super) mod anit;
pub(super) mod attention;
pub(super) mod views;
// cx-join2
pub(super) mod grav;

// cx-scripts
pub(super) mod world;
