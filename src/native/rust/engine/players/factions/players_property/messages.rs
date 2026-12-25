//! The two messages, as events of the mission op (0x48): what a player's PC decided since its last message, and which
//! settled values a PC had at a step. One shape: kind, 1 when it is the last of its batch, the step, the items.
use super::book::PLAYERS;
use super::items::{Item, Sort, THE_HOST};
use crate::players::FACT_FIT;

/// What a PC decided: changes, from any player's PC. (Far from the missions' own kinds, ui_missions/types.rs, which go
/// up from 1.)
pub(super) const TOLD: u8 = 0x40;
/// The settled values of a common look: the host's of the companies, each player's own of what they carry.
pub(super) const LOOK: u8 = 0x41;
/// Bytes before the items.
const HEAD: usize = 6;
/// Bytes of an item: owner and sort, then the money, or a key and what there is of it: the standing, how many, or the
/// type of a licence.
const ITEM: usize = 9;
/// The bits of an item's first byte below its sort.
const SORT: u32 = 4;
/// Items of a message, at most.
pub(super) const ITEMS: usize = (FACT_FIT - HEAD) / ITEM;
/// The longest message.
pub(super) const LENGTH: usize = HEAD + ITEMS * ITEM;

/// A message in the making, or one that came.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Message {
    /// `TOLD` or `LOOK`.
    pub(super) kind: u8,
    /// The batch ends with it: what the sender did not name, it does not have.
    pub(super) last: bool,
    /// Everything before this step is in it.
    pub(super) step: u32,
    /// The items, `count` of them.
    items: [(Item, i64); ITEMS],
    /// How many.
    count: usize,
}

impl Message {
    /// An empty one.
    pub(super) fn new(kind: u8, step: u32) -> Self {
        Self { kind, last: true, step, items: [(Item::money(THE_HOST), 0); ITEMS], count: 0 }
    }

    /// The items.
    pub(super) fn items(&self) -> &[(Item, i64)] {
        &self.items[..self.count]
    }

    /// `amount` more of `item`; false when there is no room for another one.
    pub(super) fn add(&mut self, item: Item, amount: i64) -> bool {
        if let Some(known) = self.items[..self.count].iter_mut().find(|known| known.0 == item) {
            known.1 = known.1.wrapping_add(amount);
            return true;
        }
        let Some(free) = self.items.get_mut(self.count) else { return false };
        *free = (item, amount);
        self.count += 1;
        true
    }

    /// Whether player `from` may say this: nobody but the player speaks of what they carry, nobody but the host of what the
    /// companies have at a look.
    pub(super) fn is_from(&self, from: u8) -> bool {
        self.items().iter().all(|(item, _)| match item.sort {
            Sort::Ware => item.owner == from,
            Sort::Money | Sort::Standing => self.kind == TOLD || from == THE_HOST,
            Sort::Blueprint | Sort::Licence => self.kind == TOLD,
        })
    }

    /// Its bytes and their number.
    pub(super) fn bytes(&self) -> ([u8; LENGTH], usize) {
        let mut out = [0; LENGTH];
        (out[0], out[1]) = (self.kind, u8::from(self.last));
        out[2..HEAD].copy_from_slice(&self.step.to_le_bytes());
        for ((item, amount), to) in self.items().iter().zip(out[HEAD..].chunks_exact_mut(ITEM)) {
            to[0] = item.owner | (item.sort as u8) << SORT;
            if item.sort == Sort::Money {
                to[1..].copy_from_slice(&amount.to_le_bytes());
                continue;
            }
            let second = if item.sort == Sort::Licence { item.kind } else { *amount as i32 as u32 };
            to[1..5].copy_from_slice(&item.key.to_le_bytes());
            to[5..].copy_from_slice(&second.to_le_bytes());
        }
        (out, HEAD + self.count * ITEM)
    }

    /// The message in `data`; None when it is none in its exact shape.
    pub(super) fn read(data: &[u8]) -> Option<Self> {
        let (head, rest) = data.split_at_checked(HEAD)?;
        let known = matches!(head[0], TOLD | LOOK) && head[1] <= 1;
        if !known || rest.len() % ITEM != 0 || rest.len() / ITEM > ITEMS {
            return None;
        }
        let mut message = Self::new(head[0], u32::from_le_bytes([head[2], head[3], head[4], head[5]]));
        message.last = head[1] == 1;
        for from in rest.chunks_exact(ITEM) {
            message.items[message.count] = read_item(from[0], <[u8; 8]>::try_from(&from[1..]).ok()?)?;
            message.count += 1;
        }
        Some(message)
    }
}

