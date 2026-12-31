//! A TOLD DEED THAT X4 LEAVES UNDONE ON ONE PC SAYS SO. In a record's step every PC has X4 do what the owner told. X4 may do
//! less, or nothing, for a reason that hangs on what this PC has, and most of its functions do not say so, or their answer went
//! nowhere. `wheeled` counts that for a crossing. Here are four more doors where nobody looked (READING of all doors of
//! `records`, 28 Dec; none of the games read so far shows that one of them was left undone):
//! - GOODS (`trade::FIELD`, `trade::STOWED`): X4 puts wares into a hold as far as there is room, and none into a store that is a
//!   wreck. `sown_ud_goods`: it took another amount than was told.
//! - DEATH (`leave::die`): X4 only posts it, and calls it off itself when the thing goes on a rope or into a dock before its time.
//!   For one told for now `ends_stay` keeps X4 from that. A few steps behind that time each is looked at (`Ends`): it has to be gone, or a wreck if it was none before.
//!   `sown_ud_lives`: neither, of deaths told for later; `sown_ud_lives_now`, of those of the record's step.
//! - ORDER (`job_ships`): a ship begins the orders of its job anew. X4 makes none whose parameters it can not work out, and says
//!   nothing. `sown_ud_orders`: the job has orders and the ship none.
//! - OWNER (`doings`): X4 does nothing with what can not be owned, and goes by who sits at the controls. `sown_ud_owner`: the
//!   ship is not whose it was to be. With `sown_do_not` it is counted as well.
//!
//! The goal of all of them is 0. Behind each stand the first one's key and the step (`_key`, `_step`), from the first one on. They
//! are each PC's own: UNLIKE ON TWO PCS IS THE FAULT. Alike on all, X4 did the same everywhere: a hold that was full at the owner
//! too, or a thing its owner's X4 let live as well. Nothing is changed by any of this, it only looks.
//! `sown_ud_looked`: the deaths that were looked at; above 0 the look stands. `sown_ud_put_off`: X4 waits with one for another time
//! than was told, and it is looked at then. `sown_ud_full`: no room for a death, it is not looked at; must be 0.
//! NOT COVERED: a death whose thing is not here in the record's step (`sown_lv_not_here`), and one a turn or a hand-over brings.
//! Whether a ship follows its pilot to another owner in the same step is not read: if not, `sown_ud_owner` is alike and above 0.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate};

use super::events::count;
use super::{ahead, attention, books, fallen, laid_out, leave, orders};

/// Deeds of one kind that X4 left undone here.
pub(super) struct Undone {
    /// So many,
    count: AtomicU64,
    /// and the first one: its key and the step.
    first: [AtomicU64; 2],
}

impl Undone {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self { count: AtomicU64::new(0), first: [const { AtomicU64::new(0) }; 2] }
    }

    /// In step `tick` X4 has done what was told of the one with the key `key`, or not (`is_done`).
    pub(super) fn looks(&self, is_done: bool, key: u64, tick: u64) {
        if !is_done && self.count.fetch_add(1, Relaxed) == 0 {
            self.first.iter().zip([key, tick]).for_each(|(own, word)| own.store(word, Relaxed));
        }
    }

    /// How many, and the first one: its key and the step.
    pub(super) fn all(&self) -> [u64; 3] {
        let [key, tick] = &self.first;
        [&self.count, key, tick].map(|own| own.load(Relaxed))
    }

    /// Another session begins.
    fn forget(&self) {
        self.first.iter().chain([&self.count]).for_each(|own| own.store(0, Relaxed));
    }
}

/// See the top of the file.
static GOODS: Undone = Undone::new();
/// See `GOODS`.
static LIVES: Undone = Undone::new();
/// See `GOODS`.
static LIVES_NOW: Undone = Undone::new();
/// See `GOODS`.
static ORDER: Undone = Undone::new();
/// See `GOODS`.
static OWNER: Undone = Undone::new();
/// See `GOODS`.
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// See `GOODS`.
static PUT_OFF: AtomicU64 = AtomicU64::new(0);
/// See `GOODS`.
static FULL: AtomicU64 = AtomicU64::new(0);

