//! Canonicalize a route request's obstacle vector into portable-ID order before SplineCalculator::Run mutates
//! waypoints around each obstacle in sequence.
use x4::crt::{self, CBlock};
use x4::data::{component, spline_request};
use x4::guard::{self, Filter};
use x4::{Address, Ordering};

use super::c_api;
use super::state::STATE;
use super::types::{KEY_NONE, OBSTACLES_INSERTION, OBSTACLES_MAX, OBSTACLES_STACK};

/// Bytes of one vector pointer word.
const WORD_BYTES: usize = size_of::<usize>();

/// One obstacle entry in the route vector: portable key, original pointer, original index, and key class.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct ObstacleEntry {
    /// Portable key (saved ID, created ID, or 0 for unmapped/null).
    key: u64,
    /// Original `U::Component *` pointer value in X4's vector.
    pointer: usize,
    /// Original slot index (tie-breaker preserving relative order for unmapped/null and duplicates).
    index: u32,
    /// Key class: saved (0), created (1), or none (2).
    klass: u32,
}
x4::plain_struct!(ObstacleEntry { key, pointer, index, klass });

/// Saved IDs first, then created IDs, then unmapped/null in original relative order (C's scw_obstacle_less).
fn entry_less(a: &ObstacleEntry, b: &ObstacleEntry) -> bool {
    if a.klass != b.klass {
        return a.klass < b.klass;
    }
    if a.klass != KEY_NONE && a.key != b.key {
        return a.key < b.key;
    }
    a.index < b.index
}

/// Three-way comparator for UCRT qsort over `entry_less` (C's scw_obstacle_compare).
fn entry_compare(a: &ObstacleEntry, b: &ObstacleEntry) -> i32 {
    if entry_less(a, b) {
        -1
    } else if entry_less(b, a) {
        1
    } else {
        0
    }
}

/// Sort `entries` in canonical order: insertion sort up to `OBSTACLES_INSERTION`, else UCRT qsort.
fn sort_entries(entries: &mut [ObstacleEntry]) {
    if entries.len() <= OBSTACLES_INSERTION {
        for i in 1..entries.len() {
            let v = entries[i];
            let mut j = i;
            while j > 0 && entry_less(&v, &entries[j - 1]) {
                entries[j] = entries[j - 1];
                j -= 1;
            }
            entries[j] = v;
        }
    } else {
        crt::sort(entries, entry_compare);
    }
}

/// Validate a `{begin, end, cap}` vector header and return `(begin, count)` when sortable (`2..=OBSTACLES_MAX`).
fn validate_head(head: [usize; 3]) -> Option<(Address, usize)> {
    if head[0] == 0
        || head[0] & (WORD_BYTES - 1) != 0
        || head[1] < head[0]
        || head[2] < head[1]
        || (head[1] - head[0]) & (WORD_BYTES - 1) != 0
    {
        return None;
    }
    let count = (head[1] - head[0]) / WORD_BYTES;
    if !(2..=OBSTACLES_MAX).contains(&count) {
        return None;
    }
    Some((Address::new(head[0]), count))
}

/// Read the route request's obstacle vector header `{begin, end, cap}` and validate alignment and count.
fn read_vector_head(request: Address) -> Option<(Address, usize)> {
    if request.is_null() {
        return None;
    }
    let vec = request.offset(spline_request::proposed::OBSTACLES).read::<usize>()?;
    if vec == 0 {
        return None;
    }
    let head = Address::new(vec).read::<[usize; 3]>()?;
    validate_head(head)
}

/// Populate `entries` from `raw`, sort them in place, and report whether any slot moved; `None` if a non-null
/// pointer's runtime ID could not be read.
fn build_and_sort<R, L>(
    raw: &[usize],
    entries: &mut [ObstacleEntry],
    mut read_runtime: R,
    mut lookup: L,
) -> Option<bool>
where
    R: FnMut(usize) -> Option<u64>,
    L: FnMut(u64) -> (u64, u32),
{
    for (i, &ptr) in raw.iter().enumerate() {
        let mut key = 0u64;
        let mut klass = KEY_NONE;
        if ptr != 0 {
            let runtime = read_runtime(ptr)?;
            if runtime != 0 {
                let (k, c) = lookup(runtime);
                if k != 0 && c <= KEY_NONE {
                    key = k;
                    klass = c;
                }
            }
        }
        entries[i] = ObstacleEntry { key, pointer: ptr, index: i as u32, klass };
    }
    sort_entries(entries);
    Some(entries.iter().enumerate().any(|(i, e)| e.index as usize != i))
}

