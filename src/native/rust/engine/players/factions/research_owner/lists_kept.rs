//! A list's count and hash kept while the list holds the same wares in the same order (X4MP_V3_PROBE part 2). The
//! hash is made of every ware's ID, a text behind two more pointers each; the wares themselves are one pointer an
//! entry, and a ware keeps its ID as long as it lives. Dropped at arming and at the session's end (a load makes new
//! wares). Frame thread.
use x4::v3_probe::{self, Count};
use x4::{Address, Cell};

use super::types::{HASH_BASIS, LAST_SLOT};

/// The most entries a kept list has; a longer one is read the way before.
const WARES: usize = 4096;
/// The research and the blueprints of every slot.
const LISTS: usize = 2 * LAST_SLOT as usize;

/// One list as last read.
#[derive(Clone, Copy)]
struct Kept {
    /// Its entries' wares, `count` of them.
    wares: [usize; WARES],
    /// Its entries.
    count: usize,
    /// The hash of their IDs.
    hash: u64,
    /// Whether there is one.
    known: bool,
}

/// Slot k's research list at `2 * (k - 1)`, its blueprints behind it.
static KEPT: Cell<[Kept; LISTS]> =
    Cell::new([Kept { wares: [0; WARES], count: 0, hash: HASH_BASIS, known: false }; LISTS]);

/// The place of slot `k`'s list in `kept`; None for a slot there is not.
fn place(kept: &mut [Kept], k: u32, blueprints: bool) -> Option<&mut Kept> {
    kept.get_mut(2 * (k as usize).checked_sub(1)? + usize::from(blueprints))
}

/// The ware of the entry at `at`.
fn ware(at: usize) -> Option<usize> {
    Address::new(at).read::<usize>()
}

/// The count and hash of slot `k`'s list `[begin, end)`, when it holds the wares it held at the last `keep`.
pub(super) fn answer(k: u32, blueprints: bool, begin: usize, end: usize, entry: usize) -> Option<(u32, u64)> {
    answer_of(k, blueprints, (end - begin) / entry, |i| ware(begin + i * entry))
}

/// `answer` for a list of `count` entries whose wares `ware_of` gives.
fn answer_of(
    k: u32,
    blueprints: bool,
    count: usize,
    ware_of: impl Fn(usize) -> Option<usize>,
) -> Option<(u32, u64)> {
    KEPT.with_mut(|all| {
        let kept = place(all, k, blueprints)?;
        if !kept.known || kept.count != count {
            return None;
        }
        let same = kept.wares[..count].iter().enumerate().all(|(i, &w)| ware_of(i) == Some(w));
        same.then_some((count as u32, kept.hash))
    })
}

/// Slot `k`'s list `[begin, end)` was read the way before, with this `hash`.
pub(super) fn keep(k: u32, blueprints: bool, begin: usize, end: usize, entry: usize, hash: u64) {
    v3_probe::count(v3_probe::RESEARCH, Count::Left, 1);
    keep_of(k, blueprints, (end - begin) / entry, |i| ware(begin + i * entry), hash);
}

/// `keep` for a list of `count` entries whose wares `ware_of` gives.
fn keep_of(k: u32, blueprints: bool, count: usize, ware_of: impl Fn(usize) -> Option<usize>, hash: u64) {
    KEPT.with_mut(|all| {
        let Some(kept) = place(all, k, blueprints) else { return };
        kept.count = count;
        kept.known = count <= WARES;
        if !kept.known {
            return;
        }
        for (i, slot) in kept.wares[..count].iter_mut().enumerate() {
            let Some(w) = ware_of(i) else {
                kept.known = false;
                return;
            };
            *slot = w;
        }
        kept.hash = hash;
    });
}

/// Every list is read anew.
pub(super) fn drop_all() {
    KEPT.with_mut(|all| all.iter_mut().for_each(|kept| kept.known = false));
}

#[cfg(test)]
mod tests {
    use super::{WARES, answer_of, drop_all, keep_of};

    /// The kept hash of slot `k`'s list, which holds `wares` now.
    fn asked(k: u32, blueprints: bool, wares: &[usize]) -> Option<(u32, u64)> {
        answer_of(k, blueprints, wares.len(), |i| wares.get(i).copied())
    }

    /// The hash stays while the wares and their order do, for each list alone. One test: the lists are one table.
    #[test]
    fn the_same_wares_keep_the_hash() {
        let wares = [11, 12, 13];
        assert_eq!(asked(8, true, &wares), None);
        keep_of(8, true, 3, |i| wares.get(i).copied(), 99);
        assert_eq!(asked(8, true, &wares), Some((3, 99)));
        assert_eq!((asked(8, false, &wares), asked(7, true, &wares)), (None, None));
        assert_eq!((asked(8, true, &wares[..2]), asked(8, true, &[13, 12, 11])), (None, None));
        assert_eq!(answer_of(8, true, 3, |_| None), None); // unreadable now
        assert_eq!(asked(8, true, &wares), Some((3, 99)));
        drop_all();
        assert_eq!(asked(8, true, &wares), None);
        keep_of(8, true, 3, |i| wares[..2].get(i).copied(), 99); // unreadable when it was to be kept
        assert_eq!(asked(8, true, &wares), None);
        // No slot 0 and none past the last; an empty list is one too; a longer one than kept is never answered.
        for k in [0, 9] {
            keep_of(k, false, 1, |_| Some(1), 5);
            assert_eq!(asked(k, false, &[1]), None);
        }
        keep_of(6, false, 0, |_| None, 5);
        assert_eq!(asked(6, false, &[]), Some((0, 5)));
        keep_of(6, false, WARES + 1, Some, 5);
        assert_eq!(answer_of(6, false, WARES + 1, Some), None);
    }
}
