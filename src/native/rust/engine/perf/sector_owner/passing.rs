//! What may go by a record that waits for its piece. A sector's piece takes seconds on its way, and what the same PC tells
//! of its other sectors stood behind it all that time: a ship died there seconds late, and a line that never emptied ended
//! the session (25 Dec). The order in the line matters only between records about the same thing. While a sector that stands
//! still waits for its turn nothing in it runs, so what is told behind it is about others; of one that goes on (`flow`) the
//! records wait.
//! A record goes by when
//! - its kind is known here with the numbers that name something (`names_at`), or it is news;
//! - nothing it names is, or lies in, what a waiting piece is about; a deal names both its sides;
//! - it names nothing that one it goes by names: what belongs together keeps its order.
//!
//! Pieces, questions, sums, people, hand-overs and all other kinds stand behind one another as they were told. But a few
//! things told by themselves (`quick`) go by the parts of a turn as soon as their own piece is there, also by those of the turn
//! that has them, too: what that says of them is older, and the next one tells them again. Of all else that waits nothing may be
//! about them, or about what is in them. While they wait themselves nothing about them goes by.
//! Only the PC that tells decides this. What goes by comes first in its messages, so every PC does the records in one order,
//! the owner too. A piece may name a ship whose death went by it: so it was already with the deaths other PCs tell.
//! What a passing record changes on a thing of the waiting sector, as a death does where somebody there was its target, the
//! next turn tells again: it differs from what the owner told last.
//! Goal: no record without a piece waits longer than a second.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row};

use super::quick::{self, KEYS};
use super::records::{self, Numbers, Record};
use super::{attention, budgets, happened, jams, leave, persons, pieces, rolls, trade, truths};
use crate::determinism::attention::view_points;

/// So many of those that wait are looked at in one step.
const LOOK: usize = 128;
/// Names of those that stay, at most: with more nobody goes by.
const NAMES: usize = 512;
/// Pieces that wait among them, at most: as `NAMES`.
const HOMES: usize = 64;
/// Names one record, or one piece of news, has at most: as `NAMES`.
const NAMED: usize = 64;
/// Halves of numbers in one record: words of news.
const HALVES: usize = records::NUMBERS * 2;
/// Parents an object has at most.
const PARENTS: usize = 16;
/// The last of the words news for a script of a ship or a station begins with (`news::Ear`).
const SCRIPTS: u32 = 2;
/// See `in_the_way`: no record is of this kind.
const NOT_SAID: u8 = 0;
/// The name all lines for the players share, so that they keep their order: no key.
const LINES: u64 = u64::MAX;

/// Which of its numbers name something, a bit for each; None: a record of `kind` keeps its place. A number that is a name,
/// but no object's key, a deal's or a task's, counts, too.
pub(super) const fn names_at(kind: u8) -> Option<u8> {
    Some(match kind {
        trade::NEW => 0b1000_0111,
        trade::MADE | trade::LOWERED | trade::AIR => 0b111,
        trade::START => 0b110_0111,
        trade::END => 0b1111,
        trade::HAND | records::LEADER | records::BERTH => 0b11,
        // Who, by whom, and the zone or the dock: that may be told in front (`open_zones`).
        records::DEATH => 0b100_0011,
        trade::FIELD | records::BUILT => 0b1001,
        trade::CLAIM => 0b101,
        trade::RENEW | trade::STOCK | trade::SUPPLY | trade::APART | trade::STOWED => 0b1,
        records::STORES | records::CLAIM | records::KNOWN | records::EMPTY => 0b1,
        records::BEGIN => 0b1_0111,
        records::LAUNCHED => 0b1011,
        records::REGION => 0b111,
        records::PROMISED => 0b101,
        records::LANDED => 0b11,
        records::MINED | records::ZONE | records::ORE | records::NEW_SHIP | records::MARK => 0b1,
        records::SUIT_HOME => 0b110,
        records::KEY_ABOARD => 0b10,
        records::ROOMS => 0b11,
        records::CLICK => 0b1111_1100,
        _ => return None,
    })
}

/// What the rule asks of X4.
pub(super) trait World {
    /// There is an object with the key `key`.
    fn is_here(&self, key: u64) -> bool;
    /// The object with the key `key` is, or lies in, the one with the key `home`.
    fn lies_in(&self, key: u64, home: u64) -> bool;

