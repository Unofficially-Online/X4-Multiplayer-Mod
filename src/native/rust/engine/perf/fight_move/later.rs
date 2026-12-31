//! Calls a ship's Move makes that change what other ships read. A participant lists them; the frame thread runs them
//! after the batch, in the order of the walk (item, then the order inside the item): the same on every client whatever
//! the threads did, and per ship X4's own order (its bodies, zone, attention, flight, then the people and guns on
//! board).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, lockstep, os, tls};

use super::batch::{self, Both, CAP, SLOTS};
use super::owned;

/// What is listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Kind {
    /// Object::CheckZoneChange(object, 0, 0).
    Zone = 0,
    /// The object's attention refresh.
    Attention = 1,
    /// The flight upkeep of a navigation controller (`extra`: the game time's bits).
    Flight = 2,
    /// An NPC's Move.
    Npc = 3,
    /// A signal leak's Move.
    Leak = 4,
    /// A weapon's or turret's Move.
    Weapon = 5,
    /// The bodies a ship's Move gives up or makes (`sites::body`).
    Body = 6,
    /// The sign a ship without an owner gets near a player.
    Claim = 7,
    /// A dock's Move: its ship is not in it (`stations`).
    Bay = 8,
    /// The Move of a ship that leaves its dock (`stations`).
    Ship = 9,
    /// The attention a station's module asks for in its Move (`stations`).
    Module = 10,
    /// A detector's or a trigger's Move (`stations`).
    Detector = 11,
}

/// The kinds.
const KINDS: usize = 12;
/// The digest has four bits for a kind.
const _: () = assert!(KINDS <= 16);
/// Of them the ships' own; the rest are the stations'.
const SHIP_KINDS: usize = 8;
/// Their row fields.
const NAMES: [&str; KINDS] = [
    "fm_zone",
    "fm_att",
    "fm_flight",
    "fm_npc",
    "fm_leak",
    "fm_gun",
    "fm_body",
    "fm_claim",
    "fm_bay",
    "fm_dock_ship",
    "fm_module",
    "fm_detector",
];
/// The fields of their time.
const TIMES: [&str; KINDS] = [
    "fm_zone_ns",
    "fm_att_ns",
    "fm_flight_ns",
    "fm_npc_ns",
    "fm_leak_ns",
    "fm_gun_ns",
    "fm_body_ns",
    "fm_claim_ns",
    "fm_bay_ns",
    "fm_dock_ship_ns",
    "fm_module_ns",
    "fm_detector_ns",
];
/// One walk of this many is timed call by call; its times count for all of them.
pub(super) const TIMED_EVERY: u64 = 16;
/// Calls one participant can list in one walk.
const PER_SLOT: usize = 8192;

/// One listed call.
#[derive(Clone, Copy)]
struct Call {
    /// What to run.
    kind: Kind,
    /// On which object.
    object: usize,
    /// The object's runtime ID when it was listed (0: a controller, which has none).
    id: u64,
    /// The kind's argument.
    extra: u64,
}

/// An empty entry.
const NOTHING: Call = Call { kind: Kind::Zone, object: 0, id: 0, extra: 0 };
/// The lists, each written by its participant alone.
static CALLS: [Cell<[Call; PER_SLOT]>; SLOTS] = [const { Cell::new([NOTHING; PER_SLOT]) }; SLOTS];
/// Their lengths.
static COUNT: [Cell<u32>; SLOTS] = [const { Cell::new(0) }; SLOTS];

/// Where one walk item's calls stand.
#[derive(Clone, Copy)]
struct Span {
    /// The participant that ran the item.
    slot: u8,
    /// Its first call.
    start: u32,
    /// Past its last call.
    end: u32,
}

/// Per walk item, written by the participant that ran it.
static SPANS: Cell<[Span; CAP]> = Cell::new([Span { slot: 0, start: 0, end: 0 }; CAP]);

/// Calls run after a batch, by kind.
static RUN: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
/// Their time (one walk of `TIMED_EVERY`, times that number).
static TIME: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
/// Walks run so far.
static TURN: AtomicU64 = AtomicU64::new(0);
/// Calls whose object was gone when their turn came.
static GONE: Both = Both::new();
/// Calls that found the list full and were dropped into the open walk (must stay 0: no proof counts otherwise).
static FULL: Both = Both::new();
/// Calls run behind the batches of owned sectors, by kind: each PC's own.
static OWN_RUN: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
/// Their time (one batch of `TIMED_EVERY`, times that number).
static OWN_TIME: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
/// Such batches so far.
static OWN_TURN: AtomicU64 = AtomicU64::new(0);
/// Digest of every (item, kind, ID) run so far: equal on all clients while the walk is the same.
static DIGEST: AtomicU64 = AtomicU64::new(0);

