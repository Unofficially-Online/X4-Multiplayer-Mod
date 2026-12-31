//! One of X4's lists of numbers, and this PC's own bank in it. X4 keeps a list in a few words, its first and its last free
//! number beside its counts; the free numbers are linked in the banks. Around X4's own functions these words are
//! exchanged for ours, under the list's lock: so an own number is given out and taken back by X4's code.
use core::ops::RangeInclusive;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell};

use crate::determinism::creation::id_maps::x4_needs::{
    BANK_ARRAY, BANK_SLOTS, FREE, GENERATION, GROUP_BYTES, GROUP_FLAGS, GROUP_GENERATIONS, HEAD, INSERTS,
    LIVE, MAP_GENERATION, SLOT_BITS, TAIL,
};

/// The bank that holds this PC's own numbers: the last one, which X4 would take after 229,376 numbers in use at once.
pub(crate) const OWN_BANK: usize = 7;
/// The first own number.
pub(crate) const OWN_FIRST: u32 = OWN_BANK as u32 * BANK_SLOTS + 1;
/// The last one: the number after it does not fit into a handle.
pub(crate) const OWN_LAST: u32 = OWN_FIRST + BANK_SLOTS - 2;

/// The words of a list from its count of inserts to its last free number.
pub(crate) type Words = [u32; (HEAD + 8 - INSERTS) / 4];
/// Where the first free number stands in them.
pub(crate) const FIRST: usize = (HEAD - INSERTS) / 4;
/// The last free one.
pub(crate) const LAST: usize = (TAIL - INSERTS) / 4;
/// The count of numbers in use.
pub(crate) const USED: usize = (LIVE - INSERTS) / 4;
/// The count of free numbers.
pub(crate) const UNUSED: usize = (FREE - INSERTS) / 4;
/// The highest generation given.
pub(crate) const GENERATIONS: usize = (MAP_GENERATION - INSERTS) / 4;

/// Where a number stands, as X4's insert reads it.
#[repr(C)]
pub(crate) struct Place {
    /// Its group of three.
    pub(crate) group: usize,
    /// Which of the three.
    pub(crate) entry: usize,
}

/// This PC's own numbers in one of X4's lists.
pub(crate) struct Bank {
    /// The memory of the bank; 0: none yet.
    memory: AtomicUsize,
    /// The words of the list while an own number is taken or given back.
    words: Cell<Words>,
}

impl Bank {
    /// Nothing yet.
    pub(crate) const fn new() -> Self {
        Self { memory: AtomicUsize::new(0), words: Cell::new([0; 8]) }
    }

    /// The own bank is in `map`.
    pub(crate) fn is_in(&self, map: Address) -> bool {
        let memory = self.memory.load(Relaxed);
        memory != 0 && bank_word(map).load_plain::<usize>() == memory
    }

    /// Put the own bank into `map`, with all numbers free; X4 has taken every bank but the first out of it at a load.
    /// False: X4 uses that bank itself, or there is no memory.
    pub(crate) fn put_in(&self, map: Address, memory: impl FnOnce() -> usize) -> bool {
        if self.is_in(map) {
            return true;
        }
        if bank_word(map).load_plain::<usize>() != 0 {
            return false;
        }
        if self.memory.load(Relaxed) == 0 {
            self.memory.store(memory(), Relaxed);
        }
        let bank = self.memory.load(Relaxed);
        if bank == 0 {
            return false;
        }
        empty(bank);
        bank_word(map).store_plain::<usize>(bank);
        self.anew(map);
        true
    }

    /// The own numbers nobody has are free, in rising order: behind a load of what another PC saved with its own ones.
    pub(crate) fn anew(&self, map: Address) {
        let bank = bank_word(map).load_plain::<usize>();
        if bank != 0 {
            self.memory.store(bank, Relaxed);
            let [first, last, unused, used] = line_up(map, OWN_FIRST..=OWN_LAST, None);
            self.words.set([0, 0, used, unused, 0, 0, first, last]);
        }
    }

    /// An own number is free.
    pub(crate) fn has_free(&self) -> bool {
        self.words.at(FIRST) != 0
    }

    /// Take the own bank out of `map`: our load lays X4's lists anew, and only when nothing above the first bank is in use.
    /// How many of its numbers somebody still has: X4 finds nobody by them from now on, and to give one back does nothing.
    pub(crate) fn take_out(&self, map: Address) -> u32 {
        if !self.is_in(map) {
            return 0;
        }
        bank_word(map).store_plain::<usize>(0);
        self.words.at(USED)
    }

    /// Take a number with X4's `insert`, from the own ones; None when none is left.
    pub(crate) fn take(&self, map: Address, insert: impl FnOnce(u32, &Place) -> u64) -> Option<u64> {
        let first = self.words.at(FIRST);
        if first == 0 || !self.is_in(map) {
            return None;
        }
        let i = (first - OWN_FIRST) as usize;
        let place = Place { group: self.memory.load(Relaxed) + i / 3 * GROUP_BYTES, entry: i % 3 };
        Some(with(map, &self.words, || insert(first, &place)))
    }