    /// What the record of `quick` with these numbers is about, and whether it may go; None: nobody can say.
    fn things(&self, _: &Numbers) -> Option<([u64; KEYS], bool)> {
        None
    }

    /// The numbers of this PC's lists (`rolls`) with a script `is` knows: a bit for each.
    fn lists_with(&self, _is: impl Fn(u64) -> bool) -> u64 {
        0
    }
}

/// X4's.
pub(super) struct X4s;

impl World for X4s {
    fn is_here(&self, key: u64) -> bool {
        leave::here(key).is_some()
    }

    fn lies_in(&self, key: u64, home: u64) -> bool {
        let Some(home) = leave::here(home) else {
            return true; // nobody can say
        };
        let parent = |of: &Address| {
            of.offset(component::PARENT.offset).read::<Address>().filter(|parent| !parent.is_null())
        };
        core::iter::successors(leave::here(key), parent).take(PARENTS).any(|own| own == home)
    }

    fn things(&self, numbers: &Numbers) -> Option<([u64; KEYS], bool)> {
        quick::things(numbers)
    }

    fn lists_with(&self, is: impl Fn(u64) -> bool) -> u64 {
        rolls::of(view_points::local_slot_now()).map_or(0, |roll| roll.with(is))
    }
}

/// A few numbers.
struct Few<const N: usize> {
    /// They.
    all: [u64; N],
    /// How many.
    count: usize,
}

impl<const N: usize> Few<N> {
    /// None.
    const fn new() -> Self {
        Self { all: [0; N], count: 0 }
    }

    /// They.
    fn get(&self) -> &[u64] {
        &self.all[..self.count]
    }

    /// One more, if it is no 0. None: no room.
    fn add(&mut self, number: u64) -> Option<()> {
        if number != 0 && !self.get().contains(&number) {
            *self.all.get_mut(self.count)? = number;
            self.count += 1;
        }
        Some(())
    }
}

/// Goes through those that wait, once in a message.
pub(super) struct Look {
    /// So many stay before the one that is looked at next.
    at: usize,
    /// Looked at in all.
    seen: usize,
    /// The names those have,
    names: Few<NAMES>,
    /// what those with a piece are about,
    homes: Few<HOMES>,
    /// and the parts of turns.
    turns: Few<HOMES>,
}

impl Look {
    /// The oldest one waits for its piece.
    pub(super) const fn new() -> Self {
        Self { at: 0, seen: 0, names: Few::new(), homes: Few::new(), turns: Few::new() }
    }

    /// The next that go by all before them, a record or the parts of one piece of news: the place of the first, how many.
    /// They leave their place then. `waits`: the record at a place, from the oldest that waits on.
    pub(super) fn next(
        &mut self,
        waits: impl Fn(usize) -> Option<Record>,
        world: &impl World,
    ) -> Option<(usize, usize)> {
        while self.seen < LOOK {
            let first = waits(self.at)?;
            let many = if is_news(first.kind) { news_length(|i| waits(self.at + i))? } else { 1 };
            self.seen += many;
            if first.kind == records::QUICK {
                let (things, may_go) = world.things(&first.numbers)?;
                let things = || things.iter().copied().filter(|&thing| thing != 0);
                if may_go && things().all(|thing| self.is_alone(thing, world)) {
                    WENT.fetch_add(1, Relaxed);
                    return Some((self.at, 1));
                }
                // Named, too: a later piece about what this thing is in has it as it is then, and stays behind this one.
                things().try_for_each(|thing| self.names.add(thing).and_then(|()| self.homes.add(thing)))?;
                self.at += 1;
                continue;
            }
            let mut names = Few::new();
            let known = names_of(&mut names, many, |i| waits(self.at + i), world);
            if known == Some(true) && self.are_free(names.get(), world) {
                WENT.fetch_add(many as u64, Relaxed);
                return Some((self.at, many));
            }
            known?;
            for &name in names.get() {
                self.names.add(name)?;
            }
            if pieces::has_one(first.kind) {
                let homes = if first.kind == records::TURN { &mut self.turns } else { &mut self.homes };
                homes.add(first.numbers[pieces::KEY])?;
            }
            self.at += many;
        }
        None
    }

