//! Whom the radar of a player's ship has seen, for the scripts every PC runs. X4 tells a mission script each time such a radar
//! has looked around, and the script counts whom it sees: the one by which a crew learns takes the stations and gates its
//! player does not know yet (READING). Of a ship in a sector one PC works out for all, that PC tells the event, and all scripts
//! hear it in one step. But then each PC counted on its own radar, and those see different things: the ships are at their right
//! places on the owner's PC alone, and so is the one that looks.
//! MEASURED (hl07-near, step 3,362): the owner had said that the question in front of the count is true (`truths`), so every PC
//! checked the script again. On PC 2 its radar had a station or gate that was new, on PC 1 it had none: one script more began on
//! PC 2, with a number all PCs count together, and in the next step they were apart.
//!
//! So the event brings whom the radar saw then (`events`), and every PC keeps that for the ship until the next one. A script
//! every PC runs, which counts or takes the contacts of that ship while its sector has an owner, gets these, on the owner's PC
//! too. X4 leaves out, as ever, who is not in the ship's sector, and does all the rest: it asks for class, owner, known or not.
//! Nothing waits for it. X4 raises this event for a script some three times a minute at most (MEASURED: 155 in 20,400 steps).
//!
//! `sown_si_told` counts these events and `sown_si_asked` the times a script got what they brought; `sown_si_sum` is made of
//! both: equal on every PC, or this does not do what it says. Each PC's own: `sown_si_otherwise`, times its own radar would
//! have said something else; `sown_si_lacks`, things this PC does not have; `sown_si_cut`, radars that saw more than `MOST`.
//! `sown_si_untold`: a script asked for a ship nothing was told of, and got what this PC has.
//! Not covered: that one, as of the ship a camera looks at; and things without a name all PCs know, of which nothing is told.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{active_gravidar_unit as active, component, gravidar_unit, object};
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::events::count;
use super::values::{Reader, Writer};
use super::{Decides, decides, in_order, known, leave, local, looks, radars, zones};

/// X4's event of a radar that has looked around, `event_gravidar_has_scanned`: the ship.
pub(super) const LOOKED: u32 = 0x506;
/// So many things one event tells of at most: with them it still goes at once, not with the sector's turn (`happened::goes`).
pub(super) const MOST: usize = 64;
/// Ships of which the last such event is kept: each player has one that X4 tells of.
const SHIPS: usize = 32;
/// Contacts of one radar that are looked at, at most.
const CONTACTS: usize = 1 << 11;
/// Words X4 reads of a radar.
const UNIT: usize = active::ADDED_CONTACTS / 8;

/// X4 copies whom a radar sees, and who is in its ship's sector, into a list: the radar, the list.
pub(super) type CopyFn = extern "C" fn(Address, Address);
/// The same: all radars, the ship's runtime ID, the list.
pub(super) type CopyOfFn = extern "C" fn(Address, u64, Address);
/// `CopyFn`
pub(super) const COPY: u32 = 0x10a_c650;
/// and `CopyOfFn` (9.00).
pub(super) const COPY_OF: u32 = 0x10a_f830;

/// Whom a ship's radar saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sights {
    /// The key of the ship; 0: nothing is told.
    pub(super) ship: u64,
    /// How many,
    pub(super) many: usize,
    /// and their keys: those its faction does not know first, and behind them zeros.
    pub(super) seen: [u64; MOST],
}

impl Sights {
    /// Nothing is told.
    pub(super) const NONE: Self = Self { ship: 0, many: 0, seen: [0; MOST] };

    /// They.
    pub(super) fn all(&self) -> &[u64] {
        &self.seen[..self.many]
    }

    /// The words of it, as they are told.
    pub(super) fn put(&self, mut word: impl FnMut(u32)) {
        let mut long = |own: u64| [own as u32, (own >> 32) as u32].into_iter().for_each(&mut word);
        long(self.ship);
        if self.ship != 0 {
            long(self.many as u64);
            self.all().iter().for_each(|&key| long(key));
        }
    }

    /// From its words; None: they are cut short, or too many.
    pub(super) fn read(from: &mut Reader<'_>) -> Option<Self> {
        let mut own = Self { ship: from.long()?, ..Self::NONE };
        if own.ship == 0 {
            return Some(own);
        }
        own.many = usize::try_from(from.long()?).ok()?;
        for key in own.seen.get_mut(..own.many)? {
            *key = from.long()?;
        }
        Some(own)
    }
}