/// The item with first byte `first` and the eight after it, and how much of it.
fn read_item(first: u8, rest: [u8; 8]) -> Option<(Item, i64)> {
    let (owner, sort) = (first & ((1 << SORT) - 1), Sort::of(first >> SORT)?);
    let key = u32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]);
    let second = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]);
    let is_named = sort == Sort::Money || key != 0;
    if !(1..=PLAYERS as u8).contains(&owner) || !is_named || (sort == Sort::Licence && second == 0) {
        return None;
    }
    Some(match sort {
        Sort::Money => (Item::money(owner), i64::from_le_bytes(rest)),
        Sort::Licence => (Item::licence(owner, key, second), 1),
        Sort::Standing => (Item::standing(owner, key), i64::from(second as i32)),
        Sort::Ware => (Item::ware(owner, key), i64::from(second as i32)),
        Sort::Blueprint => (Item::blueprint(owner, key), i64::from(second as i32)),
    })
}

/// Whether an event of the mission op with this first byte is one of ours.
pub(crate) fn is_ours(data: &[u8]) -> bool {
    matches!(data.first(), Some(&(TOLD | LOOK)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every sort comes back as it went, money beyond 32 bits and losses too; the longest message fits.
    #[test]
    fn a_message_comes_back() {
        let mut message = Message::new(TOLD, 70_001);
        message.last = false;
        assert!(message.add(Item::money(2), -5_000_000_000_000));
        assert!(message.add(Item::standing(8, 0xfedc_ba98), -(1 << 30)));
        assert!(message.add(Item::ware(2, 0xfedc_ba98), -3));
        assert!(message.add(Item::blueprint(1, 0xfedc_ba98), 1));
        assert!(message.add(Item::licence(1, 0xfedc_ba98, 17), 1));
        for i in 5..ITEMS {
            assert!(message.add(Item::standing(1, i as u32), i as i64));
        }
        assert!(!message.add(Item::standing(1, 99), 1));
        assert!(message.add(Item::ware(2, 0xfedc_ba98), 5));
        assert_eq!(message.items()[2].1, 2);
        let (bytes, length) = message.bytes();
        assert_eq!(length, LENGTH);
        assert!(length <= FACT_FIT);
        assert_eq!(Message::read(&bytes[..length]), Some(message));
    }

    /// Nothing but the exact shape is read.
    #[test]
    fn a_message_has_one_shape() {
        let mut message = Message::new(LOOK, 200);
        assert!(message.add(Item::standing(1, 7), 3));
        let (bytes, length) = message.bytes();
        assert!(Message::read(&bytes[..length]).is_some());
        assert_eq!(Message::read(&bytes[..length - 1]), None);
        assert_eq!(Message::read(&bytes[..HEAD]).map(|empty| empty.items().len()), Some(0));
        for (at, bad) in [(0, 7), (1, 2), (HEAD, 0x10), (HEAD, 0x19), (HEAD, 0x51)] {
            let mut wrong = bytes;
            wrong[at] = bad;
            assert_eq!(Message::read(&wrong[..length]), None, "byte {at}");
        }
        let mut nobody = bytes;
        nobody[HEAD + 1] = 0;
        assert_eq!(Message::read(&nobody[..length]), None);
        assert_eq!(Message::read(&[]), None);
        assert_eq!(read_item(0x41, [1, 0, 0, 0, 0, 0, 0, 0]), None); // a licence without a type
    }

    /// Who may say what.
    #[test]
    fn everybody_speaks_for_their_own() {
        let says = |kind, item, from| {
            let mut message = Message::new(kind, 1);
            assert!(message.add(item, 1));
            message.is_from(from)
        };
        assert!(says(TOLD, Item::money(1), 2));
        assert!(says(LOOK, Item::money(1), 1) && !says(LOOK, Item::money(1), 2));
        for kind in [TOLD, LOOK] {
            assert!(says(kind, Item::ware(2, 9), 2) && !says(kind, Item::ware(2, 9), 1));
        }
        assert!(says(TOLD, Item::blueprint(1, 9), 2) && !says(LOOK, Item::blueprint(1, 9), 1));
        assert!(says(TOLD, Item::licence(1, 9, 4), 3) && !says(LOOK, Item::licence(1, 9, 4), 1));
    }
}
