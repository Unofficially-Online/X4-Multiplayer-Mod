//! A player joins (X4MP_JOIN_NUMBERS, default `1`, `perf::stations`): X4's list of the numbers of orders, trades and what
//! shares them is the same on every PC from the joining one's first step on.
//!
//! The PCs that play keep the list they have come to; the one that joins loads a save, and X4 lays its list anew. Without
//! this module each new order and offer has another number there from then on, and where a script takes the first of two
//! that are alike, it takes another one: for the rest of the round.
//!
//! - Right behind the step of the save (`even`, every PC that plays, the same step): the offers of the applies' last
//!   exchange end, for they are in no save, and the free numbers come in rising order, each with one count of reuse, later
//!   than any given. So the list depends on nothing but which numbers are in use.
//! - The save's package carries how many banks the list has and that count (`word`, in the GATE record's `flags`; 0: a host
//!   without this).
//! - The PC that joins gives what it loads the save's numbers (`filed`), and before its first step puts its free ones in the
//!   same order (`end`).
//!
//! What could not be done is counted in the row JOIN_NUMBERS and changes nothing else: the join goes on as without this.
//! Players who are apart already by an earlier join are brought together by a Resync alone. Where sectors have owners
//! `perf::sector_owner` does all this for its own list, with the same word in the package, and this module nothing.
//! History: docs/native/history/own_numbers.md
use core::ffi::{CStr, c_char};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::universe;
use x4::lockstep::mix;
use x4::{Address, Cell, Row, image};

use super::bank::{
    FIRST, GENERATIONS, LAST, OWN_BANK, UNUSED, USED, bank_of, empty, generation, group, in_use, line_up,
    queue, words,
};
use super::doors::{ACCOUNTS, ORDERS, new_bank};
use super::filed::{self, list_at, with_list, with_map};
use super::{exchange, watch};
use crate::determinism::creation::dead_objects;
use crate::determinism::creation::id_maps::x4_needs::{BANK_ARRAY, BANK_SLOTS, GROUP_FLAGS, INSERTS};
use crate::perf::{sector_owner, switches};

/// The switch.
const SWITCH: &CStr = c"X4MP_JOIN_NUMBERS";
/// Where the universe's record has the player's object.
const PLAYER: usize = 0x230;
/// Of the sums, "X4LNUMBR".
const DOMAIN: u64 = 0x5834_4c4e_554d_4252;

/// What the list was made at the last join: how many banks, the count of reuse.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Even {
    /// The banks all PCs share.
    pub(super) banks: u32,
    /// How often each free number was given before, as X4 counts it.
    pub(super) count: u32,
}

impl Even {
    /// In one word that is never 0.
    pub(super) fn word(self) -> u32 {
        self.banks << 16 | self.count
    }

    /// See `word`; None: a host without this module.
    pub(super) fn of(word: u32) -> Option<Self> {
        (word != 0).then_some(Self { banks: word >> 16, count: word & 0xffff })
    }
}

/// What the list became here, and right behind which step.
static EVEN: Cell<(u64, Option<Even>)> = Cell::new((0, None));
/// What the saving PC's list is, from the package; 0: nothing to do at this load.
static CAME: AtomicU32 = AtomicU32::new(0);
/// How this PC's list came to be: see `fields`.
static STATE: AtomicU32 = AtomicU32::new(NOTHING);
/// Nothing was done.
const NOTHING: u32 = 0;
/// All is as it should be.
const DONE: u32 = 1;
/// Some of what was loaded has not the save's number, or something else has one.
const UNLIKE: u32 = 2;
/// The list could not be put in order, or the offers of the last exchange still stand.
const REFUSED: u32 = 3;
/// X4's code was not as known, or gave no memory: what was loaded has X4's numbers.
const UNREAD: u32 = 4;