    /// No name of `names` is one of those that stay, or lies in what a piece is about.
    fn are_free(&self, names: &[u64], world: &impl World) -> bool {
        let homes = || self.homes.get().iter().chain(self.turns.get());
        let is_bound =
            |name: &u64| self.names.get().contains(name) || homes().any(|&home| world.lies_in(*name, home));
        !names.iter().any(is_bound)
    }

    /// Of those that stay none but the part of a turn is about `thing`, or about what is in it.
    fn is_alone(&self, thing: u64, world: &impl World) -> bool {
        !self.names.get().iter().any(|&name| name == thing || world.lies_in(name, thing))
            && !self.homes.get().iter().any(|&home| world.lies_in(thing, home))
    }
}

/// A part of news.
const fn is_news(kind: u8) -> bool {
    kind == records::NEWS[0] || kind == records::NEWS[1]
}

/// How many parts the news has that begins here; None: its last part is not there.
fn news_length(part: impl Fn(usize) -> Option<Record>) -> Option<usize> {
    let mut many = 0;
    loop {
        many += 1;
        match part(many - 1)?.kind {
            kind if kind == records::NEWS[1] => return Some(many),
            kind if kind == records::NEWS[0] => {}
            _ => return None,
        }
    }
}

/// The names of a record, or of the news in `many` parts, go into `names`. Whether its kind may go by at all; None: they
/// can not be said, and nobody goes by it.
fn names_of(
    names: &mut Few<NAMED>,
    many: usize,
    part: impl Fn(usize) -> Option<Record>,
    world: &impl World,
) -> Option<bool> {
    let Record { kind, numbers } = part(0)?;
    if is_news(kind) {
        let word = |at: usize| Some(half(&part(at / HALVES)?.numbers, at));
        return news_names(names, many * HALVES, word, world);
    }
    if pieces::has_one(kind) {
        names.add(numbers[pieces::KEY])?;
        return Some(false);
    }
    let Some(places) = names_at(kind) else {
        // Its numbers have no meaning here, and it stays: whoever has one of them stays behind it.
        numbers.iter().try_for_each(|&number| names.add(number))?;
        return Some(false);
    };
    // Whose somebody was who ends is no object: two of one faction have nothing to do with each other.
    let is_faction = |i: usize| i == leave::BY && kind == records::DEATH && leave::names_owner(&numbers);
    for (_, &number) in numbers.iter().enumerate().filter(|&(i, _)| places & 1 << i != 0 && !is_faction(i)) {
        names.add(number)?;
    }
    Some(true)
}

/// The half `at` of `numbers`, in the part it belongs to.
fn half(numbers: &Numbers, at: usize) -> u32 {
    let at = at % HALVES;
    (numbers[at / 2] >> (at % 2 * 32)) as u32
}

/// The same for news of `count` words (`news::write`): the script that hears it, and every object it speaks of. A key may
/// begin at any word.
fn news_names(
    names: &mut Few<NAMED>,
    count: usize,
    word: impl Fn(usize) -> Option<u32>,
    world: &impl World,
) -> Option<bool> {
    let long = |at: usize| Some(u64::from(word(at)?) | u64::from(word(at + 1)?) << 32);
    names.add(if word(1)? <= SCRIPTS { long(2)? } else { LINES })?;
    objects_in(names, count, word, world)?;
    Some(true)
}

/// Every object news of `count` words speaks of. None: they can not be said.
fn objects_in(
    names: &mut Few<NAMED>,
    count: usize,
    word: impl Fn(usize) -> Option<u32>,
    world: &impl World,
) -> Option<()> {
    for at in 2..count.checked_sub(1)? {
        let key = u64::from(word(at)?) | u64::from(word(at + 1)?) << 32;
        if key != 0 && world.is_here(key) {
            names.add(key)?;
        }
    }
    Some(())
}