    /// Give `handle` back with X4's `remove`, to the own ones; None when it is none of them.
    pub(crate) fn give_back(&self, map: Address, handle: u64, remove: impl FnOnce() -> u8) -> Option<u8> {
        (is_own(handle) && self.is_in(map)).then(|| with(map, &self.words, remove))
    }
}

/// Run X4's function with the words `kept` in the place of the list's, which are back afterwards.
pub(crate) fn with<R>(map: Address, kept: &Cell<Words>, run: impl FnOnce() -> R) -> R {
    let words = map.offset(INSERTS);
    let shared = words.load_plain::<Words>();
    words.store_plain::<Words>(kept.get());
    let result = run();
    kept.set(words.load_plain::<Words>());
    words.store_plain::<Words>(shared);
    result
}

/// `handle` names a number of this PC's own: no other PC knows it.
pub(crate) fn is_own(handle: u64) -> bool {
    (OWN_FIRST..=OWN_LAST).contains(&number(handle))
}

/// The number in `handle`, without how often it was given.
pub(crate) fn number(handle: u64) -> u32 {
    handle as u32 & ((1 << SLOT_BITS) - 1)
}

/// The word of the own bank in `map`.
fn bank_word(map: Address) -> Address {
    map.offset(BANK_ARRAY + OWN_BANK * 8)
}

/// Nobody has a number of the bank at `bank`; how they are linked is not said yet.
pub(crate) fn empty(bank: usize) {
    for at in (0..BANK_SLOTS.div_ceil(3) as usize).map(|i| Address::new(bank + i * GROUP_BYTES)) {
        at.offset(GROUP_GENERATIONS).store_plain::<[u32; 2]>([GENERATION * 0x1_0001, GENERATION]);
    }
}

/// Link those of the numbers `all` that nobody has, in rising order; with `count` each has that count of reuse when it is
/// given next. The first, the last, how many, and how many somebody has.
pub(crate) fn line_up(map: Address, all: RangeInclusive<u32>, count: Option<u16>) -> [u32; 4] {
    let [mut first, mut last, mut unused, mut used] = [0; 4];
    for number in all {
        if in_use(map, number) {
            used += 1;
            continue;
        }
        if let Some(count) = count {
            let (group, which) = group(map, number);
            group.offset(GROUP_GENERATIONS + which * 2).store_plain::<u16>(count);
        }
        entry(map, number).store_plain::<[u32; 2]>([last, 0]);
        match last {
            0 => first = number,
            _ => entry(map, last).offset(4).store_plain::<u32>(number),
        }
        last = number;
        unused += 1;
    }
    [first, last, unused, used]
}

/// The memory of the bank `number` (not 0) is in; 0: none.
pub(crate) fn bank_of(map: Address, number: u32) -> usize {
    map.offset(BANK_ARRAY + ((number - 1) / BANK_SLOTS) as usize * 8).load_plain::<usize>()
}

/// The group of three `number` is in, in a bank that is there, and which of the three it is.
pub(crate) fn group(map: Address, number: u32) -> (Address, usize) {
    let i = ((number - 1) % BANK_SLOTS) as usize;
    (Address::new(bank_of(map, number) + i / 3 * GROUP_BYTES), i % 3)
}

/// Where the free numbers before and after the free `number` stand.
pub(crate) fn entry(map: Address, number: u32) -> Address {
    let (group, which) = group(map, number);
    group.offset(which * 8)
}

/// An object has `number`.
pub(crate) fn in_use(map: Address, number: u32) -> bool {
    let (group, which) = group(map, number);
    group.offset(GROUP_FLAGS).load_plain::<u32>() >> (0x10 + which * 4) & 1 != 0
}

/// How often `number` was given before it is given next.
pub(crate) fn generation(map: Address, number: u32) -> u32 {
    let (group, which) = group(map, number);
    u32::from(group.offset(GROUP_GENERATIONS + which * 2).load_plain::<u16>())
}

/// The words of `map` as they are now.
pub(crate) fn words(map: Address) -> Words {
    map.offset(INSERTS).load_plain::<Words>()
}

/// The free numbers of `map` in the order they are given (`ahead`), or from the last one back: each with how often it was
/// given.
pub(crate) fn queue(map: Address, ahead: bool) -> impl Iterator<Item = u64> {
    let mut next = words(map)[if ahead { FIRST } else { LAST }];
    core::iter::from_fn(move || {
        let number = next;
        if number == 0 || number >= OWN_FIRST || bank_of(map, number) == 0 {
            return None;
        }
        next = entry(map, number).load_plain::<[u32; 2]>()[usize::from(ahead)];
        Some(u64::from(generation(map, number)) << SLOT_BITS | u64::from(number))
    })
}
