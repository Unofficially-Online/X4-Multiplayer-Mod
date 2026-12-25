//! What the players carry. X4 has many ways into an inventory; once a step each player's own list is compared with what it
//! was a step ago, so none is missed and X4's code stays as it is.
use x4::data::player;
use x4::{Address, Cell, Row, image};

use super::book::PLAYERS;
use super::items::Item;
use super::{wares, world};

/// (player, ware, how many, 1: only ask) -> how many there is room for: X4's addition of one ware, with its events.
type Add = extern "C" fn(usize, usize, u32, u8) -> u32;
/// (player, what was taken, what to take, 1: only ask): X4's removal, with its events.
type Remove = extern "C" fn(usize, usize, usize, u8) -> usize;
/// X4's addition for a player.
const ADD: u32 = 0x72_e580;
/// X4's removal.
const REMOVE: u32 = 0x55_91b0;

/// Different wares of one player, at most.
const WARES: usize = 256;
/// Wares an X4 list holds without a buffer of its own.
const INLINE: usize = 2;
/// Bytes of a list's entry: the ware and how many, both mixed with the entry's address.
const ENTRY: usize = 16;
/// A list's capacity.
const CAPACITY: usize = 0x20;
/// The bits of an entry's first word that are mixed into its count.
const MIXED: u32 = 0x7fff_ffff;

/// X4's list of wares with room for its two entries, by words: the entries, the capacity, how many.
type List = [u64; 6];

/// The list with these `count` entries; X4 reads and writes it at its address, so it must not move.
fn list(count: u64) -> List {
    [0, 0, 0, 0, INLINE as u64, count]
}

/// The address X4 gets.
fn address(list: &mut List) -> usize {
    core::ptr::from_mut(list).expose_provenance()
}

/// `count` of `ware` as the entry at `at` holds it: X4 mixes the entry's own address into both words.
fn entry(at: usize, ware: Address, count: u32) -> [u64; 2] {
    let first = ware.value() ^ at;
    [first as u64, u64::from(first as u32 & MIXED ^ count)]
}

/// What the entry `words` at `at` says.
fn read_entry(at: usize, words: [u64; 2]) -> (Address, u32) {
    (Address::new(words[0] as usize ^ at), words[0] as u32 & MIXED ^ words[1] as u32)
}

/// One ware somebody carries, or carried.
#[derive(Clone, Copy)]
struct Held {
    /// The ware.
    ware: Address,
    /// Its key.
    key: u32,
    /// How many, 0: none any more.
    count: u32,
}

/// What a player carried when it was last looked at.
#[derive(Clone, Copy)]
struct Bag {
    /// The player's object, null: not looked at yet.
    player: Address,
    /// A sum over X4's list; 0: compare everything.
    sum: u64,
    /// The wares.
    held: [Held; WARES],
    /// How many entries.
    count: usize,
}

impl Bag {
    /// Nothing known.
    const NEW: Self = Self {
        player: Address::NULL,
        sum: 0,
        held: [Held { ware: Address::NULL, key: 0, count: 0 }; WARES],
        count: 0,
    };

    /// The entry of `ware`, made when there is none; None when it has no name or there is no room.
    fn of(&mut self, ware: Address) -> Option<&mut Held> {
        let known = self.held[..self.count].iter().position(|held| held.ware == ware);
        let at = match known {
            Some(at) => at,
            None => {
                let key = wares::key_of(ware)?;
                if self.count == WARES {
                    self.forget_used_up();
                }
                *self.held.get_mut(self.count)? = Held { ware, key, count: 0 };
                self.count += 1;
                self.count - 1
            }
        };
        Some(&mut self.held[at])
    }

    /// Entries of wares nobody has any more make room.
    fn forget_used_up(&mut self) {
        let mut kept = 0;
        for at in 0..self.count {
            if self.held[at].count != 0 {
                self.held[kept] = self.held[at];
                kept += 1;
            }
        }
        self.count = kept;
    }
}

/// What each player carried, player k's at k - 1. (The frame thread's.)
static BAGS: Cell<[Bag; PLAYERS]> = Cell::new([const { Bag::NEW }; PLAYERS]);
/// Lists that could not be read or had more wares than there is room for (must stay 0).
static UNREAD: Cell<u64> = Cell::new(0);

/// A player's list as X4 has it.
struct Carried {
    /// The wares.
    wares: [(Address, u32); WARES],
    /// How many entries.
    count: usize,
    /// A sum over them, never 0.
    sum: u64,
}

