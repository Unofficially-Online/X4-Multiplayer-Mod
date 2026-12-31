//! What the ships and stations of an owned sector hold and who has booked there, at every carry, and what a ship holds
//! when it leaves (`pieces`), which every PC takes over, the owner too. The owner's scripts tell
//! their deals (`super`) and every PC does them, so both should be the same everywhere. What is not came in by a door
//! nobody has closed yet: it is counted, the first ones are named, and it is set to the owner's before a script hears of
//! anything and before a ship leaves, so that one leak does not grow into others outside the sector.
//! The offers of a station follow its holds and its bookings by themselves.
//! Between the owner's telling and the step in which that is done every PC may move something there, all in one step: a deal
//! that was told before, the wares due at a station's renewal. Set all the same, the older word took that back on every PC:
//! nobody parted by it, but the wares of a deal could be gone. MEASURED in four games of 0488: what one PC set right was as
//! many as the owner itself took back, row by row: 33 wares and bookings, one of them 608 pieces of ice. So:
//! - Telling and setting look at what X4 counted last, and nothing is made because we look. X4 makes what is due, and has a
//!   module begin that waited, at the moment somebody looks: the owner's telling did that some steps before all others, and
//!   the setting undid it (v3-register, MEASURED: what the people of a station had eaten was back).
//! - The word names the last time X4 made what was due at a station (`Of::updated`). Every PC does that in the same step
//!   (`stock`), so where it is a later one here the word is the older, and the station keeps what it has.
//! - What a record moves is noted, with its place among all records (`through`), and comes on top of the word when it was
//!   done behind the telling. So a leak is healed there, too, and no deal is lost. Bookings a record touched since stay.
//! - A record that starts a deal takes the wares from who sells only. X4 brings them to the buyer later, by an event of its
//!   own that every PC has in the same step (READING, v3-register: 5 seconds, or 25 more, or piece by piece near a player).
//!   That is noted as a record's moves are (`begins`, `over`).
//! Not noted is what the owner's ship had before it was told: ore it dug (`super::FIELD`) is in the word already. A script
//! from outside does not see that ore until all have it (`dug`).
//! `sown_hd_moved` says how many holders kept or added wares, `sown_hd_sum` is one number of what they have then: equal on
//! every PC, or one of them had a leak. `sown_hd_moves` is each PC's own: a deal its script made was booked on the owner's PC
//! before the record. `sown_hd_back` and `sown_hd_wares` are to stay 0: more in the first says that all
//! move something in a way that is not seen here.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::{slice, slice_mut};
use x4::data::{booking, class_id, container, thread_state, trade_cargo_arrived_event, ware, ware_amounts};
use x4::facts::Function;
use x4::{Address, Cell, Row, gate, guard, image, lockstep, registry, require, tls};

use super::deal::{self, Trade};
use super::sites::{self, Site};
use super::{name, number};
use crate::perf::sector_owner::values::{Reader, letters};
use crate::perf::sector_owner::{Decides, asks, carry, decides, dug, leave, local, records, stock};

/// Wares X4's list has room for here: more than there are, for X4 would let go of a list that is too short and take
/// another.
const LIST_ROOM: usize = 4096;
/// Different wares in one ship or station, at most.
pub(super) const WARES_MAX: usize = 256;
/// Bookings at one, at most.
pub(super) const BOOKINGS_MAX: usize = 512;
/// The part of a ware's hidden address that hides its amount.
const HIDES: u32 = 0x7fff_ffff;
/// `booking::MARKS`: buys or sells.
const KINDS: u32 = 3;
/// `booking::MARKS`: planned, for a mission, for the station's own supply.
const SORTS: [u32; 3] = [4, 8, 0x10];
/// A time at or above this one is an end; below it a booking has none.
const NEVER: f64 = -0.9999;
/// The random word's domain, "X4LHOLDS".
const DOMAIN: u64 = 0x5834_4c48_4f4c_4453;
/// The first differences that are named in the row.
const NAMED: usize = 4;
/// Moves by records that are remembered: more than there are between a telling and its record.
const MOVES_MAX: usize = 1 << 12;
/// Holders one record moves something in, at most.
pub(super) const HOLDERS: usize = 4;

/// X4's Container::Update: the container, the game time, 0. It brings what a station makes up to that time.
type UpdateFn = extern "C" fn(Address, f64, u8);
/// See `container::proposed::function::CARGO_AMOUNTS`.
type AmountsFn = extern "C" fn(Address, Address, u8);
/// See `container::proposed::function::FILL_CARGO`.
type FillFn = extern "C" fn(Address, Address, u32, u8, u8, u8) -> u32;
/// See `container::proposed::function::TAKE_CARGO`.
type TakeFn = extern "C" fn(Address, Address, u32, u8, u8) -> u32;
/// See `container::proposed::function::END_BOOKING`.
type EndBookingFn = extern "C" fn(Address, u64);

/// X4's functions this file calls, beside the trade door's own.
const CALLED: [&Function; 5] = [
    &container::proposed::function::UPDATE,
    &container::proposed::function::CARGO_AMOUNTS,
    &container::proposed::function::FILL_CARGO,
    &container::proposed::function::TAKE_CARGO,
    &container::proposed::function::END_BOOKING,
];

/// They were found to be those we know.
static KNOWN: AtomicBool = AtomicBool::new(false);

/// They are those we know: asked in every step, looked at once.
pub(super) fn prepared() -> bool {
    if !KNOWN.load(Relaxed) {
        KNOWN.store(CALLED.into_iter().all(require::pin_ok), Relaxed);
    }
    KNOWN.load(Relaxed)
}

/// Where X4 lists the wares of one ship or station, on the frame thread.
static LIST: [Cell<[u64; 2]>; LIST_ROOM] = [const { Cell::new([0; 2]) }; LIST_ROOM];

