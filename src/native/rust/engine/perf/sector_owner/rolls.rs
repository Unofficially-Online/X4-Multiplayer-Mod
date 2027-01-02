//! The lists of mission scripts that hear what happens in a sector one PC works out (`happened`), each under a number. X4
//! hands a signal to the galaxy to every script that waits for any signal to it, and the next one to the same scripts; a
//! script's name takes five words. MEASURED (q89-first, 7,300 steps, two PCs far apart): 7,134 events were told to 352,000
//! scripts, 49 to an event, and there were ten different lists of them on the one PC and eleven on the other. By their
//! length (READ) the names were most of all that went over the line, and no such event was short enough to go in front of
//! what waits.
//! So the PC that tells gives a list a number when it names its scripts, and in the step of that record every PC writes the
//! list down. From then on the teller says the number: one byte. The numbers are its own, every PC has a roll for each
//! teller. It names a list by its number only once the record with the names is done here, for every PC does it in that
//! step; and a number gets another list only while nothing that says it is on its way. So no PC ever hears a number it does
//! not know, whatever goes in front of what.
//! A few scripts go by their names: that is short, and what hears a shot at one ship is to keep its order only with those
//! that hear of it, too (`passing`).
//! Goal: how many scripts hear of something is no question of how soon they do.
use x4::Cell;

use super::events::HEARER;
use super::pieces;

/// Scripts of one list at most: their names have room in one piece of news. A longer list is cut into such.
pub(super) const SCRIPTS: usize = 40;
/// Words of so many.
const WORDS: usize = SCRIPTS * HEARER;
/// Their bytes.
const BYTES: usize = WORDS * size_of::<u32>();
/// Fewer scripts have no number.
const FEWEST: usize = 8;
/// Lists with a number a PC has at most. A number is below 256 with one added, and has a bit in a `u64`.
const PLACES: usize = 64;
/// Lists one piece of news names by their numbers, at most: a byte for each in one word.
pub(super) const NAMED: usize = 4;
/// Bytes of the lists one piece of news names by their numbers, at most.
pub(super) const NAMED_BYTES: usize = NAMED * BYTES;

/// One list.
struct List {
    /// The names of its scripts, as an event has them,
    words: [Cell<u32>; WORDS],
    /// so many words; 0: the number has no list.
    count: Cell<usize>,
    /// On the PC that tells: news that says the number and is on its way.
    on_way: Cell<u32>,
    /// There, too: the names are on their way.
    is_coming: Cell<bool>,
    /// There, too: the step it was said in last.
    said: Cell<u64>,
}

impl List {
    /// None.
    const fn new() -> Self {
        Self {
            words: [const { Cell::new(0) }; WORDS],
            count: Cell::new(0),
            on_way: Cell::new(0),
            is_coming: Cell::new(false),
            said: Cell::new(0),
        }
    }

    /// Its words.
    fn own(&self) -> &[Cell<u32>] {
        &self.words[..self.count.get().min(WORDS)]
    }

    /// It is the list `names`.
    fn is(&self, names: &[u8]) -> bool {
        let words = names.as_chunks::<4>().0;
        self.count.get() == words.len()
            && self.own().iter().zip(words).all(|(own, word)| own.get() == u32::from_le_bytes(*word))
    }

    /// From now on it is the list `names`.
    fn becomes(&self, names: &[u8]) {
        let words = names.as_chunks::<4>().0;
        self.count.set(words.len().min(WORDS));
        self.words.iter().zip(words).for_each(|(own, word)| own.set(u32::from_le_bytes(*word)));
    }
}

/// Who hears of an event, as one piece of news says it: these lists first, then these scripts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Hearers<'a> {
    /// The numbers of the lists, one more in each byte, from the lowest on; 0: no list.
    pub(super) lists: u32,
    /// The scripts are the list with this number from now on, one more; 0: with none.
    pub(super) new: u32,
    /// The names of the scripts.
    pub(super) scripts: &'a [u8],
}

/// The lists of one teller.
pub(super) struct Roll([List; PLACES]);