/// The first `MOST` things a radar sees, in the order every PC would put them in.
#[derive(Clone, Copy, Debug)]
pub(super) struct First {
    /// Each: whether the ship's faction knows it, and its key.
    all: [(bool, u64); MOST],
    /// How many there are,
    many: usize,
    /// and how many had no room.
    pub(super) over: usize,
}

impl First {
    /// None.
    pub(super) const NONE: Self = Self { all: [(true, u64::MAX); MOST], many: 0, over: 0 };

    /// One more.
    pub(super) fn add(&mut self, is_known: bool, key: u64) {
        let own = (is_known, key);
        let at = self.all[..self.many].partition_point(|other| *other < own);
        if self.all[..self.many].get(at) == Some(&own) {
            return;
        }
        self.over += usize::from(self.many == MOST);
        if at < MOST {
            self.many = (self.many + 1).min(MOST);
            self.all[at..self.many].rotate_right(1);
            self.all[at] = own;
        }
    }

    /// As it is told of the ship with the key `ship`.
    pub(super) fn of(&self, ship: u64) -> Sights {
        let mut own = Sights { ship, many: self.many, ..Sights::NONE };
        own.seen.iter_mut().zip(&self.all[..self.many]).for_each(|(to, from)| *to = from.1);
        own
    }
}

/// What the last event about each ship brought, and the step it was told in.
static LAST: [Cell<(Sights, u64)>; SHIPS] = [const { Cell::new((Sights::NONE, 0)) }; SHIPS];
/// Whom a radar on this PC sees, by runtime ID.
static SEEN: [Cell<u64>; CONTACTS] = [const { Cell::new(0) }; CONTACTS];
/// What was told, by this PC's runtime IDs,
static GIVEN: [Cell<u64>; MOST] = [const { Cell::new(0) }; MOST];
/// in a radar of ours that X4 copies from.
static STAND_IN: [Cell<u64>; UNIT] = [const { Cell::new(0) }; UNIT];

/// Events that told whom a radar saw: the same on every PC, as are
static TOLD: AtomicU64 = AtomicU64::new(0);
/// the times a script got that,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// one number made of both in order,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and the times one asked for a ship nothing was told of.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Times this PC's own radar would have said something else,
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// things this PC does not have,
static LACKS: AtomicU64 = AtomicU64::new(0);
/// and radars that saw more than there is room for: each PC's own.
static CUT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    LAST.iter().for_each(|own| own.set((Sights::NONE, 0)));
    [&TOLD, &ASKED, &SUM, &UNTOLD, &OTHERWISE, &LACKS, &CUT]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// `own` goes into the number; `what` was it: told, or asked for.
fn sum(own: &Sights, what: u64) {
    let all = own.all().iter().fold(own.ship, |all, &key| lockstep::mix(all ^ key));
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), what, own.many as u64, all, 0), Relaxed);
}

/// Whom the radar of the live `ship` with the key `key`, in the sector `sector`, sees on this PC now, and how many had no room.
fn now(ship: Address, key: u64, sector: u64) -> (Sights, usize) {
    let mut many = 0;
    radars::sees_now(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>(), |runtime| {
        if let Some(to) = SEEN.get(many) {
            to.set(runtime);
        }
        many += 1;
    });
    let faction = ship.offset(object::TRUE_OWNER).load_plain::<Address>();
    let mut first = First::NONE;
    for runtime in SEEN[..many.min(CONTACTS)].iter().map(Cell::get) {
        let Some(other) = registry::find(runtime).map(Address::of) else { continue };
        if let Some(key) = leave::key_told(runtime).filter(|_| local::sector_key(other.value()) == sector) {
            first.add(!faction.is_null() && known::knows(other, faction), key);
        }
    }
    (first.of(key), first.over + many.saturating_sub(CONTACTS))
}

/// The owner, while the event `keyword` from its sector `sector` is raised for the thing `runtime`: whom its radar sees.
/// Nothing is written for any other event.
pub(super) fn beside(out: &mut Writer<'_>, sector: u64, keyword: u32, runtime: u64) {
    if keyword != LOOKED {
        return;
    }
    let ship = registry::find(runtime).map(Address::of);
    let ship = ship.filter(|own| local::sector_key(own.value()) == sector).zip(leave::key_told(runtime));
    let (own, over) = ship.map_or((Sights::NONE, 0), |(ship, key)| now(ship, key, sector));
    CUT.fetch_add((over > 0).into(), Relaxed);
    own.put(|word| out.word(word));
}