/// What is counted.
#[derive(Clone, Copy)]
enum Count {
    /// Ships and stations this PC has told of as the owner,
    Sent,
    /// or has compared with the owner's.
    Compared,
    /// Wares of which there was more or less than at the owner's.
    Wares,
    /// Bookings that were not there, too many or others.
    Bookings,
    /// The owner told of a ship or station that is not in the sector here.
    Missing,
    /// A booking of or for something only one PC has.
    Strangers,
    /// A deal is booked at the owner's that this PC does not have: its order comes with the ship.
    NoDeal,
    /// Still not the owner's afterwards.
    Refused,
    /// What the owner of a ship that leaves had more or less of than when it wrote it down.
    Back,
    /// More wares or bookings than there is room for: left as they are.
    Long,
}

/// How many there are.
const COUNTS: usize = Count::Long as usize + 1;
/// Their names in the row.
pub(super) const NAMES: [&str; COUNTS] = [
    "sown_hd_sent",
    "sown_hd_compared",
    "sown_hd_wares",
    "sown_hd_bookings",
    "sown_hd_missing",
    "sown_hd_strangers",
    "sown_hd_no_deal",
    "sown_hd_refused",
    "sown_hd_back",
    "sown_hd_long",
];
/// See `Count`.
static COUNTERS: [AtomicU64; COUNTS] = [const { AtomicU64::new(0) }; COUNTS];

impl Count {
    /// So many more.
    fn add(self, more: usize) {
        COUNTERS[self as usize].fetch_add(more as u64, Relaxed);
    }
}

/// How much there is of a ware.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Held {
    /// The ware's key.
    pub(super) ware: u64,
    /// How much.
    pub(super) amount: u32,
}

/// What is booked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Booked {
    /// The key of the one that has booked.
    pub(super) who: u64,
    /// The ware's key.
    pub(super) ware: u64,
    /// The name of the trade it is for, 0: booked by hand. Then the trade says the rest, and what follows is 0.
    pub(super) trade: u64,
    /// When it ends by itself, as the bits of a number.
    pub(super) until: u64,
    /// How much.
    pub(super) amount: u32,
    /// See `booking::MARKS`.
    pub(super) marks: u32,
}

impl Booked {
    /// It is the same booking, perhaps with another amount or end.
    fn is(&self, other: &Self) -> bool {
        (self.who, self.ware, self.trade, self.marks) == (other.who, other.ware, other.trade, other.marks)
    }

    /// One number for all of it, at the ship or station `key`.
    fn number(&self, key: u64) -> u64 {
        let small = u64::from(self.marks) << 32 | u64::from(self.amount);
        of_parts(key, &[2, self.who, self.ware, self.trade, self.until, small])
    }

    /// What X4's functions take for the three sorts.
    fn sorts(&self) -> [u8; 3] {
        SORTS.map(|sort| u8::from(self.marks & sort != 0))
    }
}

/// One number for `parts`, at the ship or station `key`.
fn of_parts(key: u64, parts: &[u64]) -> u64 {
    parts.iter().fold(key, |sum, &part| lockstep::mix(sum ^ part))
}

/// What a record did in a ship or station.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Move {
    /// Which record it was (`records::stamp`).
    pub(super) stamp: u64,
    /// The key of the ship or station.
    pub(super) key: u64,
    /// The ware's key; 0: the bookings are others.
    pub(super) ware: u64,
    /// So much came, below 0: went.
    pub(super) by: i64,
}

/// The last moves, in the order they were done.
pub(super) struct Moves<const N: usize> {
    /// Each at its number in a round of so many.
    all: [Cell<Move>; N],
    /// How many there ever were.
    count: AtomicU64,
}

impl<const N: usize> Moves<N> {
    /// None.
    pub(super) const fn new() -> Self {
        const { assert!(N > 0) };
        Self {
            all: [const { Cell::new(Move { stamp: 0, key: 0, ware: 0, by: 0 }) }; N],
            count: AtomicU64::new(0),
        }
    }

    /// None any longer.
    fn clear(&self) {
        self.count.store(0, Relaxed);
    }

    /// One more.
    pub(super) fn add(&self, own: Move) {
        let count = self.count.fetch_add(1, Relaxed);
        self.all[count as usize % N].set(own);
    }

    /// Those done behind `stamp`; None: there may be more than are remembered.
    pub(super) fn since(&self, stamp: u64) -> Option<impl Iterator<Item = Move> + Clone + '_> {
        let count = self.count.load(Relaxed);
        let oldest = self.all[count as usize % N].get();
        let is_whole = count <= N as u64 || oldest.stamp <= stamp;
        let last = (0..count.min(N as u64)).map(move |back| self.all[(count - 1 - back) as usize % N].get());
        is_whole.then(|| last.take_while(move |own| own.stamp > stamp))
    }
}

/// Room for what one ship or station has.
pub(super) struct Of {
    /// When X4 last made there what was due, as the bits of a number; 0: nothing is ever made there.
    pub(super) updated: u64,
    /// The wares.
    wares: [Held; WARES_MAX],
    /// How many.
    wares_count: usize,
    /// The bookings.
    bookings: [Booked; BOOKINGS_MAX],
    /// How many.
    bookings_count: usize,
}

impl Of {
    /// Nothing.
    pub(super) const NOTHING: Self = Self {
        updated: 0,
        wares: [Held { ware: 0, amount: 0 }; WARES_MAX],
        wares_count: 0,
        bookings: [Booked { who: 0, ware: 0, trade: 0, until: 0, amount: 0, marks: 0 }; BOOKINGS_MAX],
        bookings_count: 0,
    };

    /// The wares.
    pub(super) fn wares(&self) -> &[Held] {
        &self.wares[..self.wares_count]
    }

