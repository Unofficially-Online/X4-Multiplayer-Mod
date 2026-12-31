//! A BIG SHIP AT A STATION TRADES BY DRONES, in a sector with an owner as in any other.
//! X4 moves the goods of a deal in one of two ways (`freights`). Two that are docked have one event, which brings all of it some
//! seconds later. Two that are not, a freighter waiting in front of a station or two ships side by side, send drones with a load
//! each, and every load that lands posts an event of its own.
//!
//! THE FAULT. How drones fly is worked out by the owner's PC alone, so till now every deal that began in an owned sector went the
//! first way: nobody saw a drone with goods there. MEASURED in the saves of six games, some 750 s of the
//! game behind the first owners: 80 and 83 drones with goods in the air without owners, none in three with them, 3 in the fourth.
//!
//! THE CURE. Every PC begins the deal as X4 does it by drones: what it takes out of the seller's holds, the ships' drones that go
//! into their trading order and whoever hears that it began are the same everywhere. The traffic with the drones is made on the
//! owner's PC alone (`on_make`), with numbers and dice of its own (`on_launch`). There X4 flies them, shows them and lets them be
//! shot. What comes of it X4 does not book by itself any longer: a load that lands (`on_arrived`), a load that is lost
//! (`on_lost`), and that no drone is left to bring the rest (`on_cancel`) are noted, told behind the step (`go`), and booked on
//! every PC in the record's step, the owner's too (`record`), by the functions X4's own events call.
//! WHAT IS STILL IN THE AIR
//! - when the sector is everybody's again, or a save is about to be made, arrives in that step on every PC (`lands`), as it does
//!   when a sector gets an owner (`freights::closes`);
//! - when one of the two leaves the sector, stays where it was: the deal is called off, as X4 does when the drones do not find the
//!   ship any longer (`leaves`).
//! Then the drones are at home again at once (`ends`), for the other PCs never had them out. X4 itself gives a trade's drones
//! back one by one as they land, and none when the traffic ends before that (READING, 0x89de90).
//!
//! A LOAD THAT LANDS BEHIND THE LAST ONE. When all goods have come X4 still knows the deal for a second. A drone that lands in that
//! second had its load booked once more, on the PC it landed on (READING): so it was behind `freights::closes`, too. Now a load
//! for a deal that has everything is left alone (`has_all`), and nobody calls such a deal off.
//!
//! LATER THAN X4: the goods are booked as many steps behind a drone's landing as a record is on its way.
//!
//! The same on every PC: `sown_ai_deals`, deals begun so; `sown_ai_loads`, `sown_ai_goods` and `sown_ai_sum`, loads booked, their
//! goods and all of it as one number; `sown_ai_lost`, goods shot down; `sown_ai_off` and `sown_ai_left`, deals called off for want
//! of drones and because one of the two left; `sown_ai_landed`, deals whose rest came at once; `sown_ai_late`, records about a deal
//! that was over by then; `sown_ai_docked`, deals the owner began by drones that went the first way all the same, before a save;
//! `sown_ai_open`, deals by drones that began when the sector had just opened: X4 makes their drones on every PC.
//! Each PC's own: `sown_ai_hushed`, events of X4's that were not booked there and then; `sown_ai_twice`, those about a deal that had
//! everything; `sown_ai_home`, drones that were brought home; `sown_ai_none`, deals for which X4 made no traffic, goal 0.
//! `sown_ai_full`: no room for a deal, must be 0.
//! Not covered: a transfer a script every PC runs begins for somebody in an owned sector; a drone that has just landed at home when
//! the sector is handed over, whose event is still on its way (as with those of a repair, `traffic`).
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::mass_traffic;
use x4::sync::X4Lock;
use x4::{Address, Row, image, registry};

use super::deal::{self, Trade};
use super::freights::{ArrivedFn, in_order, under_way};
use super::sites::{self, Site};
use super::{AIR, apart, halves, holds, sides, tell};
use crate::perf::sector_owner::events::count;
use crate::perf::sector_owner::records::Numbers;
use crate::perf::sector_owner::wanted::x4s;
use crate::perf::sector_owner::{Decides, built, decides, local, stores, traffic, travel};

