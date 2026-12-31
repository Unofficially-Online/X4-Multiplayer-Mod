//! WHETHER A SHIP HAS A BODY WAS ASKED ON SOME PCs ONLY. X4 gives a ship a body to be touched by where a player is near: it asks so
//! when the ship's nearness changes, and in each step only for the nearest (READING, 0x51aa10, 0x7cc810). One of the things it
//! asks is whether the ship is within 250 km of the scene's middle or of a player (0x7d7f60). So one that came into view
//! farther away got none, and gets none as long as its nearness stays, however close it comes.
//! While a sector is one player's the ships there are near on that PC alone. On the others their nearness rises again at the
//! hand-over: these ask anew, and the owner's PC does not.
//! MEASURED (gate27-df, gate33-df): b1395 came into b0239 in 2,800, seen on both PCs and with a body on neither. Behind the
//! hand-over of 4,405 it had a body on player 1's PC and none on player 2's, the owner's; every other ship there was alike.
//! WHAT THAT DOES. Behind each step of the physics X4 tells the autopilot of a ship with a body what pushes it (0xbfb00), and
//! writes that and the time among what the ship can do. So a look finds such a ship otherwise in that part in every round, no
//! put mends it, for a put makes no body, and the sector opens loud. That goes on: the same call carries what the ship can do
//! from one of its two places to the other. Without it X4 works it out in two steps, not in one, when a ship begins to travel
//! or ends it (0xea77f0 looks at each place by itself), and then draws the next time from the second one: 4,506 and 4,542.
//! And a thing that flies into the ship meets it on one PC.
//!
//! So every PC asks, in the same step, for each ship of a sector and of a ship, as X4 does when the nearness changes: behind the
//! step in which X4 has looked at all of it anew (`attention::looks_anew`), when a sector is handed over and when it opens,
//! when a ship crosses into one that is everybody's or is put once more, and with every new round of looks at one that is not
//! open yet. What a ship has that it is not to have it loses, what it lacks it gets.
//! `sown_wb_times`: sectors and ships it was done for. `sown_wb_sum`: a number of who has a body behind it, where the place is
//! everybody's: the same on every PC. Each PC's own: `sown_wb_got` and `sown_wb_lost`, unlike says that this was needed;
//! `sown_wb_ships`, ships asked; `sown_wb_us`, the longest. In the log of a test `B` names those that got one (1) or lost it (2).
//! A RECORD IS NO BODY. X4 keeps a record for each body of a ship and takes that for the body; the body is in the scene. MEASURED
//! (rooms191-0566): 3f7bd stood in 98fcb behind its hand-over in 5,047 with two bodies on player 1's PC, the owner's, and with
//! none in the scene on player 2's, while `sown_wb_sum` was alike, for it asked for the record. The row of sums at the opening of
//! 5,417, which goes by the record, had 985 and 983 live bodies there: the record led to none, and not to one in another scene.
//! In row194-0567-pieces it was the owner's PC that posed two bodies less, and four steps behind the opening of 3,496 a fighter
//! there flew on otherwise; whether for this is not known. Nor how a record comes to lead to nothing. So the number asks for the
//! live body now, and `sown_wb_hollow` counts the ships whose record led to none, each PC's own (goal 0). `B` says why, on top of
//! the above: 4 the record has no body, 8 that one has no number, 12 its number is free or another's; 32 more when the record is
//! of another scene than X4's first, and 64 when it is the second of the ship's two that leads to none.
//! Such a ship gets its bodies anew, like one that has none: X4 would never do it, for it sees the record. The empty record is
//! let go by hand, not by X4: that takes out of the scene what has the number of the body, whoever it is (READING, 0x13c4bf0).
//! What the ship still has of the other body X4 takes away itself. `sown_wb_filled`: ships that got theirs so, each PC's own;
//! it is `sown_wb_hollow` but for ships that are not to have a body now.
//! A WRECK WAS LEFT OUT, for X4 says of what is left of a ship that it is no ship (0x7c9190). It asks for a wreck's bodies as for
//! a ship's, by the same 250 km (READING, 0x51aa10, 0x7d7f60). MEASURED (hollow207-0568-rooms, both logs): the wreck 7db81, a
//! small fighter that had come into 98fcb under its owner, was posed with two bodies on player 1's PC, the owner's, in all five
//! posings from 5,058 to 5,414, and with none on player 2's. Nothing else was posed on one PC alone. The sums at the opening of
//! 5,386 had 1,026 and 1,024 bodies, the sector opened as unlike, and the numbers of the posings stayed unlike. That the looks
//! found it otherwise by this wreck is INFERENCE: what drifts with a body is in them (`adrift`). In rooms191-0566 it was a ship
//! of the same kind, 3f7bd, from the same fight, taken above for one with an empty record; `sown_wb_hollow` was 0 in both games
//! played since, so that it was a wreck as well is INFERENCE. So each wreck of a ship is asked like a ship. Each PC's own:
//! `sown_wb_wrecks`, how many were, above 0, for in a place that is not open yet a PC that is behind asks later (`place`); and
//! `sown_wb_wrecks_else`, those that got or lost bodies, above 0 says that this was needed. `sown_wb_sum` has them, too.
//! Not covered: what neither is nor was a ship. X4 asks for a station and a container by their nearness alone, so they come to
//! the same (READING). And the PCs' nearness itself while a sector is not open yet: X4 looks at it once a second.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{destructible, jolt_body_id, physics_body, physics_body_record, physics_scene};
use x4::{Address, Cell, Row, gate, image, lockstep, os, registry};