    /// The bookings.
    pub(super) fn bookings(&self) -> &[Booked] {
        &self.bookings[..self.bookings_count]
    }

    /// One ware more; None: no room.
    pub(super) fn ware(&mut self, held: Held) -> Option<()> {
        *self.wares.get_mut(self.wares_count)? = held;
        self.wares_count += 1;
        Some(())
    }

    /// One booking more; None: no room.
    pub(super) fn booking(&mut self, booked: Booked) -> Option<()> {
        *self.bookings.get_mut(self.bookings_count)? = booked;
        self.bookings_count += 1;
        Some(())
    }

    /// One number for all of it, at the ship or station `key`; the order X4 has it in does not matter.
    pub(super) fn sum(&self, key: u64) -> u64 {
        let wares = self.wares().iter().map(|held| of_parts(key, &[1, held.ware, u64::from(held.amount)]));
        let bookings = self.bookings().iter().map(|booked| booked.number(key));
        wares.chain(bookings).fold(lockstep::mix(key), u64::wrapping_add)
    }

    /// What was told with what `moves` did since. None: more than there is room for.
    pub(super) fn goes_on(&mut self, moves: impl Iterator<Item = Move> + Clone) -> Option<()> {
        for (i, own) in moves.clone().enumerate().filter(|(_, own)| own.ware != 0) {
            if moves.clone().take(i).any(|before| before.ware == own.ware) {
                continue; // it is in that one's
            }
            let by: i64 = moves.clone().filter(|other| other.ware == own.ware).map(|other| other.by).sum();
            if !self.wares().iter().any(|held| held.ware == own.ware) {
                self.ware(Held { ware: own.ware, amount: 0 })?;
            }
            let all = &mut self.wares[..self.wares_count];
            for held in all.iter_mut().filter(|held| held.ware == own.ware) {
                held.amount = (i64::from(held.amount) + by).clamp(0, i64::from(u32::MAX)) as u32;
            }
        }
        Some(())
    }

    /// X4 has made what was due there since `told` was read. The other way round is none that all PCs did, but a leak: the
    /// word goes then.
    pub(super) fn is_later(&self, told: &Self) -> bool {
        f64::from_bits(self.updated) > f64::from_bits(told.updated)
    }

    /// It has the same bookings as `other`.
    fn books_as(&mut self, other: &Self) {
        (self.bookings, self.bookings_count) = (other.bookings, other.bookings_count);
    }

    /// What has ended by itself at the game time `now` is no longer booked, nor what is for a trade that `is_done`.
    pub(super) fn is_now(&mut self, now: f64, is_done: impl Fn(u64) -> bool) {
        let mut stays = 0;
        for i in 0..self.bookings_count {
            let own = self.bookings[i];
            let goes = if own.trade == 0 { is_over(own.until, now) } else { is_done(own.trade) };
            if !goes {
                self.bookings[stays] = own;
                stays += 1;
            }
        }
        self.bookings_count = stays;
    }

    /// Read what the live `container` has, as X4 counted it last: nothing is made because we ask. None: more than there is
    /// room for, or a ware without a name.
    fn read(&mut self, container: Address) -> Option<()> {
        (self.wares_count, self.bookings_count) = (0, 0);
        let makes = stock::is_common(container);
        self.updated =
            if makes { container.offset(container::LAST_UPDATE_TIME).load_plain::<u64>() } else { 0 };
        amounts_of(container, |held| self.ware(held))?;
        bookings_of(container, |booked| self.booking(booked))
    }

    /// Write it as told of the ship or station `key`; None: `out` is full.
    pub(super) fn write(&self, key: u64, out: &mut Out<'_>) -> Option<()> {
        out.long(key)?;
        out.long(self.updated)?;
        out.word(self.wares_count as u32)?;
        out.word(self.bookings_count as u32)?;
        for held in self.wares() {
            out.long(held.ware)?;
            out.word(held.amount)?;
        }
        for booked in self.bookings() {
            for long in [booked.who, booked.ware, booked.trade, booked.until] {
                out.long(long)?;
            }
            out.word(booked.amount)?;
            out.word(booked.marks)?;
        }
        Some(())
    }

    /// Take the next one of `from`; its key, None when the bytes are not whole.
    pub(super) fn take(&mut self, from: &mut Reader<'_>) -> Option<u64> {
        (self.wares_count, self.bookings_count) = (0, 0);
        let key = from.long()?;
        self.updated = from.long()?;
        let [wares, bookings] = [from.word()?, from.word()?];
        for _ in 0..wares {
            self.ware(Held { ware: from.long()?, amount: from.word()? })?;
        }
        for _ in 0..bookings {
            let [who, ware, trade, until] = [from.long()?, from.long()?, from.long()?, from.long()?];
            self.booking(Booked { who, ware, trade, until, amount: from.word()?, marks: from.word()? })?;
        }
        Some(key)
    }
}

/// Bytes written one after the other.
pub(super) struct Out<'a> {
    /// The room.
    pub(super) room: &'a mut [u8],
    /// Bytes written.
    pub(super) used: usize,
}

impl Out<'_> {
    /// One word; None: no room.
    fn word(&mut self, word: u32) -> Option<()> {
        let end = self.used + size_of::<u32>();
        self.room.get_mut(self.used..end)?.copy_from_slice(&word.to_le_bytes());
        self.used = end;
        Some(())
    }

    /// Two words.
    fn long(&mut self, long: u64) -> Option<()> {
        self.word(long as u32)?;
        self.word((long >> 32) as u32)
    }
}

/// How much `own` is of all wares together.
pub(super) fn all_of(own: &[Held]) -> i64 {
    own.iter().map(|held| i64::from(held.amount)).sum()
}