/// The kind of the record of `waits`, `NOT_SAID` when what the news speaks of can not be said, that keeps news of `count`
/// words, which is for those `also` names, from going in front of all that waits; None: it may go. A deal or a lot stands in
/// the way as much as a turn, when it is about anything the news speaks of. What a script wrote into a table of the whole
/// game goes first all the same, for who hears of the one may look at the other, and so do the lines for the players, and
/// what a script did to something: in its next line it says so. An event for whole lists of scripts (`rolls`) stays behind
/// any other event, one for a few scripts behind those for a list they are in.
pub(super) fn in_the_way(
    count: usize,
    word: impl Fn(usize) -> Option<u32>,
    mut also: impl Iterator<Item = u64>,
    waits: impl Iterator<Item = Record>,
    world: &impl World,
) -> Option<u8> {
    let mut names = Few::<NAMED>::new();
    let is_for_lists = word(1) == Some(happened::CODE) && word(happened::LISTS) != Some(0);
    let is_known = objects_in(&mut names, count, word, world).is_some();
    if !is_known || !also.all(|name| names.add(name).is_some()) {
        return Some(NOT_SAID);
    }
    let names = names.get();
    // Most numbers are none of them, and there are many: one look says so.
    let bit = |name: u64| 1u64 << (name & 63);
    let bits = names.iter().fold(0, |bits, &name| bits | bit(name));
    let is_name = |number: u64| bits & bit(number) != 0 && names.contains(&number);
    let mut own_lists = None;
    // The half before, of the same news, and whether the next part begins one.
    let (mut before, mut begins) = (0, true);
    for Record { kind, numbers } in waits {
        if is_news(kind) {
            if begins && !keeps_no_order(half(&numbers, 1)) {
                return Some(kind);
            }
            if begins && half(&numbers, 1) == happened::CODE {
                let lists = half(&numbers, happened::LISTS);
                let mut own = || *own_lists.get_or_insert_with(|| world.lists_with(is_name));
                if is_for_lists || lists != 0 && rolls::is_any(lists, own()) {
                    return Some(kind);
                }
            }
            begins = kind == records::NEWS[1];
            for own in (0..HALVES).map(|at| half(&numbers, at)) {
                if is_name(u64::from(before) | u64::from(own) << 32) {
                    return Some(kind);
                }
                before = own;
            }
            continue;
        }
        begins = true;
        if kind == records::DOING || numbers.iter().any(|&number| is_name(number)) {
            return Some(kind);
        }
        let holds = |home: u64| home != 0 && names.iter().any(|&name| world.lies_in(name, home));
        let is_about = match kind {
            records::QUICK => {
                world.things(&numbers).is_none_or(|(things, _)| things.iter().any(|&thing| holds(thing)))
            }
            kind => pieces::has_one(kind) && holds(numbers[pieces::KEY]),
        };
        if is_about {
            return Some(kind);
        }
    }
    None
}

/// News that begins with `code` is among what `waits`.
pub(super) fn has_news(waits: impl Iterator<Item = Record>, code: u32) -> bool {
    let mut begins = true;
    for Record { kind, numbers } in waits {
        if is_news(kind) && begins && half(&numbers, 1) == code {
            return true;
        }
        begins = kind != records::NEWS[0];
    }
    false
}

/// News that begins with `code` may be passed by what is about others.
const fn keeps_no_order(code: u32) -> bool {
    code <= SCRIPTS
        || matches!(code, happened::CODE | attention::CODE | persons::CODE | budgets::CODE | truths::CODE)
        || code == jams::CODE
}

/// Records of this PC that went by a waiting one,
static WENT: AtomicU64 = AtomicU64::new(0);
/// and the most microseconds one message took.
static US_MAX: AtomicU64 = AtomicU64::new(0);
/// Steps a record without a piece waited, at most.
static WAITED_MAX: AtomicU64 = AtomicU64::new(0);

/// A message took so long to put together.
pub(super) fn count_time(us: u64) {
    US_MAX.fetch_max(us, Relaxed);
}

/// A record of `kind` goes out after so many steps.
pub(super) fn count_wait(kind: u8, steps: u64) {
    if !pieces::has_one(kind) {
        WAITED_MAX.fetch_max(steps, Relaxed);
    }
}

/// The part of the row `PERF_MORE`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_by_went", WENT.load(Relaxed));
    row.u64("sown_by_waited", WAITED_MAX.load(Relaxed));
    row.u64("sown_by_us_max", US_MAX.load(Relaxed));
}
