//! WHAT HANGS ON THE SHIPS OF A SECTOR WHEN IT OPENS (row 488 of sharing): only counted, nothing is done about it.
//! X4 hangs influences on a ship: less thrust, no boost, weaker guns, no travel, each for some seconds or for good. Four places do it
//! (READING, slot 793 of its objects): a hit (0xd528f0), a blast (0x87c380), a region (0xee4bf0) and how the ship stands to others
//! (0x7e21b0); a launch out of a dock has three of its own (`launch_over`). Of all these only what keeps a ship from travelling is
//! told with a ship (`halts_of.h`). All else is each PC's own, for hits are worked out at the owner alone, and it goes on behind the
//! opening: a ship with less thrust on one PC flies otherwise. No game has shown that yet.
//!
//! So in the step a sector opens every PC looks at what hangs on its ships, behind what ends there on every PC (`fought`, `hit_here`).
//! Not the same on two PCs: `_sum` or `_push_sum` says so, and in the log of a test (check=true) a line `l` and the sector's key names
//! the ships, each with 16 bits of its own sum.
//!
//! The same on every PC: `sown_ih_opens`: sectors so looked at, `sown_ih_ships`: their ships on which something hangs that is told by
//! nobody, `sown_ih_all`: how much that is, `sown_ih_kinds`: of which kinds, a bit each, `sown_ih_sum`: on which ships, of which kind,
//! since when and for how long; `sown_ih_push` and `sown_ih_push_sum`: the same of what a launch has left. `sown_ih_players`: the sum
//! for the ships players are in, launches too: theirs is told with the ship where it is otherwise (`fought`). Each PC's own:
//! `sown_ih_us`, the longest time one sector took.
//! Not covered: stations and their parts; what is hung on a ship behind the opening; who did it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{continuous_profile::proposed as plain, envelope_profile::proposed as envelope, object};
use x4::{Address, Cell, Row, image, lockstep, os, registry};

use super::events::count;
use super::launch_over::{KINDS, LASTS};
use super::pieces::us_since;
use super::spaces::each;
use super::{asks, attention, equal, leave, pilot};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// The letter of the lines.
const LETTER: u8 = b'l';
/// What an influence that keeps a ship from travelling says it is: those are told.
const HALT: u32 = 0x13;
/// In an influence: four bytes whoever hangs it there gives with it.
const GIVEN: usize = 0x10;
/// How long one lasts, when it is an envelope: the value it goes to, a float; and its times.
const TO: usize = 0x20;
const TIMES: [usize; 5] =
    [envelope::START, envelope::WAITS, envelope::RISES, envelope::STAYS, envelope::FALLS];

/// See the head.
static OPENS: AtomicU64 = AtomicU64::new(0);
static SHIPS: AtomicU64 = AtomicU64::new(0);
static ALL: AtomicU64 = AtomicU64::new(0);
static OF_KINDS: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static PUSH: AtomicU64 = AtomicU64::new(0);
static PUSH_SUM: AtomicU64 = AtomicU64::new(0);
static PLAYERS: AtomicU64 = AtomicU64::new(0);
static MAX_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [&OPENS, &SHIPS, &ALL, &OF_KINDS, &SUM, &PUSH, &PUSH_SUM, &PLAYERS, &MAX_US];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What hangs on one ship and is told by nobody.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Hangs {
    /// How many influences, of which kinds, a bit each, and one number for them all, in whatever order they hang there.
    pub(super) all: u64,
    pub(super) kinds: u64,
    pub(super) sum: u64,
    /// The same of what a launch has left.
    pub(super) push: u64,
    pub(super) push_sum: u64,
}

impl Hangs {
    /// What is in `list`. `classes`: what X4 calls how long one lasts, when it is an envelope and when it is a plain one.
    pub(super) fn of(list: Address, classes: [Address; 2]) -> Self {
        let mut own = Self::default();
        each(list, |kind, influence| {
            let kind = kind as u32; // the upper half is another's
            if influence == 0 || kind == HALT {
                return;
            }
            let (number, is_envelope) = number_of(kind, Address::new(influence as usize), classes);
            if is_envelope && KINDS.contains(&kind) {
                own.push += 1;
                own.push_sum = own.push_sum.wrapping_add(number);
            } else {
                own.all += 1;
                own.kinds |= 1 << kind.min(63);
                own.sum = own.sum.wrapping_add(number);
            }
        });
        own
    }
}