/// A death X4 was asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct End {
    /// Whose; 0: this place is free.
    pub(super) key: u64,
    /// The game time it comes at.
    pub(super) when: f64,
    /// The first step in which that was over; 0: it is to come.
    since: u64,
    /// It was a wreck before.
    was_wreck: bool,
    /// It was told for later.
    pub(super) is_later: bool,
}

impl End {
    /// A free place.
    const NONE: Self = Self { key: 0, when: 0.0, since: 0, was_wreck: false, is_later: false };

    /// The one with the key `key` is to die at the game time `when`.
    pub(super) const fn new(key: u64, when: f64, was_wreck: bool, is_later: bool) -> Self {
        Self { key, when, since: 0, was_wreck, is_later }
    }
}

/// What has become of one that was to die.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Now {
    /// It is not in the world any longer.
    Gone,
    /// It is a wreck.
    Wreck,
    /// It is neither.
    Lives,
    /// X4 waits with its end until this game time.
    Waits(f64),
}

/// So many steps behind its time X4 has done it: it is posted in one step and comes in the next.
pub(super) const STEPS: u64 = 3;
/// More than wait at once: some 6,300 were told for later in 21,600 steps, each for some minutes.
const ROOM: usize = 4096;

/// The deaths that are to come. On the frame thread alone.
pub(super) struct Ends<const N: usize> {
    /// They, in the first `used` places.
    all: [Cell<End>; N],
    /// See `all`.
    used: AtomicUsize,
    /// The game time the first of them comes at, by its bits. 0: not known.
    next: AtomicU64,
}

impl<const N: usize> Ends<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new(End::NONE) }; N], used: AtomicUsize::new(0), next: AtomicU64::new(0) }
    }

    /// The places that have been used.
    fn places(&self) -> &[Cell<End>] {
        &self.all[..self.used.load(Relaxed)]
    }

    /// `end` is to come, and none that was told of the same one before. False: there is no room.
    pub(super) fn add(&self, end: End) -> bool {
        self.lives(end.key);
        let used = self.places().len();
        let place = self.places().iter().position(|own| own.get().key == 0).unwrap_or(used);
        let Some(own) = self.all.get(place) else { return false };
        own.set(end);
        self.used.store(used.max(place + 1), Relaxed);
        self.next.store(0, Relaxed);
        true
    }

    /// The one with the key `key` is not to die any longer.
    pub(super) fn lives(&self, key: u64) {
        self.places().iter().filter(|own| own.get().key == key).for_each(|own| own.set(End::NONE));
    }

    /// Those that were told for the moment, and not for later.
    pub(super) fn now(&self) -> impl Iterator<Item = u64> + '_ {
        self.places().iter().map(Cell::get).filter(|own| own.key != 0 && !own.is_later).map(|own| own.key)
    }

    /// Behind step `tick`, at the game time `now`: `see` says of each whose time was over some steps ago what has become of it,
    /// and `lives` is told of those that live on. How many were looked at, and how many X4 waits with.
    pub(super) fn look(
        &self,
        (tick, now): (u64, f64),
        see: impl Fn(u64) -> Now,
        lives: impl Fn(&End),
    ) -> [u64; 2] {
        let mut done = [0; 2];
        if now < f64::from_bits(self.next.load(Relaxed)) {
            return done;
        }
        let mut next = f64::INFINITY;
        for own in self.places() {
            let mut end = own.get();
            if end.key == 0 {
                continue;
            }
            if end.when <= now {
                if end.since == 0 {
                    end.since = tick;
                }
                if tick >= end.since + STEPS {
                    end = match see(end.key) {
                        Now::Waits(when) if when > now => {
                            done[1] += 1;
                            End { when, since: 0, ..end }
                        }
                        what => {
                            done[0] += 1;
                            if what != Now::Gone && (what != Now::Wreck || end.was_wreck) {
                                lives(&end);
                            }
                            End::NONE
                        }
                    };
                }
                own.set(end);
            }
            if end.key != 0 {
                next = next.min(end.when);
            }
        }
        self.next.store(next.to_bits(), Relaxed);
        done
    }

    /// Another session begins.
    fn forget(&self) {
        self.places().iter().for_each(|own| own.set(End::NONE));
        self.used.store(0, Relaxed);
        self.next.store(0, Relaxed);
    }
}