/// `each` ware that `own` has more or less of than `told`: its key, how much there is, how much there should be. What is
/// too much comes first, so that there is room for what is missing.
pub(super) fn wares_apart(own: &[Held], told: &[Held], mut each: impl FnMut(u64, u32, u32)) {
    let amount_in =
        |all: &[Held], ware: u64| all.iter().find(|held| held.ware == ware).map_or(0, |held| held.amount);
    for held in own {
        let wanted = amount_in(told, held.ware);
        if wanted < held.amount {
            each(held.ware, held.amount, wanted);
        }
    }
    for wanted in told {
        let held = amount_in(own, wanted.ware);
        if held < wanted.amount {
            each(wanted.ware, held, wanted.amount);
        }
    }
}

/// `each` booking that is to go (false) or to be there as it says (true).
pub(super) fn bookings_apart(own: &[Booked], told: &[Booked], mut each: impl FnMut(&Booked, bool)) {
    for booked in own.iter().filter(|booked| !told.iter().any(|wanted| wanted.is(booked))) {
        each(booked, false);
    }
    for wanted in told.iter().filter(|&wanted| !own.contains(wanted)) {
        each(wanted, true);
    }
}

/// The game time of the frame thread.
fn now() -> f64 {
    tls::x4_block().offset(thread_state::GAME_TIME).load_plain::<f64>()
}

/// X4 makes the wares that are due in the live `container` since it looked last.
pub(super) fn bring_up_to_date(container: Address) {
    container::proposed::function::UPDATE.as_c_fn::<UpdateFn>()(container, now(), 0);
}

/// A number made of what lies in the holds of the live `container`, in any order. X4 is asked once for all of it: until now
/// it was asked for each ware there is, and each time it wants to know whether it is the user interface that asks. MEASURED
/// (hl85-share, s85-busy): 1,260 such questions a step and more, for two or three ships and stations.
pub(super) fn cargo(container: Address) -> u64 {
    let mut mark = 1u64;
    let is_all = amounts_of(container, |held| {
        mark = mark.wrapping_add(lockstep::mix(lockstep::mix(held.ware) ^ u64::from(held.amount)));
        Some(())
    });
    if is_all.is_some() { mark } else { !mark }
}

/// A booking whose end is `until`, as the bits of a number, is over at the game time `now`.
fn is_over(until: u64, now: f64) -> bool {
    (NEVER..now).contains(&f64::from_bits(until))
}

/// The wares in the holds of the live `container`, by their keys, as X4 counted them last: nothing is made because somebody
/// asks. None when `each` says so or a ware has no name.
fn amounts_of(container: Address, mut each: impl FnMut(Held) -> Option<()>) -> Option<()> {
    const WORDS: usize = ware_amounts::proposed::SIZE as usize / size_of::<u64>();
    let mut list = [0u64; WORDS];
    list[0] = LIST.as_ptr() as u64;
    list[ware_amounts::proposed::ROOM / size_of::<u64>()] = LIST_ROOM as u64;
    let at = Address::new(list.as_mut_ptr() as usize);
    container::proposed::function::CARGO_AMOUNTS.as_c_fn::<AmountsFn>()(container, at, 1);
    let count = at.offset(ware_amounts::proposed::COUNT).load_plain::<usize>();
    LIST.get(..count)?.iter().try_for_each(|entry| {
        let [hidden, amount] = entry.get();
        let ware = Address::new(hidden as usize ^ entry.as_ptr() as usize);
        each(Held { ware: deal::ware_key(ware)?, amount: amount as u32 ^ hidden as u32 & HIDES })
    })
}

/// The same for others: each ware's key and how much of it there is.
pub(in crate::perf::sector_owner) fn wares_in(
    container: Address,
    mut each: impl FnMut(u64, u32) -> Option<()>,
) -> Option<()> {
    amounts_of(container, |held| each(held.ware, held.amount))
}

/// What stands in the live `container`'s list of bookings, as X4 reads it: what has ended by itself, or whose trade or
/// container is gone, is no longer booked. None when `each` says so.
fn bookings_of(container: Address, mut each: impl FnMut(Booked) -> Option<()>) -> Option<()> {
    let now = now();
    for entry in entries(container) {
        let word = |at: usize| entry.offset(at).load_plain::<u64>();
        let until = word(booking::proposed::UNTIL);
        let own = word(booking::proposed::TRADE);
        let who = word(booking::proposed::WHO);
        if is_over(until, now) || own != 0 && Trade::find(own).is_none() || registry::find(who).is_none() {
            continue;
        }
        let trade = if own == 0 { Some(0) } else { name(own) };
        let ware = deal::ware_key(Address::new(word(booking::proposed::WARE) as usize))?;
        let Some((who, trade)) = leave::key_of(who).zip(trade) else {
            Count::Strangers.add(1);
            continue;
        };
        let by_hand = Booked {
            who,
            ware,
            trade,
            until,
            amount: entry.offset(booking::proposed::AMOUNT).load_plain::<u32>(),
            marks: entry.offset(booking::proposed::MARKS).load_plain::<u32>(),
        };
        each(if trade == 0 { by_hand } else { Booked { until: 0, amount: 0, marks: 0, ..by_hand } })?;
    }
    Some(())
}

/// The entries of the live `container`'s list of bookings.
fn entries(container: Address) -> impl Iterator<Item = Address> {
    let [first, end] = container.offset(container::proposed::BOOKINGS).load_plain::<[usize; 2]>();
    (first..end).step_by(booking::proposed::SIZE as usize).map(Address::new)
}

