//! What a ship is fitted with, who is aboard, or what it carries for its weapons: a set of short entries in the order
//! of their bytes, so that the same things are the same bytes on every PC, in whatever order X4 lists them. Names are
//! kept once, as entries of their own; the others say them by their hash. Pure: it knows neither X4 nor the wire.
use x4::lockstep;

/// Bytes of one set: a crew of 500 with their names.
pub(super) const ROOM: usize = 16384;
/// Bytes of an entry, at most: its length is one byte.
const LONGEST: usize = 255;
/// Bytes of a name, at most.
pub(super) const NAME: usize = 200;
/// Numbers in an entry, at most.
const WORDS: usize = 6;
/// The start of a name's hash (as X4's own).
const HASH_START: u32 = 0x811c_9dc5;
/// Its factor.
const HASH_FACTOR: u32 = 0x0100_0193;

/// The first byte of each kind of entry.
mod tag {
    /// A name.
    pub(super) const NAME: u8 = 0;
    /// See `Item::Slot`.
    pub(super) const SLOT: u8 = 1;
    /// See `Item::Group`.
    pub(super) const GROUP: u8 = 2;
    /// See `Item::Thruster`.
    pub(super) const THRUSTER: u8 = 3;
    /// See `Item::Software`.
    pub(super) const SOFTWARE: u8 = 4;
    /// See `Item::Tasks`.
    pub(super) const TASKS: u8 = 5;
    /// See `Item::Stock`.
    pub(super) const STOCK: u8 = 6;
    /// See `Item::Person`.
    pub(super) const PERSON: u8 = 7;
}

/// One entry. Names are their hashes, 0 is none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Item<'a> {
    /// A name, with the 0 behind it that X4's texts have.
    Name(&'a [u8]),
    /// A part in a slot of its own.
    Slot {
        /// Which list of the plan.
        list: u8,
        /// Its macro.
        part: u32,
        /// The slot's path.
        path: u32,
        /// A weapon's missile.
        ammo: u32,
        /// A weapon's mode.
        mode: u32,
    },
    /// Parts in a group of slots.
    Group {
        /// Which list of the plan.
        list: u8,
        /// Their macro.
        part: u32,
        /// The group's path.
        path: u32,
        /// The group's name.
        group: u32,
        /// The weapons' missile.
        ammo: u32,
        /// The weapons' mode.
        mode: u32,
        /// How many.
        count: u32,
    },
    /// The thrusters' macro.
    Thruster(u32),
    /// The key of a software's ware.
    Software(u32),
    /// How many refits of the ship are not done yet.
    Tasks(u32),
    /// Missiles or drones.
    Stock {
        /// Which list of the plan.
        list: u8,
        /// Their macro.
        part: u32,
        /// How many.
        count: u32,
    },
    /// Somebody of the crew.
    Person {
        /// Their macro.
        body: u32,
        /// The bits that say their role.
        role: u32,
        /// Their skills, a byte each.
        skills: u32,
        /// The seed they were made from: X4 knows them by it.
        seed: u64,
    },
}

impl<'a> Item<'a> {
    /// The entry; None: it is none of ours.
    fn read(entry: &'a [u8]) -> Option<Self> {
        let (&[kind, list], rest) = entry.split_first_chunk()?;
        if kind == tag::NAME {
            let (&end, name) = rest.split_last()?;
            let whole = list == 0 && end == 0 && !name.is_empty() && !name.contains(&0);
            return Some(Self::Name(rest)).filter(|_| whole);
        }
        let mut words = [0; WORDS];
        let numbers = rest.len() / 4;
        for (word, bytes) in words.get_mut(..numbers)?.iter_mut().zip(rest.chunks_exact(4)) {
            *word = u32::from_le_bytes(bytes.try_into().ok()?);
        }
        let [a, b, c, d, e, f] = words;
        let item = match (kind, numbers) {
            (tag::SLOT, 4) => Self::Slot { list, part: a, path: b, ammo: c, mode: d },
            (tag::GROUP, 6) => Self::Group { list, part: a, path: b, group: c, ammo: d, mode: e, count: f },
            (tag::THRUSTER, 1) => Self::Thruster(a),
            (tag::SOFTWARE, 1) => Self::Software(a),
            (tag::TASKS, 1) => Self::Tasks(a),
            (tag::STOCK, 2) => Self::Stock { list, part: a, count: b },
            (tag::PERSON, 5) => {
                Self::Person { body: a, role: b, skills: c, seed: u64::from(d) | u64::from(e) << 32 }
            }
            _ => return None,
        };
        Some(item).filter(|_| rest.len().is_multiple_of(4))
    }