/// One number of these `words`, in their order.
fn number(words: impl IntoIterator<Item = u64>) -> u64 {
    words.into_iter().fold(0, |sum, own| lockstep::mix(sum ^ own))
}

/// One number of an influence of this `kind`, and whether an envelope says how long it lasts.
fn number_of(kind: u32, influence: Address, classes: [Address; 2]) -> (u64, bool) {
    let given = influence.offset(GIVEN).load_plain::<u32>();
    let first = u64::from(kind) << 32 | u64::from(given);
    let lasts = influence.offset(LASTS).load_plain::<Address>();
    if lasts.is_null() {
        return (number([first]), false);
    }
    let time = |at: usize| lasts.offset(at).load_plain::<u64>();
    let value = |at: usize| u64::from(lasts.offset(at).load_plain::<u32>());
    let class = lasts.load_plain::<Address>();
    if class == classes[0] {
        let is_held = u64::from(lasts.offset(envelope::IS_HELD).load_plain::<u8>() != 0);
        let words = [first, 1, is_held, value(plain::VALUE), value(TO)];
        (number(words.into_iter().chain(TIMES.into_iter().map(time))), true)
    } else if class == classes[1] {
        (number([first, 2, value(plain::VALUE), time(plain::START), time(plain::LENGTH)]), false)
    } else {
        (number([first, 3]), false)
    }
}

/// Every PC in the same step: the sector `sector` with these `objects` (their runtime IDs) opens, and what ends there is over.
pub(super) fn opens(sector: u64, objects: &[Cell<u64>]) {
    let rvas = [envelope::global::VTABLE.rva, plain::global::VTABLE.rva];
    if !rvas.into_iter().all(image::mapped) {
        return;
    }
    let from = os::performance_counter();
    count(&OPENS);
    let mut theirs = [Address::NULL; PLAYERS_MAX];
    theirs.iter_mut().zip(equal::with_players()).for_each(|(to, own)| *to = own);
    let classes = rvas.map(image::address);
    let key_of = |ship| leave::key_by_all(attention::runtime_of(ship)).unwrap_or(0);
    let live = objects.iter().filter_map(|own| registry::find(own.get()).map(Address::of));
    let ships = live.filter(|&own| pilot::is_ship(own)).filter_map(|ship| {
        let list = ship.offset(object::INFLUENCES).load_plain::<Address>();
        let own = if list.is_null() { Hangs::default() } else { Hangs::of(list, classes) };
        (own != Hangs::default()).then(|| (key_of(ship), own, theirs.contains(&ship)))
    });
    let look = |back: &mut dyn FnMut(u64, u64)| {
        for (key, own, is_theirs) in ships {
            let of_ship = |sum: u64| if sum == 0 { 0 } else { lockstep::mix(key ^ sum) };
            let both = of_ship(own.sum).wrapping_add(of_ship(own.push_sum).rotate_left(1));
            back(key, both & 0xffff);
            if is_theirs {
                PLAYERS.fetch_add(both, Relaxed);
                continue;
            }
            SHIPS.fetch_add((own.all != 0).into(), Relaxed);
            ALL.fetch_add(own.all, Relaxed);
            OF_KINDS.fetch_or(own.kinds, Relaxed);
            SUM.fetch_add(of_ship(own.sum), Relaxed);
            PUSH.fetch_add(own.push, Relaxed);
            PUSH_SUM.fetch_add(of_ship(own.push_sum), Relaxed);
        }
    };
    if asks::wanted() {
        asks::of_things(LETTER, sector, look);
    } else {
        look(&mut |_, _| ());
    }
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// The part of the `PERF_NEXT` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_ih_opens", OPENS.load(Relaxed)).u64("sown_ih_ships", SHIPS.load(Relaxed));
    row.u64("sown_ih_all", ALL.load(Relaxed)).hex_u64("sown_ih_kinds", OF_KINDS.load(Relaxed));
    row.hex_u64("sown_ih_sum", SUM.load(Relaxed)).u64("sown_ih_push", PUSH.load(Relaxed));
    row.hex_u64("sown_ih_push_sum", PUSH_SUM.load(Relaxed)).hex_u64("sown_ih_players", PLAYERS.load(Relaxed));
    row.u64("sown_ih_us", MAX_US.load(Relaxed));
}