/// What the player at `player` carries, None when it cannot be read.
fn read(player: Address) -> Option<Carried> {
    let mut carried = Carried { wares: [(Address::NULL, 0); WARES], count: 0, sum: 1 };
    let list = player.offset(player::INVENTORY).read::<Address>()?;
    if list.is_null() {
        return Some(carried);
    }
    let [capacity, count] = list.offset(CAPACITY).read::<[usize; 2]>()?;
    let first = if capacity == INLINE { list } else { list.read::<Address>()? };
    for (i, to) in carried.wares.get_mut(..count)?.iter_mut().enumerate() {
        let at = first.offset(i * ENTRY);
        *to = read_entry(at.value(), at.read::<[u64; 2]>()?);
        let mixed = (to.0.value() as u64).rotate_left(20) ^ u64::from(to.1);
        carried.sum = (carried.sum.rotate_left(5) ^ mixed).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    }
    carried.count = count;
    Some(carried)
}

/// Every ware of `bag`'s player that is not as it was, by how many: `tell` gets its key and that.
fn compare(bag: &mut Bag, carried: &Carried, mut tell: impl FnMut(u32, i64)) {
    let now = &carried.wares[..carried.count];
    for &(ware, count) in now {
        let Some(held) = bag.of(ware) else {
            UNREAD.set(UNREAD.get() + 1);
            continue;
        };
        if held.count != count {
            tell(held.key, i64::from(count) - i64::from(held.count));
            held.count = count;
        }
    }
    for held in &mut bag.held[..bag.count] {
        if held.count != 0 && !now.iter().any(|&(ware, _)| ware == held.ware) {
            tell(held.key, -i64::from(held.count));
            held.count = 0;
        }
    }
}

/// Once a step: what has changed for the players in `there` (bit k - 1) since the last one. A player seen for the first
/// time, or with a new body after a death, has what they have.
pub(super) fn changes(there: u8, note: impl Fn(Item, i64)) {
    BAGS.with_mut(|bags| {
        for (player, bag) in (1..).zip(bags) {
            let object = if there >> (player - 1) & 1 == 1 { world::player(player) } else { Address::NULL };
            if object.is_null() {
                bag.player = object;
                continue;
            }
            let Some(carried) = read(object) else {
                UNREAD.set(UNREAD.get() + 1);
                continue;
            };
            let known = bag.player == object;
            if known && bag.sum == carried.sum {
                continue;
            }
            if !known {
                (bag.player, bag.count) = (object, 0);
            }
            bag.sum = carried.sum;
            compare(bag, &carried, |key, more| {
                if known {
                    note(Item::ware(player, key), more);
                }
            });
        }
    });
}

/// What everybody carries, as `changes` last saw it; what somebody has used up is told as none.
pub(super) fn values(value: impl Fn(Item, i64)) {
    BAGS.with_mut(|bags| {
        for (player, bag) in (1..).zip(bags).filter(|(_, bag)| !bag.player.is_null()) {
            for held in &bag.held[..bag.count] {
                value(Item::ware(player, held.key), i64::from(held.count));
            }
        }
    });
}

/// Player `player` carries `by` more of the ware of key `key`, or fewer, through X4's own functions. False when it could
/// not be done in full: the player has used up what should go.
pub(super) fn change(player: u8, key: u32, by: i64) -> bool {
    let object = world::player(player);
    let Some(ware) = wares::with_key(key).filter(|_| !object.is_null()) else { return false };
    let have = || {
        let carried = read(object)?;
        let entry = carried.wares[..carried.count].iter().find(|entry| entry.0 == ware);
        Some(entry.map_or(0, |entry| i64::from(entry.1)))
    };
    let Some(before) = have() else { return false };
    if by > 0 {
        if let Some(add) = image::address(ADD).as_c_fn::<Add>() {
            add(object.value(), ware.value(), by as u32, 0);
        }
    } else if before > 0 {
        take(object, ware, by.unsigned_abs().min(before.unsigned_abs()) as u32);
    }
    let more = have().unwrap_or(before) - before;
    BAGS.with_mut(|bags| {
        let bag = &mut bags[usize::from(player) - 1];
        // what this step's clicks changed is still to be noted: only our own change is known
        if bag.player == object
            && more != 0
            && let Some(held) = bag.of(ware)
        {
            held.count = (i64::from(held.count) + more).max(0) as u32;
            bag.sum = 0;
        }
    });
    more == by
}