/// X4 makes the traffic for a deal by drones: the zone, who sells, who buys, the deal's number, the game time. The traffic's number.
pub(super) type MakeFn = extern "C" fn(Address, Address, Address, u64, u64) -> u64;
/// Where that stands (9.00).
pub(super) const MAKE: u32 = 0x83_cd60;
/// X4 calls off a deal that is under way: one of the two, the deal's number, two marks.
pub(super) type CancelFn = extern "C" fn(Address, u64, u8, u8);
/// Where that stands (9.00).
pub(super) const CANCEL: u32 = 0x40_cea0;
/// They with the SHA-256 of their first 16 bytes.
pub(super) const CALLED: [(u32, &CStr); 2] = [
    (MAKE, c"a3fc1bc11ed54d08c681803bb5adb57f80ed265f7e6038fbed7d2d750c6573bd"),
    (CANCEL, c"0c01c2355fecfe36b71000d96b18f7d7eee8f554b0e8e79ba68ab5d07bdfc9d6"),
];
/// Whoever listens for that traffic hears that the deal began, and chooses the drones: it, whose event it is, when, the deal.
pub(super) type LaunchFn = extern "C" fn(Address, Address, f64, u64);
/// Goods of a deal are lost: at whom, twice (whoever hears it, and whose event it was), the game time, the deal's number, how much.
pub(super) type LostFn = extern "C" fn(Address, Address, f64, u64, u32);

/// In a traffic: its own number.
const NUMBER: usize = 0x8;
/// In a list of a traffic (`traffic::whose`): where its drones come from,
const FROM: usize = 0x60;
/// and where they go, both by runtime ID.
const TO: usize = 0x68;
/// In a lot of drones there: the number of the deal,
const TRADE: usize = 0x30;
/// their macro,
const THING: usize = 0x40;
/// how many they are,
const MANY: usize = 0x18;
/// and whether they are on their way back: then their home is where they go.
const RETURNS: usize = 0x49;

/// Deals by drones in all owned sectors at one time, at most. A busy save has some 20.
const MOST: usize = 512;
/// Traffics of this PC's own that are known: those of the last deals. One goes some minutes after its deal.
const KNOWN: usize = 1024;

/// What a record says of a deal: a load landed,
pub(super) const CAME: u32 = 0;
/// was lost,
pub(super) const LOST: u32 = 1;
/// or nobody is left to bring the rest.
pub(super) const OFF: u32 = 2;

/// One deal by drones.
struct Flight {
    /// Its number here; 0: this place is free.
    number: AtomicU64,
    /// Its name on every PC.
    name: AtomicU64,
    /// The key of the sector.
    sector: AtomicU64,
    /// How much has landed here and is not told yet,
    came: AtomicU64,
    /// when the last of these loads left, a game time,
    left: AtomicU64,
    /// and how much was lost.
    lost: AtomicU64,
    /// The number of the deal X4 has called off here. Other threads of X4's write it: by then the place may be another deal's.
    off: AtomicU64,
    /// That is told.
    is_told: AtomicBool,
}

impl Flight {
    /// A free place.
    const fn new() -> Self {
        Self {
            number: AtomicU64::new(0),
            name: AtomicU64::new(0),
            sector: AtomicU64::new(0),
            came: AtomicU64::new(0),
            left: AtomicU64::new(0),
            lost: AtomicU64::new(0),
            off: AtomicU64::new(0),
            is_told: AtomicBool::new(false),
        }
    }
}

/// Deals by drones: the same ones on every PC.
pub(super) struct Flights<const N: usize> {
    /// The places.
    all: [Flight; N],
    /// Behind this one all are free.
    used: AtomicUsize,
}