/// What is booked at the live `container`, for the log of a test: four short numbers in one, each made of all its bookings in
/// any order. From the top: who booked which ware for which trade; how much X4 counts for it, which is what the trade is about
/// now; the marks of the booking and of the trade (READING, 0x4126d0: a sale whose goods are there counts for nothing); and
/// when it ends. Nothing else of this is in any row: MEASURED in rs-H-0534 and rs-I-0534, four stations offered other amounts
/// on one PC for one renewal or some, with their holds, their prices' lists and their supplies alike.
pub(super) fn booked(container: Address) -> u64 {
    entries(container).fold(0, |all, entry| {
        let word = |at: usize| entry.offset(at).load_plain::<u64>();
        let half = |at: usize| u64::from(entry.offset(at).load_plain::<u32>());
        let who = leave::key_of(word(booking::proposed::WHO)).unwrap_or(1);
        let ware = deal::ware_key(Address::new(word(booking::proposed::WARE) as usize)).unwrap_or(1);
        let number = word(booking::proposed::TRADE);
        let trade = if number == 0 { 0 } else { name(number).unwrap_or(1) };
        let terms = Trade::find(number).filter(|_| number != 0).and_then(Trade::terms);
        let amount = terms.as_ref().map_or(half(booking::proposed::AMOUNT), |own| own.amount.into());
        let marks = half(booking::proposed::MARKS) << 32 | terms.map_or(0, |own| own.marks.into());
        let of = |what: u64| u64::from(lockstep::seed(who, ware, trade, what, 0, 0) as u16);
        let more = [0, amount, marks, word(booking::proposed::UNTIL)];
        deal::short_sums(all, more.into_iter().fold(0, |all, what| all << 16 | of(what)))
    })
}

/// Something is booked at the live `side` for this PC's trade `number`.
pub(super) fn is_booked(side: Address, number: u64) -> bool {
    let container = container_of(deal::runtime(side));
    let is_for_it = |entry: Address| entry.offset(booking::proposed::TRADE).load_plain::<u64>() == number;
    container.is_some_and(|own| entries(own).any(is_for_it))
}

/// The live object with runtime ID `runtime` when it is a ship, a station or what else has holds.
fn container_of(runtime: u64) -> Option<Address> {
    let object = registry::find(runtime).map(Address::of)?;
    object.component()?.is_class(class_id::proposed::CONTAINER as i32)?.then_some(object)
}

/// Do `work` between two steps, without a trace in what all PCs share: X4's random word is as before afterwards, and what
/// X4 makes has numbers of this PC's own. `work` gets a function that gives a container, by its key, a random word of its
/// own, the same on every PC: looking at a station brings what it makes up to date, on the owner and on the others.
fn beside<R: Default>(work: impl FnOnce(&dyn Fn(u64)) -> R) -> R {
    let block = tls::x4_block();
    if block.is_null() || !gate::on_frame_thread() {
        return R::default();
    }
    let word = block.offset(thread_state::RNG_STATE);
    let before = word.load_plain::<u64>();
    let as_is = leave::is_as_is();
    carry(true);
    guard::finally(
        || work(&|key| word.store_plain::<u64>(lockstep::seed(DOMAIN, gate::tick(), key, 0, 0, 0))),
        || {
            word.store_plain::<u64>(before);
            carry(false);
            leave::as_is(as_is);
        },
    )
}

/// The owner of a ship that leaves: what the objects `runtimes` hold and what is booked there, into `out`; the bytes,
/// None when `out` is too small.
pub(crate) fn write(runtimes: &[u64], out: &mut [u8]) -> Option<usize> {
    beside(|draw| send(runtimes, out, draw))
}

/// Every PC, the ship's owner (`own`) too: set what `bytes` of `write` say. False: they are not whole.
pub(crate) fn set(bytes: &[u8], own: bool) -> bool {
    set_in(bytes, own, |_| true)
}

/// The same for the objects `is_in` says yes to.
pub(in crate::perf::sector_owner) fn set_in(
    bytes: &[u8],
    own: bool,
    is_in: impl Fn(Address) -> bool,
) -> bool {
    beside(|draw| set_all(bytes, draw, is_in, own))
}

/// The live object with this runtime ID has holds.
pub(in crate::perf::sector_owner) fn is_holder(runtime: u64) -> bool {
    container_of(runtime).is_some()
}

/// Every PC in the same step: one number for what all the objects `runtimes` hold and what is booked there, and how many of
/// them there are. One with more than there is room for counts by its key alone.
pub(in crate::perf::sector_owner) fn sum(runtimes: impl Iterator<Item = u64>) -> (u64, u64) {
    beside(|draw| {
        let mut of = Of::NOTHING;
        let (mut sum, mut seen) = (0u64, 0);
        for runtime in runtimes {
            let Some((container, key)) = container_of(runtime).zip(leave::key_with_drones(runtime)) else {
                continue;
            };
            draw(key);
            bring_up_to_date(container);
            if of.read(container).is_none() {
                Count::Long.add(1);
                of = Of::NOTHING;
            }
            sum = sum.wrapping_add(of.sum(key));
            seen += 1;
        }
        (sum, seen)
    })
}

/// The object lies in a sector another PC decides for.
fn is_elsewhere(object: Address) -> bool {
    decides(local::sector_key(object.value())) == Decides::Elsewhere
}

/// The owner: what the objects `runtimes` hold and what is booked there, into `out`. The bytes, None when `out` is too
/// small.
fn send(runtimes: &[u64], out: &mut [u8], draw: &dyn Fn(u64)) -> Option<usize> {
    let mut out = Out { room: out, used: 0 };
    out.long(records::stamp())?;
    let mut of = Of::NOTHING;
    for &runtime in runtimes {
        let Some((container, key)) = container_of(runtime).zip(leave::key_with_drones(runtime)) else {
            continue;
        };
        draw(key);
        if of.read(container).is_none() {
            Count::Long.add(1);
            continue;
        }
        of.write(key, &mut out)?;
        Count::Sent.add(1);
    }
    Some(out.used)
}

