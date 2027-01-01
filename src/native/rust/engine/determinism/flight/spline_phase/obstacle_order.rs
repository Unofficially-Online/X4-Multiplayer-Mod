//! Canonicalize a route request's obstacle vector into portable-ID order before SplineCalculator::Run mutates
//! waypoints around each obstacle in sequence.
use x4::crt::{self, CBlock};
use x4::data::{component, spline_request};
use x4::guard::{self, Filter};
use x4::{Address, Ordering};

use crate::determinism::creation::runtime_ids::routes_resolve::was_for_looks;
use crate::perf::sector_owner::way_around;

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

/// A request's list whose end stands before its things without a key (`perf/sector_owner/way_around`).
#[derive(Debug, PartialEq)]
pub struct LeftOut {
    /// Where the list keeps its end,
    at: Address,
    /// and what that was.
    end: usize,
}

impl LeftOut {
    /// X4's calculator is done: they are in the list again, before the one who asked frees it.
    pub fn put_back(&self) {
        self.at.store_plain::<usize>(self.end);
    }
}

/// While sectors have owners: the list of `request`, which is in order, ends before the things without a key. None: nothing
/// is changed.
pub fn leave_out(request: Address) -> Option<LeftOut> {
    if !way_around::looks() {
        return None;
    }
    leave_out_with(request, c_api::identity_key, was_for_looks, way_around::leaves_out)
}

/// `leave_out` with what gives a runtime ID's key and class, whether that is there for the looks alone, and what is told how many
/// of those and how many others there are, and says whether they go.
fn leave_out_with(
    request: Address,
    lookup: impl Fn(u64) -> (u64, u32),
    is_sign: impl Fn(u64) -> bool,
    leaves_out: impl FnOnce(usize, usize) -> bool,
) -> Option<LeftOut> {
    let list = Address::new(request.offset(spline_request::proposed::OBSTACLES).read::<usize>()?);
    let [begin, end, _] = list.read::<[usize; 3]>()?;
    let count = end.checked_sub(begin).filter(|_| begin != 0)? / WORD_BYTES;
    if count > OBSTACLES_MAX {
        return None;
    }
    let (mut signs, mut others, mut nothing) = (0, 0, 0);
    for at in (0..count).rev() {
        let thing = Address::new(begin).offset(at * WORD_BYTES).read::<usize>()?;
        if thing == 0 {
            nothing += 1;
            continue;
        }
        let runtime = Address::new(thing).offset(component::RUNTIME_ID.offset).read::<u64>()?;
        let (key, class) = lookup(runtime);
        if key != 0 && class < KEY_NONE {
            break;
        }
        if is_sign(runtime) { signs += 1 } else { others += 1 }
    }
    if signs + others == 0 || !leaves_out(signs, others) {
        return None;
    }
    let at = list.offset(WORD_BYTES);
    at.store_plain::<usize>(end - (signs + others + nothing) * WORD_BYTES);
    Some(LeftOut { at, end })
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

    /// Row 550: two signs on one PC alone. X4's calculator sees the list of the PC without them, and behind it the list is whole again.
    #[test]
    fn what_has_no_key_is_left_out_while_the_way_is_looked_for() {
        const ID: usize = component::RUNTIME_ID.offset / 8;
        let things: [[u64; ID + 1]; 5] =
            core::array::from_fn(|n| core::array::from_fn(|at| if at == ID { n as u64 + 1 } else { 0 }));
        let place = |n: usize| (&raw const things[n]).expose_provenance();
        let lookup = |runtime: u64| if runtime <= 2 { (runtime, 0) } else { (0, KEY_NONE) };
        let run = |own: &[usize], goes: bool| {
            let begin = own.as_ptr().expose_provenance();
            let mut list = [begin, begin + size_of_val(own), begin + size_of_val(own)];
            let whole = list;
            let list_at = (&raw mut list).expose_provenance();
            let mut request = [0usize; 32];
            request[spline_request::proposed::OBSTACLES / 8] = list_at;
            let request = Address::new((&raw const request).expose_provenance());
            let mut told = None;
            let left = leave_out_with(
                request,
                lookup,
                |own| own != 5,
                |signs, others| {
                    told = Some((signs, others));
                    goes
                },
            );
            let seen = (Address::new(list_at).load_plain::<[usize; 3]>()[1] - begin) / WORD_BYTES;
            if let Some(left) = left {
                left.put_back();
            }
            assert_eq!(Address::new(list_at).load_plain::<[usize; 3]>(), whole);
            (seen, told)
        };
        assert_eq!(run(&[place(0), place(1), place(2), place(3)], true), (2, Some((2, 0))));
        assert_eq!(run(&[place(0), place(1), place(2), 0, place(4)], true), (2, Some((1, 1))));
        assert_eq!(run(&[place(2)], true), (0, Some((1, 0))));
        // the red game: counted, and the list stays whole
        assert_eq!(run(&[place(0), place(1), place(2), place(3)], false), (4, Some((2, 0))));
        assert_eq!(run(&[place(0), place(1)], true), (2, None));
        assert_eq!(run(&[], true), (0, None));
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