impl<const N: usize> Flights<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Flight::new() }; N], used: AtomicUsize::new(0) }
    }

    /// Those that may be in use.
    fn used(&self) -> &[Flight] {
        &self.all[..self.used.load(Relaxed)]
    }

    /// No deal any longer.
    pub(super) fn clear(&self) {
        self.used().iter().for_each(|own| own.number.store(0, Relaxed));
        self.used.store(0, Relaxed);
    }

    /// One more, in the sector `sector`. Those that are over (`is_over`, by the number) leave first. False: no room.
    pub(super) fn add(&self, [name, number]: [u64; 2], sector: u64, is_over: impl Fn(u64) -> bool) -> bool {
        self.used()
            .iter()
            .filter(|own| {
                let number = own.number.load(Relaxed);
                number != 0 && is_over(number)
            })
            .for_each(|own| own.number.store(0, Relaxed));
        let is_free = |own: &&Flight| [0, number].contains(&own.number.load(Relaxed));
        let own = self.used().iter().find(is_free).or_else(|| {
            let own = self.all.get(self.used.load(Relaxed))?;
            self.used.fetch_add(1, Relaxed);
            Some(own)
        });
        let Some(own) = own else { return false };
        own.name.store(name, Relaxed);
        own.sector.store(sector, Relaxed);
        [&own.came, &own.left, &own.lost, &own.off].iter().for_each(|word| word.store(0, Relaxed));
        own.is_told.store(false, Relaxed);
        own.number.store(number, Relaxed);
        true
    }

    /// The deal with this number here.
    fn find(&self, number: u64) -> Option<&Flight> {
        self.used().iter().find(|own| number != 0 && own.number.load(Relaxed) == number)
    }

    /// The sector of the deal `number`; None: it is none of these.
    pub(super) fn sector(&self, number: u64) -> Option<u64> {
        self.find(number).map(|own| own.sector.load(Relaxed))
    }

    /// The number here of the deal `name`; None: it is none of these any longer.
    pub(super) fn number(&self, name: u64) -> Option<u64> {
        let all = self.used().iter().filter(|own| own.name.load(Relaxed) == name);
        all.map(|own| own.number.load(Relaxed)).find(|&number| number != 0)
    }

    /// The deal `number` is over.
    pub(super) fn remove(&self, number: u64) {
        if let Some(own) = self.find(number) {
            own.number.store(0, Relaxed);
        }
    }

    /// A load of `amount`, which left at `left`, landed. False: it is of none of these deals.
    pub(super) fn comes(&self, number: u64, amount: u32, left: u64) -> bool {
        let own = self.find(number);
        own.inspect(|own| {
            own.came.fetch_add(amount.into(), Relaxed);
            own.left.store(left, Relaxed);
        })
        .is_some()
    }

    /// `amount` was lost. False: see `comes`.
    pub(super) fn loses(&self, number: u64, amount: u32) -> bool {
        self.find(number).inspect(|own| _ = own.lost.fetch_add(amount.into(), Relaxed)).is_some()
    }

    /// X4 has nobody left to bring the rest. False: see `comes`.
    pub(super) fn is_off(&self, number: u64) -> bool {
        self.find(number).inspect(|own| own.off.store(number, Relaxed)).is_some()
    }

    /// `each` news of a deal that is not told yet: its name, its number and its sector, what it is, how much, and when it left. What
    /// landed comes first, and that the rest is called off last.
    pub(super) fn tell(&self, mut each: impl FnMut([u64; 3], u32, u32, u64)) {
        for own in self.used() {
            let number = own.number.load(Relaxed);
            if number == 0 {
                continue;
            }
            let whose = [own.name.load(Relaxed), number, own.sector.load(Relaxed)];
            for (what, word) in [(CAME, &own.came), (LOST, &own.lost)] {
                match word.swap(0, Relaxed) {
                    0 => {}
                    amount => each(whose, what, amount as u32, own.left.load(Relaxed)),
                }
            }
            if own.off.load(Relaxed) == number && !own.is_told.swap(true, Relaxed) {
                each(whose, OFF, 0, 0);
            }
        }
    }

    /// All deals `is` says yes to, by their number and their sector, into `room` in the order of their names. How many. They are
    /// over with that.
    pub(super) fn take(&self, is: impl Fn(u64, u64) -> bool, room: &mut [[u64; 2]; N]) -> usize {
        let is_it = |own: &&Flight| {
            let number = own.number.load(Relaxed);
            number != 0 && is(number, own.sector.load(Relaxed))
        };
        let names = self.used().iter().filter(is_it);
        let (used, _) =
            in_order(names.map(|own| [&own.name, &own.number].map(|word| word.load(Relaxed))), room);
        room[..used].iter().for_each(|&[_, number]| self.remove(number));
        used
    }

    /// Some deal is not over.
    pub(super) fn is_any(&self) -> bool {
        self.used().iter().any(|own| own.number.load(Relaxed) != 0)
    }
}

/// The deals by drones in owned sectors.
static ALL: Flights<MOST> = Flights::new();
/// The numbers of the traffics X4 made for them on this PC alone: the last ones,
static OWN: [AtomicU64; KNOWN] = [const { AtomicU64::new(0) }; KNOWN];
/// and how many there were.
static MADE: AtomicUsize = AtomicUsize::new(0);
/// The number of the last deal that has such a traffic.
static FLIES: AtomicU64 = AtomicU64::new(0);

