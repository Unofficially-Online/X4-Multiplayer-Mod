//! The empty zones of the sectors that nobody owns. X4 makes zones for ships and looks once a minute whether one of them
//! may go: it stays while something is in it, while somebody holds it (a script's variable, a path), and for a second after
//! that. Every PC works such a sector out alike. But the script of a ship in an owned sector may hold a zone outside, on
//! its owner's PC alone, and what it held when its sector got an owner stays held on the others (READING). Such a zone
//! would go on one PC and stay on another. So no PC's own count decides:
//! - at each look, a PC where somebody holds the empty zone tells it (`records`);
//! - the zone goes at the next look if nothing was in it at both and nobody told in between, whatever X4 counts here; else
//!   it stays, on every PC. So each zone stays a minute longer than X4 would keep it.
//!
//! While somebody joins, all stay: whoever joins has not looked before.
//! Not covered: a script that takes hold of an empty zone between the two looks loses it (`sown_ez_lost`).
//!
//! `sown_ez_sum` is made of the zones, the steps and what came of each look: the same on every PC, or a zone is apart.
//! `sown_ez_last` names the last ones that nothing was in: `step:zone:what:holds`, what: 1 it stays, 2 it goes. How many
//! hold it may differ from PC to PC.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, zone, zone_reference_node};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image};

use super::ahead::now;
use super::built;
use super::events::count;
use super::records::{self, Numbers};
use super::{leave, travel};

/// From the head of X4's list of who holds zones to its first node.
const FIRST: usize = 8;
/// In a node: the next one with a smaller runtime ID,
const SMALLER: usize = 8;
/// the next one with a greater one,
const GREATER: usize = 0x10;
/// its own,
const RUNTIME: usize = 0x20;
/// and when the zone was last held or given back.
const SINCE: usize = 0x30;
/// How many things are in a zone, in its list of them.
const THINGS: usize = 0x20;
/// Nodes from the first to any other, at most.
const DEPTH: usize = 64;
/// A zone that nobody holds stays so many seconds.
const REST: f64 = 1.0;
/// So many are named in the row, the last ones.
const NAMED: usize = 6;

/// So many empty zones are remembered from one look to the next. With more a zone stays.
const EMPTIES: usize = 512;
/// A zone X4 has not looked at for so many steps is gone.
const LASTS: u64 = 6_000;
/// So much room stays for the records that cannot do without.
const SPARE: usize = 256;

/// What comes of a look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fate {
    /// Something is in the zone.
    Lived,
    /// It is empty and stays.
    Stays,
    /// It goes.
    Goes,
}

/// A zone that was empty when X4 looked at it last.
#[derive(Clone, Copy)]
struct Empty {
    /// Its key; 0: none.
    key: u64,
    /// The step of the look.
    tick: u64,
    /// Since then somebody told that they hold it.
    is_held: bool,
}

/// All of them, the same on every PC.
pub(super) struct Empties<const N: usize> {
    /// In any order.
    all: [Cell<Empty>; N],
}

impl<const N: usize> Empties<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new(Empty { key: 0, tick: 0, is_held: false }) }; N] }
    }

    /// The zone `key`, if it was empty.
    fn find(&self, key: u64) -> Option<&Cell<Empty>> {
        self.all.iter().find(|own| own.get().key == key)
    }

    /// In the step `tick` X4 looks at the zone `key`, which is empty or not: what comes of it.
    pub(super) fn look(&self, tick: u64, key: u64, is_empty: bool) -> Fate {
        let is_old = |own: Empty| own.key == 0 || own.tick + LASTS < tick;
        let own = self.find(key);
        let before = own.map(Cell::get).filter(|&own| !is_old(own));
        let fate = match before {
            _ if !is_empty => Fate::Lived,
            Some(before) if !before.is_held => Fate::Goes,
            _ => Fate::Stays,
        };
        let key = if fate == Fate::Stays { key } else { 0 };
        if let Some(own) = own.or_else(|| self.all.iter().find(|own| is_old(own.get()))) {
            own.set(Empty { key, tick, is_held: false });
        }
        fate
    }

    /// Somebody holds the zone `key`.
    pub(super) fn holds(&self, key: u64) {
        if let Some(own) = self.find(key) {
            own.set(Empty { is_held: true, ..own.get() });
        }
    }

    /// Nobody has looked yet.
    pub(super) fn clear(&self) {
        self.all.iter().for_each(|own| own.set(Empty { key: 0, tick: 0, is_held: false }));
    }
}

/// This session's.
static ALL: Empties<EMPTIES> = Empties::new();
/// How many looks came to that,
static LOOKS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// and one number made of them all, in any order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Zones there without a key: X4 decides.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Empty zones this PC told that somebody holds,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// or could not tell, for want of room.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Zones that went though somebody held them here.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// The last empty ones: the step, the zone, what came of it, how many hold it.
static LAST: [Cell<[u64; 4]>; NAMED] = [const { Cell::new([0; 4]) }; NAMED];

/// Somebody holds a zone here, as X4 decides: `entry` is how many do, and since when.
pub(super) fn is_held(entry: Option<(i32, f64)>, now: f64) -> bool {
    entry.is_some_and(|(holds, since)| holds > 0 || since + REST > now)
}