/// What the last records moved, the same on every PC.
static MOVES: Moves<MOVES_MAX> = Moves::new();
/// Holders that kept or added something: the same on every PC.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// One number of what they have then, in whatever order.
static MOVED_SUM: AtomicU64 = AtomicU64::new(0);
/// Words older than all moves that are remembered: their holders kept what they had. To stay 0.
static FULL: AtomicU64 = AtomicU64::new(0);

/// What one holder has before a record is done.
#[derive(Clone, Copy)]
struct Before {
    /// Its key; 0: none, or it is not here.
    key: u64,
    /// The wares.
    wares: [Held; WARES_MAX],
    /// How many.
    count: usize,
    /// One number of its bookings, in any order.
    booked: u64,
}

impl Before {
    /// Nobody.
    const NOBODY: Self =
        Self { key: 0, wares: [Held { ware: 0, amount: 0 }; WARES_MAX], count: 0, booked: 0 };

    /// What the holder with the key `key` has now, when it is none of those `before` it.
    fn of(before: &[u64], key: u64) -> Self {
        let mut own = Self::NOBODY;
        if key != 0 && !before.contains(&key) {
            _ = own.read(key);
        }
        own
    }

    /// What the holder with the key `key` has now. None: it is not here, or has more than there is room for.
    fn read(&mut self, key: u64) -> Option<()> {
        *self = Self { key: 0, count: 0, booked: 0, ..*self };
        let container = container_of(leave::runtime_of(key))?;
        amounts_of(container, |held| {
            *self.wares.get_mut(self.count)? = held;
            self.count += 1;
            Some(())
        })?;
        bookings_of(container, |booked| {
            self.booked = self.booked.wrapping_add(booked.number(0));
            Some(())
        })?;
        self.key = key;
        Some(())
    }

    /// How much more of all wares together it has now; 0: it is nobody, or not here any longer.
    fn more(&self) -> i64 {
        let mut now = Self::NOBODY;
        match (self.key != 0).then(|| now.read(self.key)).flatten() {
            Some(()) => all_of(&now.wares[..now.count]) - all_of(&self.wares[..self.count]),
            None => 0,
        }
    }

    /// Note what a record did there since.
    fn note(&self) {
        let mut now = Self::NOBODY;
        if self.key == 0 || now.read(self.key).is_none() {
            return;
        }
        let (stamp, key) = (records::stamp(), self.key);
        wares_apart(&self.wares[..self.count], &now.wares[..now.count], |ware, before, after| {
            MOVES.add(Move { stamp, key, ware, by: i64::from(after) - i64::from(before) });
        });
        if self.booked != now.booked {
            MOVES.add(Move { stamp, key, ware: 0, by: 0 });
        }
    }
}

/// Moves are noted now, by another one around this.
static IS_NOTING: AtomicBool = AtomicBool::new(false);

/// Every PC, in a record or in an event of X4's: `work` may move something in the holders with these keys, 0: nobody. What it
/// does there is noted.
pub(in crate::perf::sector_owner) fn through<R: Default>(
    keys: [u64; HOLDERS],
    work: impl FnOnce() -> R,
) -> R {
    if IS_NOTING.load(Relaxed) || keys == [0; HOLDERS] { work() } else { noted(keys, work) }
}

/// See `through`: apart from it, for it needs much room, and most events pass there.
#[inline(never)]
fn noted<R: Default>(keys: [u64; HOLDERS], work: impl FnOnce() -> R) -> R {
    let before: [Before; HOLDERS] = core::array::from_fn(|i| Before::of(&keys[..i], keys[i]));
    IS_NOTING.store(true, Relaxed);
    let result = guard::finally(work, || IS_NOTING.store(false, Relaxed));
    before.iter().for_each(Before::note);
    result
}

/// The event that brings a deal's wares and is delivered now; 0: none.
static ARRIVES: AtomicUsize = AtomicUsize::new(0);
/// What those had before it whom it is about: who has the event, who sells, who buys.
static BEFORE: [Cell<Before>; 3] = [const { Cell::new(Before::NOBODY) }; 3];
/// For the log of a test, beside `BEFORE`: the number here of the trade that event is about, how much it brings, and how much
/// of the trade was to come and had come before it.
static ABOUT: Cell<[u64; 4]> = Cell::new([0; 4]);

/// X4 delivers `event` of `source` from now on, as every PC does in this step. One that brings a deal's wares moves something
/// in who buys. It comes before all records of the gap behind this step, and so it is noted (`records::stamp`).
pub(in crate::perf::sector_owner) fn begins(event: usize, source: usize) {
    let table = image::address(trade_cargo_arrived_event::global::VTABLE.rva).value();
    let own = Address::new(event);
    if source != 0
        && own.read::<usize>() == Some(table)
        && crate::perf::sector_owner::requested()
        && !IS_NOTING.load(Relaxed)
    {
        arrives(own, source);
        ARRIVES.store(event, Relaxed);
        IS_NOTING.store(true, Relaxed);
    }
}

/// The delivery of `event` is over.
pub(in crate::perf::sector_owner) fn over(event: usize) {
    if event != 0 && ARRIVES.load(Relaxed) == event {
        ARRIVES.store(0, Relaxed);
        IS_NOTING.store(false, Relaxed);
        arrived();
    }
}

/// See `begins`: apart from it, for it needs much room, and every event passes there.
#[inline(never)]
fn arrives(event: Address, source: usize) {
    let number = event.offset(trade_cargo_arrived_event::TRADE).load_plain::<u64>();
    let trade = Trade::find(number);
    if asks::wanted() {
        let brings = event.offset(trade_cargo_arrived_event::AMOUNT).load_plain::<u32>();
        let [to_come, come] = trade.map_or([0; 2], Trade::amounts);
        ABOUT.set([number, brings.into(), to_come.into(), come.into()]);
    }
    let [seller, buyer] = trade.and_then(Trade::terms).map_or([0; 2], |own| own.parties);
    let whose = leave::key_of(deal::runtime(Address::new(source))).unwrap_or(0);
    let keys = [whose, seller, buyer];
    for (i, kept) in BEFORE.iter().enumerate() {
        kept.set(Before::of(&keys[..i], keys[i]));
    }
}