/// See the top of the file, there with `sown_ai_`.
static DEALS: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static LOADS: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static GOODS: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static LOST_GOODS: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static CALLED_OFF: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static LANDED: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static LATE: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static DOCKED: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static OPEN: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static HUSHED: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static TWICE: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static HOME: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static NONE: AtomicU64 = AtomicU64::new(0);
/// See `DEALS`.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    ALL.clear();
    OWN.iter().chain([&SUM, &FLIES]).for_each(|own| own.store(0, Relaxed));
    MADE.store(0, Relaxed);
}

/// One more part of `sown_ai_sum`.
fn sums(name: u64, what: u64, amount: u64) {
    SUM.store(built::more(SUM.load(Relaxed), name, what, amount), Relaxed);
}

/// Every PC, in the step of a record that `object` begins a deal its owner's PC would do by drones: whether it goes so.
pub(super) fn begins(object: Address, [name, number]: [u64; 2]) -> bool {
    let sector = local::sector_key(object.value());
    if decides(sector) == Decides::Everyone {
        count(&OPEN);
        return true;
    }
    if travel::is_about_to_save() {
        count(&DOCKED);
        return false;
    }
    if !ALL.add([name, number], sector, |own| Trade::find(own).is_none()) {
        count(&FULL);
        return false;
    }
    count(&DEALS);
    sums(name, 3, 0);
    true
}

/// It did not begin.
pub(super) fn fails(number: u64) {
    ALL.remove(number);
}

/// It began. Should X4 have made no traffic for it on the owner's PC nobody would ever bring the goods: it is called off.
pub(super) fn begun(number: u64) {
    let is_here = ALL.sector(number).is_some_and(|sector| decides(sector) == Decides::Here);
    if is_here && FLIES.load(Relaxed) != number {
        count(&NONE);
        ALL.is_off(number);
    }
}

/// The deal `number` runs and has everything: X4 takes it away in a second.
fn has_all(number: u64) -> bool {
    crate::perf::sector_owner::requested()
        && Trade::find(number).is_some_and(|own| own.runs() && own.amounts()[0] == 0)
}

/// X4 makes the traffic of a deal by drones: of one in an owned sector on the owner's PC alone. Nobody asks for the number the
/// others do not have.
pub(super) extern "C" fn on_make(
    zone: Address,
    seller: Address,
    buyer: Address,
    number: u64,
    now: u64,
) -> u64 {
    let make = || x4s::<MakeFn>(MAKE)(zone, seller, buyer, number, now);
    match ALL.sector(number).map(decides) {
        None | Some(Decides::Everyone) => make(),
        Some(Decides::Elsewhere) => 0,
        Some(Decides::Here) => {
            let own = local::by_some(make);
            if own != 0 {
                OWN[MADE.fetch_add(1, Relaxed) % KNOWN].store(own, Relaxed);
                FLIES.store(number, Relaxed);
            }
            own
        }
    }
}

/// X4 chooses the drones of a deal, by its dice.
pub(super) extern "C" fn on_launch(listener: Address, source: Address, time: f64, number: u64) {
    let launch = || sites::original::<LaunchFn>(Site::Drones)(listener, source, time, number);
    if ALL.sector(number).is_some() { local::by_some(launch) } else { launch() }
}

/// A load of a deal arrives at `side`, or all of it: X4 posts this to both.
pub(super) extern "C" fn on_arrived(
    side: Address,
    source: Address,
    time: f64,
    number: u64,
    amount: u32,
    left: u64,
    parent: u64,
) {
    let is_its = || deal::is_under_way(side, number);
    if ALL.sector(number).is_some() {
        if is_its() && ALL.comes(number, amount, left) {
            count(&HUSHED);
        }
        return;
    }
    if has_all(number) && is_its() {
        return count(&TWICE);
    }
    sites::original::<ArrivedFn>(Site::Arrived)(side, source, time, number, amount, left, parent);
}

/// The same of a load that was lost.
pub(super) extern "C" fn on_lost(side: Address, source: Address, time: f64, number: u64, amount: u32) {
    let is_its = || deal::is_under_way(side, number);
    if ALL.sector(number).is_some() {
        if is_its() && ALL.loses(number, amount) {
            count(&HUSHED);
        }
        return;
    }
    if has_all(number) && is_its() {
        return count(&TWICE);
    }
    sites::original::<LostFn>(Site::Lost)(side, source, time, number, amount);
}

