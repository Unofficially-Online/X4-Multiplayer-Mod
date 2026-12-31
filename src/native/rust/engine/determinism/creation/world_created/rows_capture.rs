//! World capture rows: every live identity present now and never captured becomes a permanent row, the rows
//! sorted by ID; a hot joiner's rows the session's capture already held (C's world_created/capture.h). An ID has one row:
//! what is made anew under an ID that has a row already (a rock of a field, by its place: `live_find::by_place`) takes that
//! row over. With two rows of one ID the sort left them in the order this PC had met them in, and the world's sum was unlike
//! on two PCs whose rows were alike.
use x4::data::component;
use x4::{Address, crt};

use crate::session::world_hash::objects_read::dead_zone;

use crate::perf::sector_owner;

use super::c_api::Finder;
use super::frame_resolve::{fail, present, type_of};
use super::live_find::{By, find_runtime, index_slot};
use super::reads_guard::read_u64;
use super::state::STATE;
use super::types::CaptureItem;

/// The object is a zone X4 has detached already (C's world_detached), or one PC alone may have it, as what was made in a
/// sector that has an owner: not a row of the world all PCs share.
fn has_no_row(object: Address, created: u64) -> bool {
    let kind = read_u64(object).map(|vtable| type_of(vtable as usize));
    let is_detached = kind.is_some_and(|kind| {
        read_u64(object.offset(component::PARENT.offset)).is_some_and(|up| dead_zone(kind, up == 0, created))
    });
    is_detached || sector_owner::has_no_row(object.value(), find_runtime)
}

/// Whether the object `runtime`, made anew under `id`, took over the row `id` has among `rows`, which ascend by saved key. The
/// row keeps its digests: the capture then counts it as changed, as any other.
fn row_taken_over(rows: &mut [CaptureItem], id: u64, runtime: u64) -> bool {
    let Ok(at) = rows.binary_search_by_key(&id, |row| row.saved) else {
        return false;
    };
    rows[at].runtime = runtime;
    true
}

/// Append the uncaptured present identities to `items[*count..capacity]`, but for those whose ID has a row, then sort the
/// rows by saved key unless they already ascend strictly; false when the rows are full (C's created_capture_rows). A detached
/// zone gets no row: no save holds it, so a hot joiner could not know of it.
pub fn capture_rows(finder: &Finder, items: &mut [CaptureItem], count: &mut u32) -> bool {
    let before = *count;
    let capacity = items.len() as u32;
    let ok = STATE.lock.with_exclusive(|| {
        for i in 0..STATE.live_count.get() as usize {
            let live = STATE.live.get().expect("created_live");
            let mut entry = live.at(i);
            if entry.captured != 0 {
                continue;
            }
            let (found, object) = present(finder, entry.runtime);
            if !found || has_no_row(object, entry.created) {
                continue;
            }
            if row_taken_over(&mut items[..before as usize], entry.created, entry.runtime) {
                STATE.rows_again.set(STATE.rows_again.get() + 1);
            } else if *count >= capacity {
                return false;
            } else {
                items[*count as usize] = CaptureItem::row(entry.runtime, entry.created);
                *count += 1;
            }
            entry.captured = 1;
            live.set_at(i, entry);
        }
        true
    });
    if !ok {
        return fail(x4::CText::of(c"capture_rows_full"));
    }
    if *count > before {
        // A list already strictly ascending is what qsort would give, so it is kept; else it is sorted.
        let rows = &mut items[..*count as usize];
        if !rows.windows(2).all(|pair| pair[0].saved < pair[1].saved) {
            crt::sort(rows, |a, b| if a.saved < b.saved { -1 } else { i32::from(a.saved > b.saved) });
        }
    }
    true
}

/// Mark each key's live entry captured and append its row; the count appended, -1 when the rows are full (C's
/// created_take_rows).
pub fn take_rows(keys: &[u64], items: &mut [CaptureItem], count: &mut u32) -> i32 {
    let capacity = items.len() as u32;
    let mut added = 0;
    STATE.lock.with_exclusive(|| {
        for &key in keys {
            let Some(by_id) = STATE.by_id.get() else {
                break;
            };
            if key == 0 {
                continue;
            }
            let position = by_id.at(index_slot(by_id, By::Id, key) as usize);
            if position == 0 {
                continue;
            }
            let live = STATE.live.get().expect("created_live");
            let mut entry = live.at(position as usize - 1);
            if entry.captured != 0 {
                continue;
            }
            if *count >= capacity {
                added = -1;
                break;
            }
            items[*count as usize] = CaptureItem::row(entry.runtime, entry.created);
            *count += 1;
            entry.captured = 1;
            live.set_at(position as usize - 1, entry);
            added += 1;
        }
    });
    added
}

/// `rows_again`: how many objects made anew under an ID took over its row.
pub(crate) fn fields(row: &mut x4::Row<'_>) {
    row.u64("rows_again", STATE.rows_again.get());
}

#[cfg(test)]
mod tests {
    use super::{CaptureItem, row_taken_over};

    /// An object made anew under an ID that has a row takes the row over: no second row of the ID, the digests kept, the other
    /// rows untouched. (Until 30 December it got a second row, and the order of the two was each PC's own.)
    #[test]
    fn what_is_made_anew_takes_its_row_over() {
        let mut rows =
            [CaptureItem::row(11, 0x8000_0000_0000_0001), CaptureItem::row(12, 0xffff_ff9a_0000_0007)];
        rows[1].hash[0] = [5; 32];
        assert!(row_taken_over(&mut rows, 0xffff_ff9a_0000_0007, 40));
        assert_eq!(rows.map(|row| row.runtime), [11, 40]);
        assert_eq!(rows[1].hash[0], [5; 32]);
        assert!(!row_taken_over(&mut rows, 0xffff_ff9a_0000_0008, 41));
        assert!(!row_taken_over(&mut [], 0x8000_0000_0000_0001, 41));
        assert_eq!(rows.map(|row| row.runtime), [11, 40]);
    }

    /// A joiner's row of a gone object (runtime 0) is taken over too: the session has one row for it as well.
    #[test]
    fn a_gone_row_is_taken_over() {
        let mut rows = [CaptureItem::row(0, 0xffff_ff9a_0000_0007)];
        assert!(row_taken_over(&mut rows, 0xffff_ff9a_0000_0007, 40));
        assert_eq!(rows[0].runtime, 40);
    }
}