/// See `over` and `arrives`.
#[inline(never)]
fn arrived() {
    BEFORE.iter().for_each(|kept| kept.get().note());
    if asks::wanted() {
        note_goods();
    }
}

/// For the log of a test: goods came in a sector every PC works out. `*` and the key of who had the event; then how much it
/// brings and the trade's name, and in words how much more of all wares who had it, who sells and who buys have since, how much
/// was to come and had come before, how far the trade is (1: it runs, 2: it is done, 0: neither), and whether this PC has it.
/// MEASURED (test-asks-0514 and -0515): in a sector that had opened the goods of a deal came on one PC alone, and the log said
/// so by the ship's order, 800 steps later.
fn note_goods() {
    let key = BEFORE[0].get().key;
    let is_everybodys = |own: Address| decides(local::sector_key(own.value())) == Decides::Everyone;
    if !deal::object(key).is_some_and(is_everybodys) {
        return;
    }
    let [number, brings, to_come, come] = ABOUT.get();
    let [whose, seller, buyer] = BEFORE.each_ref().map(|kept| kept.get().more().cast_unsigned());
    let trade = Trade::find(number);
    let course = match trade.map(Trade::course) {
        Some(deal::Course::UnderWay) => 1,
        Some(deal::Course::Done) => 2,
        _ => 0,
    };
    let words = [whose, seller, buyer, to_come, come, course, trade.is_some().into(), 0];
    asks::of_words(b'*', key, brings as u32, name(number).unwrap_or(1), words, asks::NAMED);
}

/// The keys of what has holds around the live `part` of a station, the nearest first.
pub(in crate::perf::sector_owner) fn around(part: Address) -> [u64; HOLDERS] {
    let mut keys = [0; HOLDERS];
    let holders = stock::upwards(part).map(deal::runtime).filter(|&own| container_of(own).is_some());
    for (to, own) in keys.iter_mut().zip(holders) {
        *to = leave::key_of(own).unwrap_or(0);
    }
    keys
}

/// Set what the owner's bytes say for every container `is_meant` says yes to; `is_own`: on the owner itself. False: they
/// are not whole.
fn set_all(bytes: &[u8], draw: &dyn Fn(u64), is_meant: impl Fn(Address) -> bool, is_own: bool) -> bool {
    let mut from = Reader(bytes);
    if from.0.is_empty() {
        return true;
    }
    let Some(stamp) = from.long() else { return false };
    let [mut told, mut own] = [Of::NOTHING; 2];
    while !from.0.is_empty() {
        let Some(key) = told.take(&mut from) else {
            return false;
        };
        let here = |&object: &Address| container_of(deal::runtime(object)).is_some();
        let Some(container) = deal::object(key).filter(here) else {
            Count::Missing.add(1);
            continue;
        };
        if !is_meant(container) {
            continue;
        }
        draw(key);
        set_one(container, (key, stamp), &mut told, &mut own, is_own);
    }
    true
}

/// The holder `key` has what `of` says though something else, or less, was told of it.
fn has_moved(key: u64, of: &Of) {
    MOVED.fetch_add(1, Relaxed);
    MOVED_SUM.fetch_add(of.sum(key), Relaxed);
}

/// Make the live `container` with the key `key` hold what was `told` with the record `stamp`, and what was done since; `own`
/// is room. `is_own`: this PC told it some steps ago, so a difference is no leak.
fn set_one(container: Address, (key, stamp): (u64, u64), told: &mut Of, own: &mut Of, is_own: bool) {
    if own.read(container).is_none() {
        return Count::Long.add(1);
    }
    let Some(moves) = MOVES.since(stamp) else {
        FULL.fetch_add(1, Relaxed);
        return has_moved(key, own);
    };
    if own.is_later(told) {
        return has_moved(key, own);
    }
    // A trade this PC had, and X4 has let go of. One it never had is a leak, and counted.
    told.is_now(now(), |trade| number(trade).is_some_and(|own| Trade::find(own).is_none()));
    let moves = moves.filter(|own| own.key == key);
    if told.goes_on(moves.clone()).is_none() {
        return Count::Long.add(1);
    }
    if moves.clone().any(|own| own.ware == 0) {
        told.books_as(own);
    }
    if moves.clone().any(|own| own.ware != 0) {
        has_moved(key, told);
    }
    Count::Compared.add(1);
    let mut apart = 0;
    wares_apart(own.wares(), told.wares(), |ware, there, wanted| {
        apart += 1;
        if !is_own {
            note([key, ware, u64::from(there), u64::from(wanted)]);
        } else if there > wanted {
            dug::taken_back(key, ware);
        }
        set_ware(container, ware, there, wanted);
    });
    let mut others = 0;
    bookings_apart(own.bookings(), told.bookings(), |booked, wanted| {
        others += 1;
        if !is_own {
            note([key, booked.ware, u64::MAX, u64::from(wanted)]);
        }
        if wanted {
            book(container, booked);
        } else {
            unbook(container, booked);
        }
    });
    if is_own {
        Count::Back.add(apart + others);
    } else {
        Count::Wares.add(apart);
        Count::Bookings.add(others);
    }
    if apart + others == 0 {
        return;
    }
    if own.read(container).is_some() {
        let mut left = 0;
        wares_apart(own.wares(), told.wares(), |_, _, _| left += 1);
        bookings_apart(own.bookings(), told.bookings(), |_, _| left += 1);
        Count::Refused.add(left);
    }
}