/// X4 has no drone left for a deal, on any of its threads, and calls it off.
pub(super) extern "C" fn on_cancel(side: Address, number: u64, a: u8, b: u8) {
    if ALL.is_off(number) {
        count(&HUSHED);
    } else if has_all(number) {
        count(&TWICE);
    } else {
        x4s::<CancelFn>(CANCEL)(side, number, a, b);
    }
}

/// Behind every step, on the frame thread: the owner tells what came of the drones' flights in it.
pub(in crate::perf::sector_owner) fn go() {
    ALL.tell(|[name, number, sector], what, amount, left| {
        if decides(sector) == Decides::Here {
            let [seller, buyer] = sides(number);
            tell(AIR, Some([name, seller, buyer, halves(amount, what), left, 0, 0, 0]));
        }
    });
}

/// Do `AIR`: every PC books a load that landed or was lost, or calls the deal off.
pub(super) fn record(numbers: &Numbers) -> Option<()> {
    let [name, _, _, how, left, ..] = *numbers;
    let [amount, what] = apart(how);
    let now = deal::now()?;
    // It was over before: the rest had landed, or the script of its ship had called it off.
    let Some(number) = ALL.number(name) else {
        count(&LATE);
        return Some(());
    };
    let Some((side, to_come)) = under_way(number) else {
        ALL.remove(number);
        count(&LATE);
        return Some(());
    };
    let amount = amount.min(to_come);
    if what == OFF || amount == to_come {
        ALL.remove(number); // before X4 is asked: from now on nothing about it is told
    }
    match what {
        CAME => books(side, [name, number], amount, [now, f64::from_bits(left)]),
        LOST => {
            sites::original::<LostFn>(Site::Lost)(side, side, now, number, amount);
            LOST_GOODS.fetch_add(amount.into(), Relaxed);
            sums(name, 1, amount.into());
        }
        _ => {
            calls_off(name, number);
            count(&CALLED_OFF);
        }
    }
    Some(())
}

/// `amount` of the deal comes to `side`, which has it in its list, at the first of the two times; it left at the second.
fn books(side: Address, [name, number]: [u64; 2], amount: u32, [now, left]: [f64; 2]) {
    let [seller, buyer] = sides(number);
    holds::through([seller, buyer, 0, 0], || {
        sites::original::<ArrivedFn>(Site::Arrived)(side, side, now, number, amount, left.to_bits(), 0);
    });
    count(&LOADS);
    GOODS.fetch_add(amount.into(), Relaxed);
    sums(name, 0, amount.into());
}

/// The rest of the deal stays where it is.
fn calls_off(name: u64, number: u64) {
    let [seller, buyer] = sides(number);
    if let Some(side) = Trade::find(number).and_then(Trade::left) {
        holds::through([seller, buyer, 0, 0], || x4s::<CancelFn>(CANCEL)(side, number, 1, 0));
    }
    sums(name, 2, 0);
}

/// Every PC in one step: what drones still carry in the sector `key` arrives now, None: in any.
pub(in crate::perf::sector_owner) fn lands(key: Option<u64>) {
    let Some(now) = deal::now().filter(|_| ALL.is_any()) else { return };
    let mut room = [[0; 2]; MOST];
    let used = ALL.take(|_, sector| key.is_none_or(|key| key == sector), &mut room);
    for &[name, number] in &room[..used] {
        if let Some((side, to_come)) = under_way(number) {
            books(side, [name, number], to_come, [now, now]);
            count(&LANDED);
        }
    }
}

/// Every PC, in the step one of the live `objects`, by runtime ID, leaves the sector, and before it does: its deals by drones are
/// called off.
pub(in crate::perf::sector_owner) fn leaves(objects: &[u64]) {
    if !ALL.is_any() {
        return;
    }
    let is_its = |number: u64, _: u64| {
        let sides = Trade::find(number).map_or([None; 2], Trade::sides);
        sides.into_iter().flatten().any(|side| objects.contains(&deal::runtime(side)))
    };
    let mut room = [[0; 2]; MOST];
    let used = ALL.take(is_its, &mut room);
    for &[name, number] in room[..used].iter().filter(|&&[_, number]| under_way(number).is_some()) {
        calls_off(name, number);
        count(&LEFT);
    }
}

/// Some deal is done by drones that only its owner's PC has: no save may be made. The same on every PC.
pub(in crate::perf::sector_owner) fn is_any() -> bool {
    ALL.is_any()
}