/// Populate `entries` from `raw`, sort them, and write the permuted pointers back to `begin` if changed.
fn sort_slice<F>(begin: Address, raw: &mut [usize], entries: &mut [ObstacleEntry], lookup: F) -> bool
where
    F: FnMut(u64) -> (u64, u32),
{
    if !begin.read_slice(raw) {
        return false;
    }
    let Some(moved) = build_and_sort(
        raw,
        entries,
        |ptr| Address::new(ptr).offset(component::RUNTIME_ID.offset).read::<u64>(),
        lookup,
    ) else {
        return false;
    };
    STATE.obs.sorted.fetch_add(1, Ordering::SeqCst);
    if !moved {
        return false;
    }
    let ok = guard::catch(Filter::Any, || {
        for (i, e) in entries.iter().enumerate() {
            begin.offset(i * WORD_BYTES).store_plain::<usize>(e.pointer);
        }
    })
    .is_ok();
    if ok {
        STATE.obs.reordered.fetch_add(1, Ordering::SeqCst);
    }
    ok
}

/// Canonicalize `*(request + 0x10)` using `lookup` to map runtime IDs to `(key, klass)`.
fn sort_obstacles_with<F>(request: Address, lookup: F) -> bool
where
    F: FnMut(u64) -> (u64, u32),
{
    let Some((begin, count)) = read_vector_head(request) else {
        return false;
    };
    if count <= OBSTACLES_STACK {
        let mut raw = [0usize; OBSTACLES_STACK];
        let mut entries = [ObstacleEntry::default(); OBSTACLES_STACK];
        sort_slice(begin, &mut raw[..count], &mut entries[..count], lookup)
    } else {
        let Some(raw_block) = CBlock::<usize>::allocate(count) else {
            return false;
        };
        let Some(entry_block) = CBlock::<ObstacleEntry>::allocate(count) else {
            raw_block.free();
            return false;
        };
        let reordered = raw_block.with_mut(|raw| {
            entry_block
                .with_mut(|entries| sort_slice(begin, &mut raw[..count], &mut entries[..count], lookup))
        });
        entry_block.free();
        raw_block.free();
        reordered
    }
}

/// Canonicalize `*(request + 0x10)` (`std::vector<U::Component *>`) in place into portable-ID order (C's
/// `scw_sort_obstacles`). Preserves every pointer (and therefore refcount balance); returns true if reordered.
pub fn sort_obstacles(request: Address) -> bool {
    sort_obstacles_with(request, c_api::identity_key)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saved, created, unmapped, null, and duplicate pointers sort canonically without dropping refcounts.
    #[test]
    fn sorts_saved_created_unmapped_null_and_preserves_duplicates() {
        let raw = [0x50, 0, 0x30, 0x10, 0x60, 0x20, 0x40, 0x20];
        let mut entries = [ObstacleEntry::default(); 8];
        let lookup = |runtime: u64| match runtime {
            0x10 => (0x900, 0),
            0x20 => (0x100, 0),
            0x30 => ((1u64 << 63) | 0x50, 1),
            0x40 => ((1u64 << 63) | 0x10, 1),
            _ => (0, KEY_NONE),
        };
        assert_eq!(build_and_sort(&raw, &mut entries, |p| Some(p as u64), lookup), Some(true));
        let ordered = entries.map(|e| e.pointer);
        assert_eq!(ordered, [0x20, 0x20, 0x10, 0x40, 0x30, 0x50, 0, 0x60]);
        // Second pass on already-sorted slice reports moved == false.
        assert_eq!(build_and_sort(&ordered, &mut entries, |p| Some(p as u64), lookup), Some(false));
    }

    /// Invalid vector headers, unreadable component pointers, and null request are rejected safely.
    #[test]
    fn handles_edge_cases_safely() {
        assert!(!sort_obstacles(Address::NULL));
        assert_eq!(validate_head([0, 0, 0]), None);
        assert_eq!(validate_head([0x1001, 0x1011, 0x1011]), None);
        assert_eq!(validate_head([0x1000, 0x1008, 0x1008]), None);
        assert_eq!(validate_head([0x1000, 0x1010, 0x1008]), None);
        assert_eq!(validate_head([0x1000, 0x1010, 0x1010]), Some((Address::new(0x1000), 2)));

        let raw = [0x10, 0x20];
        let mut entries = [ObstacleEntry::default(); 2];
        assert_eq!(
            build_and_sort(&raw, &mut entries, |p| if p == 0x20 { None } else { Some(1) }, |r| (r, 0)),
            None
        );
    }

    /// Slices above the insertion-sort cutoff sort identically through UCRT qsort.
    #[test]
    fn qsort_path_sorts_over_insertion_cutoff() {
        const N: usize = OBSTACLES_INSERTION + 40;
        let mut raw = [0usize; N];
        let mut entries = [ObstacleEntry::default(); N];
        for (i, slot) in raw.iter_mut().enumerate() {
            *slot = (N - i) * 8;
        }
        assert_eq!(build_and_sort(&raw, &mut entries, |p| Some(p as u64), |r| (r, 0)), Some(true));
        for (i, e) in entries.iter().enumerate() {
            assert_eq!(e.pointer, (i + 1) * 8);
        }
        let ordered = entries.map(|e| e.pointer);
        assert_eq!(build_and_sort(&ordered, &mut entries, |p| Some(p as u64), |r| (r, 0)), Some(false));
    }
}