/// Of the ware `ware` there is `there`, and is to be `wanted`.
fn set_ware(container: Address, ware: u64, there: u32, wanted: u32) {
    let Some(ware) = deal::ware_of(ware) else {
        return;
    };
    if wanted < there {
        let take = container::proposed::function::TAKE_CARGO.as_c_fn::<TakeFn>();
        take(container, ware, there - wanted, 0, 0);
    } else {
        let fill = container::proposed::function::FILL_CARGO.as_c_fn::<FillFn>();
        fill(container, ware, wanted - there, 0, 0, 0);
    }
}

/// Book `wanted` at the live `station`, in place of the same booking with another amount or end.
fn book(station: Address, wanted: &Booked) {
    let who = leave::runtime_of(wanted.who);
    if wanted.trade != 0 {
        match number(wanted.trade).filter(|&own| Trade::find(own).is_some()) {
            Some(own) => sites::original::<sites::BookFn>(Site::Book)(station, own, who),
            None => Count::NoDeal.add(1),
        }
        return;
    }
    let Some(ware) = deal::ware_of(wanted.ware) else {
        return;
    };
    let kinds = wanted.marks & KINDS;
    let kinds = Address::new(core::ptr::from_ref(&kinds) as usize);
    let [planned, mission, supply] = wanted.sorts();
    let reserve = sites::original::<sites::ReserveFn>(Site::Reserve);
    let long = f64::from_bits(wanted.until) - now();
    reserve(station, kinds, who, ware, wanted.amount, long, 1, planned, mission, supply);
    // To the bit the owner's: X4 adds the time from now on to now.
    let ours = entries(station).find(|entry| {
        entry.offset(booking::proposed::TRADE).load_plain::<u64>() == 0
            && entry.offset(booking::proposed::WHO).load_plain::<u64>() == who
            && entry.offset(booking::proposed::WARE).load_plain::<Address>() == ware
            && entry.offset(booking::proposed::MARKS).load_plain::<u32>() == wanted.marks
    });
    if let Some(entry) = ours {
        entry.offset(booking::proposed::UNTIL).store_plain::<u64>(wanted.until);
    }
}

/// `booked` is so no longer at the live `station`.
fn unbook(station: Address, booked: &Booked) {
    if booked.trade != 0 {
        if let Some(own) = number(booked.trade) {
            container::proposed::function::END_BOOKING.as_c_fn::<EndBookingFn>()(station, own);
        }
        return;
    }
    let Some(ware) = deal::ware_of(booked.ware) else {
        return;
    };
    let kinds = booked.marks & KINDS;
    let kinds = Address::new(core::ptr::from_ref(&kinds) as usize);
    let [planned, mission, supply] = booked.sorts();
    let unreserve = sites::original::<sites::UnreserveFn>(Site::Unreserve);
    unreserve(station, kinds, leave::runtime_of(booked.who), ware, 0, planned, mission, supply);
}

/// The first differences of the session: the container's key, the ware's, how much there was (all ones: a booking), how
/// much there should be (a booking: 0 to go, 1 to be there).
static FIRST: [Cell<[u64; 4]>; NAMED] = [const { Cell::new([0; 4]) }; NAMED];
/// How many are noted.
static NOTED: AtomicUsize = AtomicUsize::new(0);

/// Note a difference while there is room.
fn note(difference: [u64; 4]) {
    let noted = NOTED.load(Relaxed);
    if let Some(first) = FIRST.get(noted) {
        first.set(difference);
        NOTED.store(noted + 1, Relaxed);
    }
}

/// Another session begins.
pub(super) fn forget() {
    NOTED.store(0, Relaxed);
    ARRIVES.store(0, Relaxed);
    IS_NOTING.store(false, Relaxed);
    MOVES.clear();
    [&MOVED, &MOVED_SUM, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What C asks (session/own_snap/own_snap.h, ops 17 and 18).
mod to_c {
    x4::c_api_function! { [] x4sown holds_send(runtimes: *const u64, count: usize, out: *mut u8, room: usize) -> i64 =
    super::beside(|draw| super::send(super::slice(runtimes, count), super::slice_mut(out, room), draw))
        .map_or(-1, |bytes| bytes as i64) }
    x4::c_api_function! { [] x4sown holds_set(bytes: *const u8, length: usize) -> i32 =
    i32::from(super::beside(|draw| super::set_all(super::slice(bytes, length), draw, super::is_elsewhere, false))) }
    x4::c_api_function! { [] x4sown holds_count(which: usize) -> u64 =
    super::COUNTERS.get(which).map_or(0, |counter| counter.load(super::Relaxed)) }
}

/// The part of the `PERF_UNLIKE` row: the same on every PC, but the first.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_hd_moves", MOVES.count.load(Relaxed));
    row.u64("sown_hd_moved", MOVED.load(Relaxed));
    row.hex64("sown_hd_sum", MOVED_SUM.load(Relaxed));
    row.u64("sown_hd_full", FULL.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, counter) in NAMES.iter().zip(&COUNTERS) {
        row.u64(name, counter.load(Relaxed));
    }
    let noted = NOTED.load(Relaxed);
    if noted == 0 {
        return;
    }
    row.key("sown_hd_first");
    for (i, first) in FIRST.iter().take(noted).enumerate() {
        let [key, ware, there, wanted] = first.get();
        if i > 0 {
            row.append_char(b'+');
        }
        row.append_hex_u64(key).append_char(b':');
        match deal::ware_of(ware).and_then(|ware| letters(ware, ware::ID)) {
            Some(name) => row.append_chars(name.bytes()),
            None => row.append_hex_u64(ware),
        };
        row.append_char(b':');
        if there == u64::MAX {
            row.append_char(b'b');
        } else {
            row.append_u64(there);
        }
        row.append_char(b':').append_u64(wanted);
    }
}