/// The switch; where sectors have owners, what each of them told stands in the list too, and `perf::sector_owner::joiners`
/// makes it even.
fn is_on() -> bool {
    if sector_owner::requested() {
        return false;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    text.get(..length) == Some(&b"1"[..])
}

/// How many banks all PCs share in `map`: X4 takes one after the other. The last two are the spare and the own one.
fn banks(map: Address) -> u32 {
    let is_there = |&bank: &u32| bank_of(map, bank * BANK_SLOTS + 1) != 0;
    (0..OWN_BANK as u32 - 1).take_while(is_there).count() as u32
}

/// Put the free shared numbers of `map` into rising order and give them all one count of reuse. `to`: what the saving PC's
/// list was made; None: this PC's own banks and a count later than any that was given. What it was; None: that cannot be,
/// and nothing is changed but for banks more.
pub(super) fn even_out(map: Address, to: Option<Even>, memory: impl Fn() -> usize) -> Option<Even> {
    let mut shared = words(map);
    let there = banks(map);
    let even = to.unwrap_or(Even { banks: there, count: shared[GENERATIONS] + 1 });
    let is_empty =
        |bank: u32| (bank * BANK_SLOTS + 1..=(bank + 1) * BANK_SLOTS).all(|number| !in_use(map, number));
    let fits = (1..OWN_BANK as u32).contains(&even.banks) && (even.banks..there).all(is_empty);
    let count = u16::try_from(even.count).ok().filter(|_| fits)?;
    let word = |bank: u32| map.offset(BANK_ARRAY + bank as usize * 8);
    for bank in there..even.banks {
        let new = Some(memory()).filter(|&new| new != 0)?;
        empty(new);
        word(bank).store_plain::<usize>(new);
    }
    (even.banks..there).for_each(|bank| word(bank).store_plain::<usize>(0));
    [shared[FIRST], shared[LAST], shared[UNUSED], shared[USED]] =
        line_up(map, 1..=even.banks * BANK_SLOTS, Some(count));
    let spare = filed::SPARE_FIRST..filed::SPARE_FIRST + BANK_SLOTS;
    if bank_of(map, filed::SPARE_FIRST) != 0 {
        shared[USED] += spare.filter(|&number| in_use(map, number)).count() as u32;
    }
    shared[GENERATIONS] = even.count;
    map.offset(INSERTS).store_plain(shared);
    Some(even)
}

/// One number for what all PCs have alike of `map`: the shared numbers in use, each with its count of reuse and what X4 says
/// of it (a trade has a bit more), and the free ones as they come.
pub(super) fn sum(map: Address) -> u64 {
    let used = (1..=banks(map) * BANK_SLOTS).filter(|&number| in_use(map, number)).map(|number| {
        let (group, which) = group(map, number);
        let bits = group.offset(GROUP_FLAGS).load_plain::<u32>() >> (0x10 + which * 4) & 0xf;
        u64::from(bits) << 48 | u64::from(generation(map, number)) << 32 | u64::from(number)
    });
    let sum = used.fold(mix(DOMAIN ^ u64::from(banks(map))), |sum, number| mix(sum ^ number));
    let free = queue(map, true).take(words(map)[UNUSED] as usize);
    free.fold(sum, |sum, number| mix(sum ^ (1 << 63 | number)))
}

/// Every PC that plays, right behind step `tick`, before the save for somebody who joins.
fn even(tick: u64) {
    dead_objects::somebody_joins();
    if !is_on() || list_at(ORDERS).is_none() {
        return;
    }
    let universe = image::load_global(&universe::global::INSTANCE);
    let player = if universe.is_null() { 0 } else { universe.offset(PLAYER).load_plain::<usize>() };
    let is_ended = player == 0 || exchange::end_applies(Address::new(player + exchange::WORDS));
    let made = with_map(|map| even_out(map, None, new_bank)).flatten();
    watch::anew();
    EVEN.set((tick, made));
    STATE.store(if made.is_some() && is_ended { DONE } else { REFUSED }, Relaxed);
}

/// For the package of a save made right behind step `tick`.
fn word(tick: u64) -> u32 {
    let (at, even) = EVEN.get();
    even.filter(|_| at == tick).map_or(0, Even::word)
}

/// Before the load of a PC that joins: the package's word.
fn arm(word: u32) {
    let is_to_do = is_on() && word != 0;
    CAME.store(if is_to_do { word } else { 0 }, Relaxed);
    STATE.store(NOTHING, Relaxed);
    if !is_to_do {
        filed::restore();
    } else if !filed::arm() {
        STATE.store(UNREAD, Relaxed);
    }
}

/// The PC that joins has loaded and admitted the save made right behind step `tick`; its first step comes next.
fn end(tick: u64) {
    let Some(came) = Even::of(CAME.swap(0, Relaxed)) else {
        return;
    };
    let Some(is_whole) = filed::end() else {
        STATE.store(UNREAD, Relaxed);
        return;
    };
    let made = with_map(|map| even_out(map, Some(came), new_bank)).flatten();
    watch::anew();
    EVEN.set((tick, made));
    let state = match made {
        None => REFUSED,
        Some(_) if is_whole => DONE,
        Some(_) => UNLIKE,
    };
    STATE.store(state, Relaxed);
}

/// At the gate's stop.
pub(super) fn restore() -> bool {
    CAME.store(0, Relaxed);
    filed::restore()
}

/// The row JOIN_NUMBERS behind its step, on every PC: `state` 0: the switch is off, the host has none, or X4 has no list;
/// 1: done, 2: some of what was loaded has not the save's number, 3: the list could not be put in order, 4: X4's code or
/// memory refused. Then, alike on all PCs: the list's banks, count of reuse, numbers in use, free ones, the next, and
/// `sum` (all 0: X4 has no list). `accounts`: in use:free:next:sum of X4's other list, which nothing here puts in order and
/// nothing in X4 goes by.
fn fields(row: &mut Row<'_>) {
    let (_, even) = EVEN.get();
    let even = even.unwrap_or(Even { banks: 0, count: 0 });
    row.uint("state", STATE.load(Relaxed)).uint("banks", even.banks).uint("count", even.count);
    let (now, sum) = with_map(|map| (words(map), sum(map))).unwrap_or_default();
    row.uint("used", now[USED]).uint("free", now[UNUSED]).uint("next", now[FIRST]).hex_u64("sum", sum);
    let (now, sum) = with_list(ACCOUNTS, |map| (words(map), self::sum(map))).unwrap_or_default();
    row.key("accounts").append_uint(now[USED]).append_text(":").append_uint(now[UNUSED]);
    row.append_text(":").append_uint(now[FIRST]).append_text(":").append_hex_u64(sum);
    filed::fields(row);
}

/// What C calls: session/join/join/saver.h, joiner_load.h and admit.h, x4/id_maps/load.h.
mod to_c {
    use super::{Row, c_char};
    x4::c_api_function! { [] x4own join_even(tick: u64) = super::even(tick) }
    x4::c_api_function! { [] x4own join_word(tick: u64) -> u32 = super::word(tick) }
    x4::c_api_function! { [] x4own join_arm(word: u32) = super::arm(word) }
    x4::c_api_function! { [] x4own join_begin() = super::filed::begin() }
    x4::c_api_function! { [] x4own join_end(tick: u64) = super::end(tick) }
    x4::c_api_function! { [] x4own join_text(out: *mut c_char, room: u32) -> i32 = {
        let mut row = Row::continue_c(out, room as usize);
        super::fields(&mut row);
        row.end()
    } }
}