/// X4 made the `traffic` for a deal by drones on this PC alone.
pub(in crate::perf::sector_owner) fn is_own(traffic: Address) -> bool {
    let known = &OWN[..MADE.load(Relaxed).min(KNOWN)];
    let number = if known.is_empty() { 0 } else { traffic.offset(NUMBER).read::<u64>().unwrap_or(0) };
    number != 0 && known.iter().any(|own| own.load(Relaxed) == number)
}

/// Some drones of one kind in a traffic.
struct Lot {
    /// Where X4 has it.
    at: Address,
    /// The runtime ID of whose they are,
    home: u64,
    /// their macro,
    thing: Address,
    /// and how many.
    many: u32,
}

/// The lots of a trade's `traffic` that are not at home.
fn lots(traffic: Address) -> impl Iterator<Item = Lot> {
    traffic::whose(traffic).flat_map(|list| {
        traffic::drones(list)
            .filter(|own| own.offset(TRADE).read::<u64>().is_some_and(|own| own != 0))
            .filter_map(move |at| {
                let home = if at.offset(RETURNS).read::<u8>()? != 0 { TO } else { FROM };
                Some(Lot {
                    at,
                    home: list.offset(home).read::<u64>()?,
                    thing: at.offset(THING).read::<Address>().filter(|own| !own.is_null())?,
                    many: at.offset(MANY).read::<u64>()?.min(u32::MAX.into()) as u32,
                })
            })
    })
}

/// `each` kind of drones of the ship or station with this runtime ID in a trade's `traffic`, and how many.
pub(in crate::perf::sector_owner) fn drones_in(
    traffic: Address,
    runtime: u64,
    each: &mut impl FnMut(Address, u32),
) {
    let its = lots(traffic).filter(|own| own.home == runtime && own.many != 0);
    its.for_each(|own| each(own.thing, own.many));
}

/// One of the `objects` has drones in the trade's `traffic`, or they fly to it.
pub(in crate::perf::sector_owner) fn is_about(traffic: Address, objects: &[u64]) -> bool {
    let is_one = |own: Address| own.read::<u64>().is_some_and(|own| objects.contains(&own));
    traffic::whose(traffic).any(|list| [FROM, TO].into_iter().any(|at| is_one(list.offset(at))))
}

/// The `traffic` of this PC's own ends now: its drones are at home, and none of them finds a deal or a home any longer should
/// X4 still have one land. How many they were.
pub(in crate::perf::sector_owner) fn ends(traffic: Address) -> u64 {
    // X4 has this lock whenever it is at the traffic of a zone, on whatever thread.
    let many = X4Lock::at(image::address(mass_traffic::global::LOCK.rva)).plain(|| {
        brings_home(traffic, |home, thing, many| {
            if let Some(home) = registry::find(home) {
                stores::comes_home(Address::of(home), thing, many);
            }
        })
    });
    HOME.fetch_add(many, Relaxed);
    many
}

/// See `ends`: `home` gets whose they are, their macro and how many.
pub(super) fn brings_home(traffic: Address, mut home: impl FnMut(u64, Address, u32)) -> u64 {
    let mut all = 0;
    for own in lots(traffic) {
        home(own.home, own.thing, own.many);
        all += u64::from(own.many);
        own.at.offset(TRADE).store_plain(0_u64);
    }
    // Behind all of them: the lots of one list have it in common.
    traffic::whose(traffic).for_each(|list| list.offset(TO).store_plain(0_u64));
    all
}

/// Its part of the `PERF_LATEST` row.
pub(in crate::perf::sector_owner) fn fields(row: &mut Row<'_>) {
    for (name, own) in [
        ("sown_ai_deals", &DEALS),
        ("sown_ai_loads", &LOADS),
        ("sown_ai_goods", &GOODS),
        ("sown_ai_lost", &LOST_GOODS),
        ("sown_ai_off", &CALLED_OFF),
        ("sown_ai_left", &LEFT),
        ("sown_ai_landed", &LANDED),
        ("sown_ai_late", &LATE),
        ("sown_ai_docked", &DOCKED),
        ("sown_ai_open", &OPEN),
        ("sown_ai_hushed", &HUSHED),
        ("sown_ai_twice", &TWICE),
        ("sown_ai_home", &HOME),
        ("sown_ai_none", &NONE),
        ("sown_ai_full", &FULL),
    ] {
        row.u64(name, own.load(Relaxed));
    }
    row.hex_u64("sown_ai_sum", SUM.load(Relaxed));
}