    /// Its bytes in `out`: how many; None: a name that is too long.
    fn write(&self, out: &mut [u8; LONGEST]) -> Option<usize> {
        let (kind, list, words, numbers): (u8, u8, [u32; WORDS], usize) = match *self {
            Self::Name(name) => {
                out[..2].copy_from_slice(&[tag::NAME, 0]);
                out.get_mut(2..2 + name.len())?.copy_from_slice(name);
                return Some(2 + name.len());
            }
            Self::Slot { list, part, path, ammo, mode } => {
                (tag::SLOT, list, [part, path, ammo, mode, 0, 0], 4)
            }
            Self::Group { list, part, path, group, ammo, mode, count } => {
                (tag::GROUP, list, [part, path, group, ammo, mode, count], 6)
            }
            Self::Thruster(part) => (tag::THRUSTER, 0, [part, 0, 0, 0, 0, 0], 1),
            Self::Software(ware) => (tag::SOFTWARE, 0, [ware, 0, 0, 0, 0, 0], 1),
            Self::Tasks(count) => (tag::TASKS, 0, [count, 0, 0, 0, 0, 0], 1),
            Self::Stock { list, part, count } => (tag::STOCK, list, [part, count, 0, 0, 0, 0], 2),
            Self::Person { body, role, skills, seed } => {
                (tag::PERSON, 0, [body, role, skills, seed as u32, (seed >> 32) as u32, 0], 5)
            }
        };
        out[..2].copy_from_slice(&[kind, list]);
        for (bytes, word) in out[2..].chunks_exact_mut(4).zip(&words[..numbers]) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }
        Some(2 + numbers * 4)
    }
}

/// The hash of a name without its 0; never 0.
fn hash(name: &[u8]) -> u32 {
    name.iter().fold(HASH_START, |hash, &c| hash.wrapping_mul(HASH_FACTOR) ^ u32::from(c)).max(1)
}

/// The set.
#[derive(Clone, Copy)]
pub(super) struct Set {
    /// Its entries, each with its length before it.
    bytes: [u8; ROOM],
    /// How many bytes.
    length: usize,
}

impl Set {
    /// An empty one.
    pub(super) const fn new() -> Self {
        Self { bytes: [0; ROOM], length: 0 }
    }

    /// Nothing is in it any more.
    pub(super) fn clear(&mut self) {
        self.length = 0;
    }

