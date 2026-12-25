//! The message, an event of the mission op (0x48): one set of the sender's ship in one step, in as many parts as it
//! needs.
use super::book::SETS;
use super::fittings::{ROOM, Set};
use crate::players::FACT_FIT;

/// Its first byte (0x40 to 0x47 are the players' property's, places', lost ships', the hull's and the hold's).
const FITTED: u8 = 0x48;
/// Bytes of a part before the set's: kind, which set, which part, how many, the step, the ship's key.
const HEAD: usize = 4 + 4 + 8;
/// The longest part.
const LENGTH: usize = FACT_FIT;
/// Bytes of the set in one part, at most.
const EACH: usize = LENGTH - HEAD;
/// Parts of the fullest set: their number is one byte.
const PARTS: usize = ROOM.div_ceil(EACH);

/// What a message is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Head {
    /// Which set.
    pub(super) which: usize,
    /// The step it is of.
    pub(super) step: u32,
    /// The ship's key.
    pub(super) ship: u64,
}

/// How many parts `set` needs.
pub(super) fn parts(set: &Set) -> usize {
    set.bytes().len().div_ceil(EACH).max(1)
}

/// Hands part `at` of the message that says: the sender's ship had `set`, to `push`. False: it did not take it.
pub(super) fn write(head: &Head, set: &Set, at: usize, push: impl Fn(&[u8]) -> bool) -> bool {
    let mut bytes = [0; LENGTH];
    bytes[..4].copy_from_slice(&[FITTED, head.which as u8, at as u8, parts(set) as u8]);
    bytes[4..8].copy_from_slice(&head.step.to_le_bytes());
    bytes[8..HEAD].copy_from_slice(&head.ship.to_le_bytes());
    let own = set.bytes().chunks(EACH).nth(at).unwrap_or(&[]);
    bytes[HEAD..HEAD + own.len()].copy_from_slice(own);
    push(&bytes[..HEAD + own.len()])
}

/// One part.
#[derive(Clone, Copy)]
struct Part<'a> {
    /// What it is about.
    head: Head,
    /// Which part of how many.
    place: [u8; 2],
    /// Its bytes of the set.
    bytes: &'a [u8],
}

/// The part in `data`; None when it is no such message in its exact shape.
fn part(data: &[u8]) -> Option<Part<'_>> {
    let (&[kind, which, at, parts], rest) = data.split_first_chunk()?;
    let (&step, rest) = rest.split_first_chunk()?;
    let (&ship, bytes) = rest.split_first_chunk()?;
    let (step, ship) = (u32::from_le_bytes(step), u64::from_le_bytes(ship));
    let head = Head { which: usize::from(which), step, ship };
    // every part but the last is full, and only an empty set has an empty one
    let is_last = usize::from(at) + 1 == usize::from(parts);
    let full = bytes.len() == EACH || is_last && (!bytes.is_empty() || parts == 1);
    let whole = kind == FITTED
        && head.which < SETS
        && at < parts
        && usize::from(parts) <= PARTS
        && bytes.len() <= EACH
        && full
        && head.ship != 0;
    Some(Part { head, place: [at, parts], bytes }).filter(|_| whole)
}

/// Whether `data` is one of ours in its exact shape.
pub(super) fn is_whole(data: &[u8]) -> bool {
    part(data).is_some()
}

/// Whether an event of the mission op with this first byte is one of ours.
pub(crate) fn is_ours(data: &[u8]) -> bool {
    data.first() == Some(&FITTED)
}

/// A player's set in the making: its parts come one after the other.
#[derive(Clone, Copy)]
pub(super) struct Making {
    /// What has come of it.
    pub(super) set: Set,
    /// What it is about, and which part is next.
    begun: Option<(Head, u8)>,
}

impl Making {
    /// None has begun.
    pub(super) const fn new() -> Self {
        Self { set: Set::new(), begun: None }
    }