use super::events::count;
use super::pieces::us_since;
use super::poses::{Waiting, add, due};
use super::{
    Decides, PLAN, asks, decides, equal, highways, leave, local, missed, pieces, pilot, solid, travel,
};
use crate::perf::pipe_path;
use crate::session::join::join_body::find_body;

/// The letter of a test's line.
const LETTER: u8 = b'B';
/// Sectors and ships that wait at most.
const ROOM: usize = 1 << 8;
/// What the number is made of, "X4LBODIE".
const DOMAIN: u64 = 0x5834_4c42_4f44_4945;

/// What waits: a sector's or a ship's runtime ID, and behind which step,
static WAITING: [Cell<Waiting>; ROOM] = [const { Cell::new((0, 0)) }; ROOM];
/// and how many.
static USED: AtomicUsize = AtomicUsize::new(0);

/// See the head.
static TIMES: AtomicU64 = AtomicU64::new(0);
/// See the head.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See the head.
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// See the head.
static GOT: AtomicU64 = AtomicU64::new(0);
/// See the head.
static LOST: AtomicU64 = AtomicU64::new(0);
/// See the head.
static HOLLOW: AtomicU64 = AtomicU64::new(0);
/// See the head.
static FILLED: AtomicU64 = AtomicU64::new(0);
/// See the head.
static MAX_US: AtomicU64 = AtomicU64::new(0);
/// See the head.
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// See the head.
static WRECKS_ELSE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    USED.store(0, Relaxed);
    [&TIMES, &SUM, &SHIPS, &GOT, &LOST, &HOLLOW, &FILLED, &MAX_US, &WRECKS, &WRECKS_ELSE]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step: X4 looks in the next one how near somebody is to the sector or ship with the runtime ID `runtime`
/// and to all in it. Behind that one it is asked for their bodies.
pub(super) fn begins(runtime: u64) {
    if runtime != 0 {
        add(&WAITING, &USED, (runtime, gate::tick() + 1));
    }
}

/// How the live thing at `own` stands now: `Some(true)`, every PC works it out; `Some(false)`, too, but its sector is not open
/// yet; None: one PC does, or the others have yet to make up for the steps they missed.
fn place(own: Address) -> Option<bool> {
    let sector = local::sector_key(own.value());
    let stands = PLAN.place_of(sector).filter(|&place| equal::is_standing(place));
    match stands {
        Some(place) => (!missed::is_behind(place)).then_some(false),
        None => (decides(sector) == Decides::Everyone).then_some(true),
    }
}