/// `count` of `ware` less for the player at `player`.
fn take(player: Address, ware: Address, count: u32) {
    let (mut less, mut taken) = (list(1), list(0));
    let words = entry(address(&mut less), ware, count);
    less[..2].copy_from_slice(&words);
    if let Some(remove) = image::address(REMOVE).as_c_fn::<Remove>() {
        remove(player.value(), address(&mut taken), address(&mut less), 0);
    }
}

/// A new world: nothing is known.
pub(super) fn forget() {
    BAGS.with_mut(|bags| {
        bags.iter_mut().for_each(|bag| (bag.player, bag.count, bag.sum) = (Address::NULL, 0, 0))
    });
    UNREAD.set(0);
}

/// The status row's part: lists that could not be read.
pub(super) fn fields(row: &mut Row<'_>) {
    row.append_text("/").append_u64(UNREAD.get());
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::boxed::Box;
    use std::vec::Vec;

    use super::*;

    /// An object of X4 as far as this module reads it.
    type Object = [u64; 0x400 / 8];

    /// A ware with the ID `id`, up to 15 characters.
    fn ware(id: &str) -> Box<Object> {
        let mut object = Box::new([0; 0x400 / 8]);
        let mut text = [0; 16];
        text[..id.len()].copy_from_slice(id.as_bytes());
        let (first, second) = text.split_at(8);
        object[2] = u64::from_le_bytes(first.try_into().expect("eight"));
        object[3] = u64::from_le_bytes(second.try_into().expect("eight"));
        (object[4], object[5]) = (id.len() as u64, 15);
        object
    }

    /// Where it is.
    fn at<T: ?Sized>(object: &mut T) -> Address {
        Address::new(core::ptr::from_mut(object).expose_provenance())
    }

    /// `player` carries `wares`; the list X4 would have, which must stay alive and where it is.
    fn carry(player: &mut Object, wares: &[(Address, u32)]) -> (Box<List>, Vec<u64>) {
        let mut words: Vec<u64> = std::vec![0; 2 * wares.len().max(1)];
        let first = at(words.as_mut_slice());
        for (i, &(ware, count)) in wares.iter().enumerate() {
            let written = entry(first.offset(i * ENTRY).value(), ware, count);
            words[2 * i..2 * i + 2].copy_from_slice(&written);
        }
        let mut own = Box::new([first.value() as u64, 0, 0, 0, 8, wares.len() as u64]);
        player[player::INVENTORY / 8] = at(&mut *own).value() as u64;
        (own, words)
    }

    /// What `compare` tells.
    fn told(bag: &mut Bag, carried: &Carried) -> Vec<(u32, i64)> {
        let mut told = Vec::new();
        compare(bag, carried, |key, more| told.push((key, more)));
        told
    }

    /// Picked up, used up, used in part: each ware once, by how many; a used up ware is remembered as none.
    #[test]
    fn what_changed_is_told() {
        let (mut a, mut b, mut c) = (ware("inv_a"), ware("inv_b"), ware("inv_c"));
        let wares = [at(&mut *a), at(&mut *b), at(&mut *c)];
        let keys = wares.map(|ware| wares::key_of(ware).expect("a name"));
        let mut object: Box<Object> = Box::new([0; 0x400 / 8]);
        let player = at(&mut *object);
        let mut bag = Bag::NEW;
        let none = read(player).expect("no list is an empty one");
        assert_eq!((none.count, told(&mut bag, &none).len()), (0, 0));
        let _first = carry(&mut object, &[(wares[0], 5), (wares[1], 0x7fff_fff0)]);
        let first = read(player).expect("a list");
        assert_eq!(first.wares[..2], [(wares[0], 5), (wares[1], 0x7fff_fff0)]);
        assert_eq!(told(&mut bag, &first), [(keys[0], 5), (keys[1], 0x7fff_fff0)]);
        let _second = carry(&mut object, &[(wares[2], 1), (wares[0], 3)]);
        let second = read(player).expect("a list");
        assert_ne!(first.sum, second.sum);
        assert_eq!(told(&mut bag, &second), [(keys[2], 1), (keys[0], -2), (keys[1], -0x7fff_fff0)]);
        assert!(told(&mut bag, &second).is_empty());
        assert_eq!(bag.held[..bag.count].iter().map(|held| held.count).collect::<Vec<_>>(), [3, 0, 1]);
        bag.forget_used_up();
        assert_eq!(bag.count, 2);
    }
}