/// The node of the zone with this runtime ID, from the one at `first` on. None: nobody ever held it.
pub(super) fn node(first: Address, runtime: u64) -> Option<Address> {
    let mut at = first;
    for _ in 0..DEPTH {
        if at.is_null() {
            return None;
        }
        let own = at.offset(RUNTIME).load_plain::<u64>();
        if own == runtime {
            return Some(at);
        }
        at = at.offset(if own < runtime { GREATER } else { SMALLER }).load_plain::<Address>();
    }
    None
}

/// What the node says: how many hold its zone, and since when.
pub(super) fn entry(node: Address) -> (i32, f64) {
    let holds = node.offset(zone_reference_node::proposed::COUNT).load_plain::<i32>();
    (holds, node.offset(SINCE).load_plain::<f64>())
}

/// Nothing is in the zone at `own`.
pub(super) fn is_empty(own: Address) -> bool {
    let things = own.offset(component::CHILDREN).load_plain::<Address>();
    things.is_null() || things.offset(THINGS).load_plain::<i32>() == 0
}

/// What X4 counts for the zone with this runtime ID; None: nobody ever held it. `ends`: nobody does any longer, for long.
fn count_of(runtime: u64, ends: bool) -> Option<(i32, f64)> {
    X4Lock::at(image::address(zone::global::REFERENCE_LOCK.rva)).plain(|| {
        let first = image::address(zone::global::REFERENCE_TABLE.rva).offset(FIRST).load_plain::<Address>();
        let node = node(first, runtime)?;
        let before = entry(node);
        if ends {
            // X4 looks at these right after.
            node.offset(zone_reference_node::proposed::COUNT).store_plain::<i32>(0);
            node.offset(SINCE).store_plain::<f64>(0.0);
        }
        Some(before)
    })
}

/// Nobody here holds the zone with this runtime ID any longer.
pub(super) fn let_go(runtime: u64) {
    count_of(runtime, true);
}

/// X4 looks now whether the zone at `own` may go, in a sector that nobody owns. True: it is to stay, whatever X4 counts.
pub(super) fn look(own: Address) -> bool {
    let Some(now) = now() else { return false };
    let runtime = own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    // One made while the sector had an owner has a number of this PC's own, on every PC.
    let Some(key) = leave::key_by_all(runtime) else {
        count(&ALONE);
        return false;
    };
    let is_empty = is_empty(own);
    let tick = gate::tick();
    if travel::is_joining() {
        ALL.clear();
        note(tick, key, if is_empty { Fate::Stays } else { Fate::Lived }, 0);
        return is_empty;
    }
    let fate = ALL.look(tick, key, is_empty);
    let entry = count_of(runtime, fate == Fate::Goes);
    note(tick, key, fate, entry.map_or(0, |(holds, _)| holds));
    match fate {
        Fate::Goes if is_held(entry, now) => count(&TAKEN),
        Fate::Stays if is_held(entry, now) => tell(key, tick),
        _ => {}
    }
    fate == Fate::Stays
}

/// Somebody holds the empty zone `key` here.
fn tell(key: u64, tick: u64) {
    let is_told = records::free() > SPARE && records::tell(records::EMPTY, &[key, 0, 0, 0, 0, 0, 0, tick]);
    count(if is_told { &TOLD } else { &UNSENT });
}

/// Every PC: somebody holds an empty zone.
pub(super) fn go(_: u32, _: u8, numbers: &Numbers) {
    ALL.holds(numbers[0]);
}

/// In the step `tick` that came of the look at the zone `key`, which `holds` hold.
pub(super) fn note(tick: u64, key: u64, fate: Fate, holds: i32) {
    LOOKS[fate as usize].fetch_add(1, Relaxed);
    SUM.fetch_add(built::more(0, key, tick, fate as u64), Relaxed);
    if fate != Fate::Lived {
        let all: u64 = LOOKS[1..].iter().map(|own| own.load(Relaxed)).sum();
        LAST[(all - 1) as usize % NAMED].set([tick, key, fate as u64, holds.max(0) as u64]);
    }
}

/// Another session begins.
pub(super) fn forget() {
    for own in LOOKS.iter().chain([&SUM, &ALONE]) {
        own.store(0, Relaxed);
    }
    ALL.clear();
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    let looks = [0, 1, 2].map(|i| LOOKS[i].load(Relaxed));
    for (name, own) in ["sown_ez_lived", "sown_ez_stays", "sown_ez_goes"].into_iter().zip(looks) {
        row.u64(name, own);
    }
    for (name, own) in [
        ("sown_ez_alone", &ALONE),
        ("sown_ez_told", &TOLD),
        ("sown_ez_unsent", &UNSENT),
        ("sown_ez_lost", &TAKEN),
    ] {
        row.u64(name, own.load(Relaxed));
    }
    row.hex_u64("sown_ez_sum", SUM.load(Relaxed));
    row.key("sown_ez_last");
    let all: u64 = looks[1..].iter().sum();
    for (i, at) in (all.saturating_sub(NAMED as u64)..all).enumerate() {
        let [tick, key, fate, holds] = LAST[at as usize % NAMED].get();
        if i > 0 {
            row.append_char(b'+');
        }
        row.append_u64(tick).append_char(b':').append_hex_u64(key);
        row.append_char(b':').append_u64(fate).append_char(b':').append_u64(holds);
    }
}