    /// Nothing has come.
    pub(super) fn forget(&mut self) {
        self.begun = None;
    }

    /// One more part: what the set is about when it was the last one. Err: it is no part, or they make no set.
    pub(super) fn take(&mut self, data: &[u8]) -> Result<Option<Head>, ()> {
        let Part { head, place: [at, parts], bytes } = part(data).ok_or(())?;
        if at == 0 {
            self.set.clear();
            self.begun = Some((head, 0));
        }
        if self.begun.take() != Some((head, at)) {
            // a part whose first one never came: the next message brings all of them
            return Ok(None);
        }
        self.set.append(bytes).ok_or(())?;
        if at + 1 < parts {
            self.begun = Some((head, at + 1));
            return Ok(None);
        }
        if self.set.is_sound() { Ok(Some(head)) } else { Err(()) }
    }
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;

    use super::super::fittings::Item;
    use super::*;

    /// A set of `count` wares, 7 bytes each.
    fn set(count: u32) -> Set {
        let mut set = Set::new();
        for ware in 0..count {
            set.add(Item::Software(ware)).unwrap();
        }
        set
    }

    /// Part `at` of the message about `set`.
    fn bytes(head: &Head, set: &Set, at: usize) -> ([u8; LENGTH], usize) {
        let last = Cell::new(([0; LENGTH], 0));
        assert!(write(head, set, at, |bytes| {
            let mut whole = [0; LENGTH];
            whole[..bytes.len()].copy_from_slice(bytes);
            last.set((whole, bytes.len()));
            true
        }));
        last.get()
    }

    /// What the tests' messages are about.
    const HEAD_OF_TWO: Head = Head { which: 2, step: 9000, ship: 77 };

    /// Nothing, one part, just more than one, and the most there can be come back whole, with the last part and not
    /// before.
    #[test]
    fn a_set_comes_back() {
        for (count, needed) in [(0, 1), (1, 1), (16, 1), (17, 2), (ROOM as u32 / 7, PARTS)] {
            let (set, mut making) = (set(count), Making::new());
            assert_eq!(parts(&set), needed);
            for at in 0..needed {
                let (part, length) = bytes(&HEAD_OF_TWO, &set, at);
                assert!(is_ours(&part) && is_whole(&part[..length]));
                assert_eq!(making.take(&part[..length]), Ok((at + 1 == needed).then_some(HEAD_OF_TWO)));
            }
            assert_eq!(making.set.bytes(), set.bytes());
        }
        assert!(!write(&HEAD_OF_TWO, &set(1), 0, |_| false));
    }

    /// A part without the one before it, or of another step, makes no set; bytes that are no set and other shapes are
    /// refused.
    #[test]
    fn only_whole_messages_count() {
        let (set, mut making) = (set(21), Making::new());
        let ((first, whole), (last, length)) = (bytes(&HEAD_OF_TWO, &set, 0), bytes(&HEAD_OF_TWO, &set, 1));
        assert_eq!(making.take(&last[..length]), Ok(None));
        let (other, _) = bytes(&Head { step: 9001, ..HEAD_OF_TWO }, &set, 0);
        assert_eq!((making.take(&other[..whole]), making.take(&last[..length])), (Ok(None), Ok(None)));
        let mut wrong = first;
        wrong[HEAD] += 1;
        assert_eq!((making.take(&wrong[..whole]), making.take(&last[..length])), (Ok(None), Err(())));
        for (at, value) in [(0, 0x47), (1, SETS as u8), (2, 2), (3, 0), (3, PARTS as u8 + 1), (3, 3)] {
            let mut wrong = last;
            wrong[at] = value;
            assert!(!is_whole(&wrong[..length]));
        }
        assert!(!is_whole(&first[..whole - 1]) && !is_whole(&first[..HEAD]));
        assert!(!is_whole(&[]) && !is_ours(&[]) && !is_ours(&[0x47]));
    }
}