/// The walk under way (its listing and its listed calls) is one that is timed.
pub(super) fn timed() -> bool {
    TURN.load(Relaxed).is_multiple_of(TIMED_EVERY)
}

/// Frame thread, before the batch.
pub(super) fn open() {
    for count in &COUNT {
        count.set(0);
    }
}

/// Participant `slot` begins an item: where its calls will start.
pub(super) fn begin(slot: usize) -> u32 {
    COUNT[slot].get()
}

/// Participant `slot` ended item `i`, whose calls began at `start`.
pub(super) fn end(slot: usize, i: usize, start: u32) {
    SPANS.set_at(i, Span { slot: slot as u8, start, end: COUNT[slot].get() });
}

/// Called by the hook of `kind`: true when the caller is a participant and the call is listed; the hook then returns.
/// False everywhere else (one relaxed load while no batch runs).
#[inline]
pub(crate) fn later(kind: Kind, object: usize, extra: u64) -> bool {
    batch::is_open() && list(kind, object, extra)
}

/// The slow half of `later`: a batch is open.
#[inline(never)]
fn list(kind: Kind, object: usize, extra: u64) -> bool {
    let Some(slot) = batch::slot() else { return false };
    let n = COUNT[slot].get();
    if n as usize >= PER_SLOT {
        FULL.add(1);
        return false;
    }
    let id = if kind == Kind::Flight { 0 } else { runtime_id(object) };
    CALLS[slot].set_at(n as usize, Call { kind, object, id, extra });
    COUNT[slot].set(n + 1);
    true
}

/// The runtime ID at `object` (0: unreadable).
fn runtime_id(object: usize) -> u64 {
    Address::new(object).offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)
}

/// Frame thread, every participant gone: run the calls of items 0..count in order, an item's on the random word `word`
/// gives it (the caller puts the thread's back). An owned sector's are counted by themselves: no other PC has them.
pub(super) fn run(count: usize, word: impl Fn(usize) -> u64) {
    let is_common = owned::sector() == 0;
    let mut digest = DIGEST.load(Relaxed);
    let (runs, times, turn) = if is_common { (&RUN, &TIME, &TURN) } else { (&OWN_RUN, &OWN_TIME, &OWN_TURN) };
    let timed = turn.fetch_add(1, Relaxed).is_multiple_of(TIMED_EVERY);
    for i in 0..count {
        let span = SPANS.at(i);
        if span.start < span.end {
            tls::set_random_word(word(i));
        }
        for k in span.start..span.end {
            let call = CALLS[usize::from(span.slot)].at(k as usize);
            digest = lockstep::mix(digest ^ call.id ^ ((i as u64) << 40) ^ ((call.kind as u64) << 60));
            if call.kind != Kind::Flight && runtime_id(call.object) != call.id {
                GONE.add(1);
                continue;
            }
            runs[call.kind as usize].fetch_add(1, Relaxed);
            let start = if timed { os::now_ns() } else { 0 };
            super::sites::run(call.kind, call.object, call.extra);
            if timed {
                let spent = os::now_ns().saturating_sub(start);
                times[call.kind as usize].fetch_add(spent * TIMED_EVERY, Relaxed);
            }
        }
    }
    if is_common {
        DIGEST.store(digest, Relaxed);
    }
}

/// Fields fm_*.
pub(super) fn fields(row: &mut Row<'_>) {
    let kinds = if super::stations::requested() { KINDS } else { SHIP_KINDS };
    for (name, count) in NAMES.iter().zip(&RUN).take(kinds).chain(TIMES.iter().zip(&TIME).take(kinds)) {
        row.u64(name, count.load(Relaxed));
    }
    row.u64("fm_gone", GONE.common());
    row.u64("fm_full", FULL.common());
    row.u64("fm_dg", DIGEST.load(Relaxed));
}

/// Fields sown_oh_*.
pub(super) fn own_fields(row: &mut Row<'_>) {
    row.u64("sown_oh_later", OWN_RUN.iter().map(|count| count.load(Relaxed)).sum());
    row.u64("sown_oh_gone", GONE.own());
    row.u64("sown_oh_full", FULL.own());
}

/// The part of the `PERF_NEWER` row, with X4MP_SECTOR_HELPERS alone: `kind:calls:microseconds` of the calls behind the batches of
/// owned sectors, the kinds by their numbers (`Kind`).
pub(crate) fn own_kinds(row: &mut Row<'_>) {
    if !owned::requested() {
        return;
    }
    row.key("sown_oh_kinds");
    for (kind, (count, time)) in OWN_RUN.iter().zip(&OWN_TIME).enumerate() {
        if kind != 0 {
            row.append_char(b',');
        }
        row.append_uint(kind as u32).append_char(b':').append_u64(count.load(Relaxed));
        row.append_char(b':').append_u64(time.load(Relaxed) / 1_000);
    }
}