/// What `beside` wrote for the event `keyword` at the beginning of `bytes`, and what comes behind it; None: it is cut short.
pub(super) fn split(keyword: u32, bytes: &[u8]) -> Option<(Sights, &[u8])> {
    if keyword != LOOKED {
        return Some((Sights::NONE, bytes));
    }
    let mut from = Reader(bytes);
    let own = Sights::read(&mut from)?;
    Some((own, from.0))
}

/// Every PC in the same step, before the event is handed over: `own` is the last that is known of that ship's radar.
pub(super) fn hear(own: &Sights) {
    if own.ship == 0 {
        return;
    }
    count(&TOLD);
    sum(own, 1);
    let is_its = |kept: &&Cell<(Sights, u64)>| kept.get().0.ship == own.ship;
    // A ship that has no place yet takes the one whose event is the oldest.
    let place = LAST.iter().find(is_its).or_else(|| LAST.iter().min_by_key(|kept| kept.get().1));
    if let Some(place) = place {
        place.set((*own, gate::tick()));
    }
}

/// The list `out` of a script gets whom the radar of the ship `runtime` saw, as it was told. False: X4 has to look by itself.
fn give(runtime: u64, out: Address) -> bool {
    if !looks::is_checking() && !looks::is_for_everyone() {
        return false;
    }
    let Some(ship) = registry::find(runtime).map(Address::of) else { return false };
    let sector = local::sector_key(ship.value());
    if decides(sector) == Decides::Everyone {
        return false;
    }
    let is_its = |own: &(Sights, u64)| own.0.ship != 0 && leave::runtime_of(own.0.ship) == runtime;
    // What was told before the sector had been the same on every PC for the last time is of another flight.
    let kept = LAST.iter().map(Cell::get).find(is_its).filter(|own| own.1 > zones::since(sector));
    let Some((own, _)) = kept else {
        count(&UNTOLD);
        return false;
    };
    count(&ASKED);
    sum(&own, 2);
    OTHERWISE.fetch_add((now(ship, own.ship, sector).0 != own).into(), Relaxed);
    let mut many = 0;
    for runtime in own.all().iter().map(|&key| leave::runtime_of(key)) {
        if registry::find(runtime).is_some() {
            GIVEN[many].set(runtime);
            many += 1;
        } else {
            count(&LACKS);
        }
    }
    let first = GIVEN.as_ptr() as usize as u64;
    STAND_IN[gravidar_unit::OWNER_ID / 8].set(runtime);
    STAND_IN[active::CONTACTS / 8].set(first);
    STAND_IN[active::CONTACTS / 8 + 1].set(first + many as u64 * 8);
    let copy = image::address(COPY).as_c_fn::<CopyFn>().expect("sights: X4's copy");
    copy(Address::new(STAND_IN.as_ptr() as usize), out);
    true
}

/// X4 copies for a script whom the radar `unit` sees into its list `out`.
pub(super) extern "C" fn on_copy(unit: Address, out: Address) {
    let runtime = unit.offset(gravidar_unit::OWNER_ID).load_plain::<u64>();
    if !give(runtime, out) {
        image::address(COPY).as_c_fn::<CopyFn>().expect("sights: X4's copy")(unit, out);
        in_order::put(runtime, out);
    }
}

/// The same for a condition that asks for nothing special: `all` radars, the ship `runtime`.
pub(super) extern "C" fn on_copy_of(all: Address, runtime: u64, out: Address) {
    if !give(runtime, out) {
        image::address(COPY_OF).as_c_fn::<CopyOfFn>().expect("sights: X4's copy")(all, runtime, out);
        in_order::put(runtime, out);
    }
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_si_told", TOLD.load(Relaxed));
    row.u64("sown_si_asked", ASKED.load(Relaxed));
    row.hex_u64("sown_si_sum", SUM.load(Relaxed));
    row.u64("sown_si_untold", UNTOLD.load(Relaxed));
    row.u64("sown_si_otherwise", OTHERWISE.load(Relaxed));
    row.u64("sown_si_lacks", LACKS.load(Relaxed));
    row.u64("sown_si_cut", CUT.load(Relaxed));
}
