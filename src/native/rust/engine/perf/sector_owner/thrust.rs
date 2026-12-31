//! WHAT PUSHES A SHIP, for the log of a test (check=true). Nothing is done about it.
//! MEASURED (join52f-friend, kit 0552f, both logs) why: 44 steps behind the opening of its sector a fighter that is attacked was
//! pushed 1.6 percent harder on one PC, exactly along its nose; place, way and turn were alike to the last bit in the step before,
//! and nothing in the log said what of it was not. `steered` has what a ship is to do and how it flies, not what its engines do,
//! and a look (`equal`) leaves out when a ship works its engines out next and what it has left for its boost.
//! So `steered` keeps three numbers more of each of its ships, a byte each, and its lines have them as the kinds 6, 7 and 8:
//! `ENGINES`: all that its engines do: since when and until when they boost, how far, how far they travel, when a boost ends that
//! is to end, and the hull of each; whatever order X4 has them in here.
//! `WAITS`: when it works its engines out next, when its travel begins, and when it began to boost last.
//! `STORES`: what it has left for its boost and for its travel, as X4 wrote it down last. X4 writes the first one also when
//! somebody asks for it and it is full, on one PC and not on the other: alone that is no difference.
//! Whose engines are whose is looked up when a ship comes into the list, and again every `AGAIN` steps.
//! `sown_vw_engines`: how many engines are kept: each PC's own, for it depends on since when the list is there; 0: none was read.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{destructible, engine};
use x4::{Address, Cell, Row, image, lockstep, registry};

use super::steered::SHIPS;
use super::travel::MET;
use super::{books, pieces};

/// The numbers of a ship.
pub(super) const KINDS: usize = 3;
/// Engines of a ship that count.
pub(super) const ENGINES: usize = 24;
/// A ship's engines are looked up again behind so many steps, each ship in another one.
const AGAIN: u64 = 128;

/// When an engine began to boost, and until when it does (session/own_snap/drives_of.h),
const BOOSTS: [usize; 2] = [0x2e0, 0x2e8];
/// and that it does.
const IS_ON: usize = 0x340;
/// In X4's word of how far a boost has come: a number and a flag, and nothing behind them.
const RAMP: u64 = 0xff_ffff_ffff;
/// X4's events: a ship's travel begins, it works out its engines, an engine's boost ends.
const TRAVELS: i32 = 0x1fa;
const REFRESH: i32 = 0x20f;
const BOOST_ENDS: i32 = 0x1c3;
/// In a ship: when it began to boost last (session/own_snap/stores_of.h);
const BEGAN: usize = 0xb50;
/// what it has left for its boost and since when, and the same for its travel.
const BOOST_LEFT: [usize; 2] = [0xb18, 0xb20];
const TRAVEL_LEFT: [usize; 2] = [0xc38, 0xc40];

/// The engines of a ship.
#[derive(Clone, Copy)]
struct Of {
    /// Its key; 0: none.
    key: u64,
    /// Their runtime IDs, 0 behind the last.
    engines: [u64; ENGINES],
}

/// Those of each ship in the list of `steered`.
static OF: [Cell<Of>; SHIPS] = [const { Cell::new(Of { key: 0, engines: [0; ENGINES] }) }; SHIPS];
/// See the head.
static ALL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    OF.iter().for_each(|own| own.set(Of { key: 0, engines: [0; ENGINES] }));
    ALL.store(0, Relaxed);
}

/// Each PC's own.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_vw_engines", ALL.load(Relaxed));
}

/// The numbers of the live `ship` with the key `key`, number `at` in the list, behind step `tick`.
pub(super) fn numbers(tick: u64, at: usize, key: u64, ship: Address) -> [u64; KINDS] {
    let own = &OF[at];
    if own.get().key != key || tick % AGAIN == at as u64 {
        own.set(Of { key, engines: engines_of(ship) });
        let count = |of: &Cell<Of>| of.get().engines.into_iter().filter(|&engine| engine != 0).count() as u64;
        ALL.store(OF.iter().map(count).sum(), Relaxed);
    }
    let [waits, stores] = of_ship(ship);
    [in_any_order(live(own.get().engines).map(of_engine)), waits, stores]
}

/// Of the live `ship`: a number of when its events for its engines are due, and one of what it has left for boost and travel.
pub(super) fn of_ship(ship: Address) -> [u64; 2] {
    [
        number([due(ship, REFRESH), due(ship, TRAVELS), word(ship, BEGAN)]),
        number([
            half(ship, BOOST_LEFT[0]),
            word(ship, BOOST_LEFT[1]),
            word(ship, TRAVEL_LEFT[0]),
            word(ship, TRAVEL_LEFT[1]),
        ]),
    ]
}

/// Eight bytes of the live thing `of`,
fn word(of: Address, at: usize) -> u64 {
    of.offset(at).load_plain()
}

/// four of them,
fn half(of: Address, at: usize) -> u64 {
    of.offset(at).load_plain::<u32>().into()
}

/// and when its event `kind` is due.
fn due(of: Address, kind: i32) -> u64 {
    books::due(of, kind).map_or(0, f64::to_bits)
}

/// Those of `engines` that are there still.
pub(super) fn live(engines: [u64; ENGINES]) -> impl Iterator<Item = Address> {
    engines.into_iter().filter(|&engine| engine != 0).filter_map(registry::find).map(Address::of)
}

/// One number of the live engine at `own`.
pub(super) fn of_engine(own: Address) -> u64 {
    number([
        word(own, BOOSTS[0]),
        word(own, BOOSTS[1]),
        word(own, engine::BOOST_RAMP_TIME),
        word(own, engine::BOOST_RAMP_FACTOR) & RAMP,
        half(own, engine::TRAVEL_FACTOR),
        word(own, engine::TRAVEL_RAMP_TIME),
        u64::from(own.offset(IS_ON).load_plain::<u8>()),
        due(own, BOOST_ENDS),
        word(own, destructible::HULL),
    ])
}

/// The engines of the live `ship`.
pub(super) fn engines_of(ship: Address) -> [u64; ENGINES] {
    let mut engines = [0; ENGINES];
    let many = pieces::under(ship, &MET).unwrap_or(0);
    let all = MET[..many].iter().map(Cell::get);
    let own = all.filter(|&runtime| registry::find(runtime).map(Address::of).is_some_and(is_engine));
    engines.iter_mut().zip(own).for_each(|(room, engine)| *room = engine);
    engines
}

/// The live object at `own` is an engine.
fn is_engine(own: Address) -> bool {
    own.load_plain::<Address>() == image::address(engine::global::VTABLE.rva)
}

/// One number of `words`, in their order.
fn number<const N: usize>(words: [u64; N]) -> u64 {
    words.into_iter().fold(1, |sum, own| lockstep::mix(sum ^ own))
}

/// One number of `all`, whatever order they come in.
pub(super) fn in_any_order(all: impl Iterator<Item = u64>) -> u64 {
    all.fold(1, |sum, own| lockstep::mix(own).wrapping_add(sum))
}