/// Every PC after step `tick`: see the head.
pub(super) fn go(tick: u64) {
    if USED.load(Relaxed) == 0 {
        return;
    }
    let mut those = [0; ROOM];
    let many = due(&WAITING, &USED, tick, &mut those);
    if many == 0 {
        return;
    }
    let from = os::performance_counter();
    pipe_path::before_lock(); // a pass at work goes over what makes ships fly
    travel::between_steps(|| {
        for own in those[..many].iter().filter_map(|&own| registry::find(own)).map(Address::of) {
            let Some(is_open) = place(own) else { continue };
            count(&TIMES);
            let sum = ask_all(own, is_open);
            if is_open {
                SUM.store(more(SUM.load(Relaxed), tick, sum), Relaxed);
            }
        }
    });
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// Every ship and wreck of one in the live `place`, and that itself if it is one, gets what it is to have. A number of who has a
/// body now.
/// `is_open`: the place is everybody's.
fn ask_all(place: Address, is_open: bool) -> u64 {
    let Some(many) = pieces::under(place, &travel::MET) else {
        return 0;
    };
    let mut sum = 0_u64;
    for runtime in travel::MET[..many].iter().map(Cell::get) {
        let ship = registry::find(runtime).map(Address::of).filter(|&own| pilot::is_or_was_ship(own));
        let Some(ship) = ship else { continue };
        let is_wreck = !pilot::is_ship(ship);
        let hollow = hollow(ship);
        if hollow.is_some() {
            count(&HOLLOW);
            lets_go(ship);
        }
        let Some([goes, comes]) = highways::ask_for_bodies(ship, |_| true) else { continue };
        count(if is_wreck { &WRECKS } else { &SHIPS });
        WRECKS_ELSE.fetch_add((is_wreck && (goes || comes)).into(), Relaxed);
        GOT.fetch_add(comes.into(), Relaxed);
        FILLED.fetch_add((comes && hollow.is_some()).into(), Relaxed);
        LOST.fetch_add(goes.into(), Relaxed);
        let Some(key) = leave::key_by_all(runtime) else { continue };
        sum = sum.wrapping_add(has(key, find_body(ship, 0).is_some()));
        if is_open && !is_wreck {
            solid::seen(ship, key);
        }
        if (goes || comes || hollow.is_some()) && asks::wanted() {
            asks::listed(LETTER, key, u16::from(comes) | u16::from(goes) << 1 | hollow.unwrap_or(0));
        }
    }
    sum
}

/// X4's records of the two bodies of the live `ship`; null: it has none.
fn records_of(ship: Address) -> [Address; 2] {
    ship.offset(destructible::PHYSICS_RECORDS).load_plain()
}

/// Whether each of these records of the live `ship` leads to no live body.
fn are_hollow(ship: Address, [first, second]: [Address; 2]) -> [bool; 2] {
    let is = |which, record: Address| !record.is_null() && find_body(ship, which).is_none();
    [is(0, first), is(1, second)]
}

/// The live `ship` has a record of a body that leads to no live one: why, as the line of a test says it.
fn hollow(ship: Address) -> Option<u16> {
    let records = records_of(ship);
    let which = are_hollow(ship, records).iter().position(|&own| own)?;
    let word = |at: usize| records[which].offset(at).load_plain::<Address>();
    let body = word(physics_body_record::proposed::BODY);
    let number = (!body.is_null()).then(|| body.offset(physics_body::proposed::ID).load_plain::<u32>());
    let first = image::read_global::<Address>(&physics_scene::global::MAIN);
    let is_first =
        first.is_some_and(|first| first.value() == word(physics_body_record::proposed::SCENE).value());
    Some(why(number, is_first, which != 0))
}

/// The live `ship` has no record any more that leads to nothing, and no body: see the head.
fn lets_go(ship: Address) {
    let records = records_of(ship);
    let left = kept(records, are_hollow(ship, records), Address::NULL);
    ship.offset(destructible::PHYSICS_RECORDS).store_plain::<[Address; 2]>(left);
    highways::takes_bodies(ship);
}

/// The `records` that lead to a body; for the others `none`.
pub(super) fn kept<T: Copy>(records: [T; 2], are_hollow: [bool; 2], none: T) -> [T; 2] {
    core::array::from_fn(|which| if are_hollow[which] { none } else { records[which] })
}

/// Why a record leads to no live body: `number` of its body, None: it has no body. `is_first`: its scene is X4's first.
/// `is_second`: it is the ship's second.
pub(super) const fn why(number: Option<u32>, is_first: bool, is_second: bool) -> u16 {
    let why = match number {
        None => 1,
        Some(jolt_body_id::proposed::INVALID) => 2,
        Some(_) => 3,
    };
    why << 2 | (!is_first as u16) << 5 | (is_second as u16) << 6
}

/// What the ship with this `key` adds to the number of one time, in whatever order they come.
pub(super) const fn has(key: u64, has_body: bool) -> u64 {
    lockstep::mix(lockstep::mix(key) ^ has_body as u64)
}

/// `before` with one time more, in step `tick`, whose ships came to `sum`.
pub(super) const fn more(before: u64, tick: u64, sum: u64) -> u64 {
    lockstep::seed(before ^ DOMAIN, tick, sum, 0, 0, 0)
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wb_times", TIMES.load(Relaxed)).hex_u64("sown_wb_sum", SUM.load(Relaxed));
    row.u64("sown_wb_ships", SHIPS.load(Relaxed)).u64("sown_wb_got", GOT.load(Relaxed));
    row.u64("sown_wb_lost", LOST.load(Relaxed)).u64("sown_wb_us", MAX_US.load(Relaxed));
}

/// Its part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_wb_hollow", HOLLOW.load(Relaxed)).u64("sown_wb_filled", FILLED.load(Relaxed));
    row.u64("sown_wb_wrecks", WRECKS.load(Relaxed)).u64("sown_wb_wrecks_else", WRECKS_ELSE.load(Relaxed));
}