/// Those of this session.
static ENDS: Ends<ROOM> = Ends::new();

/// X4's mark of a wreck at `component::CREATION_MODE`.
const WRECK: u32 = 1;

/// The live `thing` is a wreck.
pub(super) fn is_wreck(thing: Address) -> bool {
    thing.offset(component::CREATION_MODE).load_plain::<u32>() == WRECK
}

/// Another session begins.
pub(super) fn forget() {
    [&GOODS, &LIVES, &LIVES_NOW, &ORDER, &OWNER].into_iter().for_each(Undone::forget);
    ENDS.forget();
}

/// In a record's step X4 was to put `told` of some ware into the holds of the ship with the key `ship`, and `took` as much.
pub(super) fn goods(ship: u64, told: u32, took: u64) {
    GOODS.looks(took == u64::from(told), ship, gate::tick());
}

/// In a record's step X4 is asked to kill the live `victim`, whose key is `key`, at the game time `when`; `is_later`: some time
/// from now.
pub(super) fn dies(key: u64, victim: Address, when: f64, is_later: bool) {
    if !ENDS.add(End::new(key, when, is_wreck(victim), is_later)) {
        count(&FULL);
    }
}

/// The key of the live `thing`, when a record had X4 end it now and X4 has not come to that yet.
pub(super) fn told_now(thing: Address) -> Option<u64> {
    ENDS.now().find(|&key| leave::here(key) == Some(thing))
}

/// Every PC in the same step: the one with the key `key` went on a rope, and X4 calls its end off.
pub(super) fn stays(key: u64) {
    ENDS.lives(key);
}

/// In a record's step the live `ship`, whose key is `key`, has begun the orders of its job, which has some.
pub(super) fn ordered(key: u64, ship: Address) {
    let has_some = orders::queue(ship).next().is_some() || orders::default_of(ship).is_some();
    ORDER.looks(has_some, key, gate::tick());
}

/// In a record's step a script's action was to give the ship with the key `key` to somebody, and has (`is_done`) or not.
pub(super) fn owns(key: u64, is_done: bool) {
    OWNER.looks(is_done, key, gate::tick());
}

/// What has become of the one with the key `key`. X4 still finds what it has taken out of the world to use it again.
fn what_became(key: u64) -> Now {
    let in_world = |thing: &Address| fallen::lies(attention::chain(*thing), laid_out::is);
    let Some(thing) = leave::here(key).filter(in_world) else { return Now::Gone };
    match books::due(thing, leave::ENDS) {
        Some(when) => Now::Waits(when),
        None if is_wreck(thing) => Now::Wreck,
        None => Now::Lives,
    }
}

/// Every PC behind step `tick`: see `Ends::look`.
pub(super) fn go(tick: u64) {
    let Some(now) = ahead::now() else { return };
    let [looked, put_off] = ENDS.look((tick, now), what_became, |end| {
        let own = if end.is_later { &LIVES } else { &LIVES_NOW };
        own.looks(false, end.key, tick);
    });
    LOOKED.fetch_add(looked, Relaxed);
    PUT_OFF.fetch_add(put_off, Relaxed);
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for ([name, name_key, name_step], own) in [
        (["sown_ud_goods", "sown_ud_goods_key", "sown_ud_goods_step"], &GOODS),
        (["sown_ud_lives", "sown_ud_lives_key", "sown_ud_lives_step"], &LIVES),
        (["sown_ud_lives_now", "sown_ud_lives_now_key", "sown_ud_lives_now_step"], &LIVES_NOW),
        (["sown_ud_orders", "sown_ud_orders_key", "sown_ud_orders_step"], &ORDER),
        (["sown_ud_owner", "sown_ud_owner_key", "sown_ud_owner_step"], &OWNER),
    ] {
        let [all, key, tick] = own.all();
        row.u64(name, all);
        if all != 0 {
            row.hex_u64(name_key, key).u64(name_step, tick);
        }
    }
    row.u64("sown_ud_looked", LOOKED.load(Relaxed));
    row.u64("sown_ud_put_off", PUT_OFF.load(Relaxed)).u64("sown_ud_full", FULL.load(Relaxed));
}