impl Roll {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self([const { List::new() }; PLACES])
    }

    /// No number has a list.
    pub(super) fn clear(&self) {
        for list in &self.0 {
            list.count.set(0);
            list.on_way.set(0);
            list.is_coming.set(false);
            list.said.set(0);
        }
    }

    /// The lists `numbers` names, in their order; None for one that has no list.
    fn named(&self, numbers: u32) -> impl Iterator<Item = Option<&List>> {
        let said = numbers.to_le_bytes().into_iter().filter(|&number| number != 0);
        said.map(|number| self.0.get(usize::from(number) - 1).filter(|list| list.count.get() != 0))
    }

    /// Who the next piece of news of an event is for, that is to say `scripts`, the names of all who are to hear it, from the
    /// byte `at` on, which moves on. The piece has room for `room` words of names. None: all have been named.
    pub(super) fn next<'a>(&self, scripts: &'a [u8], at: &mut usize, room: usize) -> Option<Hearers<'a>> {
        if *at >= scripts.len() {
            return None;
        }
        let (mut lists, mut count) = ([0; NAMED], 0);
        loop {
            let end = scripts.len().min((*at / BYTES + 1) * BYTES);
            let names = &scripts[*at..end];
            let is_list = at.is_multiple_of(BYTES) && names.len() >= FEWEST * HEARER * size_of::<u32>();
            let known = self.0.iter().position(|list| is_list && !list.is_coming.get() && list.is(names));
            if let Some(number) = known.filter(|_| count < NAMED) {
                lists[count] = number as u8 + 1;
                count += 1;
                *at = end;
                continue;
            }
            let lists = u32::from_le_bytes(lists);
            if known.is_some() || names.is_empty() {
                return Some(Hearers { lists, new: 0, scripts: &[] });
            }
            let has_room = names.len() <= room * size_of::<u32>();
            let new = if is_list && has_room { self.free_for(names, lists) } else { 0 };
            let some = (room / HEARER).max(1) * HEARER * size_of::<u32>();
            let scripts = if has_room { names } else { &names[..some.min(names.len())] };
            *at += scripts.len();
            return Some(Hearers { lists, new, scripts });
        }
    }

    /// The number the new list `names` can have, one more: one without a list, or else the one that has not been said for the
    /// longest time, but none that the same news says in `lists`. 0: the list is on its way under another one, or news on its
    /// way says them all.
    fn free_for(&self, names: &[u8], lists: u32) -> u32 {
        if self.0.iter().any(|list| list.is_coming.get() && list.is(names)) {
            return 0;
        }
        let free =
            self.0.iter().enumerate().filter(|(_, list)| list.on_way.get() == 0 && !list.is_coming.get());
        let free = free.filter(|&(number, _)| !is_any(lists, 1 << number));
        let oldest = free.min_by_key(|(_, list)| (list.count.get() != 0, list.said.get()));
        oldest.map_or(0, |(number, _)| number as u32 + 1)
    }

    /// This PC has told, in the step `now`, a piece of news for `whom`.
    pub(super) fn told(&self, whom: Hearers<'_>, now: u64) {
        for list in self.named(whom.lists).flatten() {
            list.on_way.set(list.on_way.get() + 1);
            list.said.set(now);
        }
        if let Some(list) = self.numbered(whom.new) {
            list.becomes(whom.scripts);
            list.is_coming.set(true);
            list.said.set(now);
        }
    }

    /// The list with this number, one more.
    fn numbered(&self, number: u32) -> Option<&List> {
        self.0.get((number as usize).checked_sub(1)?)
    }

    /// Every PC in the same step, for the teller's roll: the names of all who are to hear, those of the lists first, go into
    /// `out`. The bytes; None: a number has no list, or there is no room.
    pub(super) fn names(&self, whom: Hearers<'_>, out: &mut [u8]) -> Option<usize> {
        let mut length = 0;
        for list in self.named(whom.lists) {
            for word in list?.own() {
                out.get_mut(length..length + size_of::<u32>())?.copy_from_slice(&word.get().to_le_bytes());
                length += size_of::<u32>();
            }
        }
        out.get_mut(length..length + whom.scripts.len())?.copy_from_slice(whom.scripts);
        Some(length + whom.scripts.len())
    }

    /// Every PC in the same step, for the teller's roll, once such news is done: its new list has its number. `is_own`: this
    /// PC told it.
    pub(super) fn done(&self, whom: Hearers<'_>, is_own: bool) {
        if is_own {
            let named = self.named(whom.lists).flatten();
            named.for_each(|list| list.on_way.set(list.on_way.get().saturating_sub(1)));
        }
        if let Some(list) = self.numbered(whom.new) {
            list.becomes(whom.scripts);
            list.is_coming.set(false);
        }
    }

    /// The numbers of the lists with a script whose name begins with a number `is` knows: a bit for each.
    pub(super) fn with(&self, is: impl Fn(u64) -> bool) -> u64 {
        let first = |own: &[Cell<u32>]| u64::from(own[0].get()) | u64::from(own[1].get()) << 32;
        let has = |list: &List| list.own().chunks_exact(HEARER).any(|script| is(first(script)));
        self.0.iter().enumerate().filter(|(_, list)| has(list)).fold(0, |bits, (i, _)| bits | 1 << i)
    }
}

/// One of the lists `numbers` names is among `bits` (`Roll::with`).
pub(super) fn is_any(numbers: u32, bits: u64) -> bool {
    let mut said = numbers.to_le_bytes().into_iter().filter(|&number| number != 0);
    said.any(|number| bits.checked_shr(u32::from(number) - 1).is_some_and(|bits| bits & 1 != 0))
}

/// What a piece of news says of its lists in one number, that every PC may see it has the same ones: of `names`, all who hear.
pub(super) fn check(names: &[u8]) -> u32 {
    pieces::digest(names) as u32
}

/// By slot.
static ROLLS: [Roll; 9] = [const { Roll::new() }; 9];

/// The roll of the PC in `slot`.
pub(super) fn of(slot: u32) -> Option<&'static Roll> {
    ROLLS.get(slot as usize)
}

/// No PC has a list: another session begins, or somebody has joined, who knows none. Then every PC does it in the same step,
/// while nothing that says a number is on its way.
pub(super) fn forget() {
    ROLLS.iter().for_each(Roll::clear);
}