    /// Its bytes.
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }

    /// `more` behind its bytes, as they come from another PC; None: no room.
    pub(super) fn append(&mut self, more: &[u8]) -> Option<()> {
        let end = self.length + more.len();
        self.bytes.get_mut(self.length..end)?.copy_from_slice(more);
        self.length = end;
        Some(())
    }

    /// Its entries' bytes, up to the first that is not whole.
    fn entries(&self) -> impl Iterator<Item = &[u8]> {
        let mut rest = self.bytes();
        core::iter::from_fn(move || {
            let (&length, more) = rest.split_first()?;
            let (entry, behind) = more.split_at_checked(usize::from(length))?;
            rest = behind;
            Some(entry)
        })
    }

    /// Its entries.
    pub(super) fn items(&self) -> impl Iterator<Item = Item<'_>> {
        self.entries().filter_map(Item::read)
    }

    /// Whether bytes that came from another PC are a set: whole entries of ours, in their order.
    pub(super) fn is_sound(&self) -> bool {
        let mut last: &[u8] = &[];
        let mut length = 0;
        self.entries().all(|entry| {
            let next = last < entry && Item::read(entry).is_some();
            last = entry;
            length += 1 + entry.len();
            next
        }) && length == self.length
    }

    /// One more, or none when it is there already. None: no room.
    pub(super) fn add(&mut self, item: Item<'_>) -> Option<()> {
        let mut bytes = [0; LONGEST];
        let length = item.write(&mut bytes)?;
        let entry = &bytes[..length];
        let mut at = 0;
        for held in self.entries().take_while(|held| *held <= entry) {
            if held == entry {
                return Some(());
            }
            at += 1 + held.len();
        }
        let more = 1 + length;
        let end = Some(self.length + more).filter(|&end| end <= ROOM)?;
        self.bytes.copy_within(at..self.length, at + more);
        self.bytes[at] = length as u8;
        self.bytes[at + 1..at + more].copy_from_slice(entry);
        self.length = end;
        Some(())
    }

    /// The hash that says `name` in the other entries, 0 for no name; it is kept. None: too long, or no room.
    pub(super) fn name(&mut self, name: &[u8]) -> Option<u32> {
        if name.is_empty() {
            return Some(0);
        }
        let mut bytes = [0; NAME + 1];
        bytes.get_mut(..NAME)?.get_mut(..name.len())?.copy_from_slice(name);
        self.add(Item::Name(&bytes[..=name.len()]))?;
        Some(hash(name))
    }

    /// The name with this hash, with its 0.
    pub(super) fn named(&self, wanted: u32) -> Option<&[u8]> {
        self.items().find_map(|item| match item {
            Item::Name(name) if hash(&name[..name.len() - 1]) == wanted => Some(name),
            _ => None,
        })
    }

    /// Whether `wanted` is one of its entries.
    pub(super) fn holds(&self, wanted: Item<'_>) -> bool {
        self.items().any(|item| item == wanted)
    }

    /// Whether the ship has the same by both: what is not a thing but a refit under way does not count.
    pub(super) fn is_same(&self, other: &Self) -> bool {
        let things = |set: &Self| set.items().filter(|item| !matches!(item, Item::Tasks(_))).count();
        things(self) == things(other)
            && self.items().all(|item| matches!(item, Item::Tasks(_)) || other.holds(item))
    }

    /// How many refits of the ship are not done yet.
    pub(super) fn tasks(&self) -> u32 {
        let count = |item| if let Item::Tasks(count) = item { count } else { 0 };
        self.items().map(count).sum()
    }

    /// The ship with key `ship` and the set as one number.
    pub(super) fn mark(&self, ship: u64) -> u64 {
        self.bytes().chunks(8).fold(lockstep::mix(ship ^ self.length as u64), |mark, bytes| {
            let word = bytes.iter().rev().fold(0, |word, &byte| word << 8 | u64::from(byte));
            lockstep::mix(mark ^ word)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Some of everything, in the order `turn` says.
    fn fitted(turn: usize) -> Set {
        let mut set = Set::new();
        for step in 0..8 {
            let (part, path) = (set.name(b"weapon_a").unwrap(), set.name(b"../con_weapon_01").unwrap());
            let item = match (step + turn) % 8 {
                0 => Item::Slot { list: 1, part, path, ammo: 0, mode: 3 },
                1 => Item::Slot { list: 0, part, path, ammo: 0, mode: 0 },
                2 => Item::Group { list: 1, part, path, group: 0, ammo: part, mode: 1, count: 4 },
                3 => Item::Thruster(part),
                4 => Item::Software(9),
                5 => Item::Tasks(1),
                6 => Item::Stock { list: 0, part, count: 40 },
                _ => Item::Person { body: part, role: 16, skills: 0x0503_0201, seed: 1 << 63 | 5 },
            };
            set.add(item).unwrap();
            set.add(item).unwrap();
        }
        set
    }

    /// The same things are the same bytes in whatever order they come, each once, and come back as they were.
    #[test]
    fn a_set_has_one_form() {
        let set = fitted(0);
        for turned in (1..8).map(fitted) {
            assert!(turned.bytes() == set.bytes() && turned.mark(7) == set.mark(7));
        }
        assert!(set.mark(7) != set.mark(8) && set.is_sound() && set.items().count() == 10);
        let body = hash(b"weapon_a");
        let person = Item::Person { body, role: 16, skills: 0x0503_0201, seed: 1 << 63 | 5 };
        assert!(set.holds(person) && set.holds(Item::Software(9)) && !set.holds(Item::Software(8)));
        assert_eq!(set.named(hash(b"weapon_a")), Some(&b"weapon_a\0"[..]));
        assert_eq!((set.named(1), set.tasks()), (None, 1));
    }

    /// A refit under way is no difference between two ships, one drone less is.
    #[test]
    fn only_things_count() {
        let (mut one, mut two) = (fitted(0), fitted(3));
        two.add(Item::Tasks(2)).unwrap();
        assert!(one.is_same(&two) && two.is_same(&one));
        one.add(Item::Software(10)).unwrap();
        assert!(!one.is_same(&two) && !two.is_same(&one));
        two.add(Item::Software(11)).unwrap();
        assert!(!one.is_same(&two));
    }

    /// Bytes from another PC: whole and in order, or not taken. Names have an end, and there is an end to the room.
    #[test]
    fn only_a_sound_set_counts() {
        let set = fitted(0);
        let mut came = Set::new();
        for part in set.bytes().chunks(11) {
            came.append(part).unwrap();
        }
        assert!(came.is_sound() && came.bytes() == set.bytes());
        came.append(&[3]).unwrap();
        assert!(!came.is_sound());
        let mut wrong = Set::new();
        wrong.append(&[6, 3, 0, 1, 0, 0, 0, 6, 3, 0, 1, 0, 0, 0]).unwrap();
        assert!(!wrong.is_sound());
        wrong.clear();
        assert!(wrong.is_sound() && wrong.append(&[0; ROOM + 1]).is_none());
        assert_eq!((wrong.name(b""), wrong.name(&[65; NAME + 1])), (Some(0), None));
        assert!(wrong.name(&[65; NAME]).is_some());
        assert!((0..ROOM as u32).any(|ware| wrong.add(Item::Software(ware)).is_none()));
        assert!(wrong.is_sound());
    }

    /// Entries of another length, another kind or without a name's end are none.
    #[test]
    fn other_entries_are_none() {
        for entry in [&[][..], &[1], &[4, 0], &[4, 0, 1, 2, 3], &[4, 0, 1, 2, 3, 4, 5], &[0, 0, 0]] {
            assert_eq!(Item::read(entry), None);
        }
        assert_eq!(Item::read(&[9, 0, 1, 2, 3, 4]), None);
        assert_eq!(Item::read(&[0, 0, 65, 0]), Some(Item::Name(b"A\0")));
        assert_eq!(Item::read(&[0, 0, 65, 0, 65, 0]), None);
        assert_eq!(Item::read(&[1; 2 + WORDS * 4 + 4]), None);
    }
}
