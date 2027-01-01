//! WHETHER A BURST CAN TOUCH A GUIDED MISSILE (row 483): its bodies in the physics, for the log of a test (check=true). Nothing is
//! done about it.
//! MEASURED (missile483-0595u, both logs, the rings of damage and of events): in 3,893 a destroyer's gun made a burst, alike on both
//! PCs; a torpedo flew through it, alike in all 50 looks of `guided` until then, 53 m from its middle where it reaches 100. At the
//! end of 3,894 the physics of PC 2 told the burst of the torpedo, that of PC 1 told it of nothing (X4 posts an event for each thing
//! inside). So the torpedo died on PC 2 alone, six turrets lost their target there, and the PCs parted in 3,902. In
//! try7-fight-volley-0594 a burst of the same destroyer hit a missile on PC 1 alone. The torpedo's number was new and the same on
//! both PCs, so no pair of things that pass through each other (`passes`) can have been left over for it.
//! INFERENCE: its body is elsewhere, asleep or not there on one PC. None of our rows looks at a missile's body. This is to show it,
//! or that it is the burst.
//!
//! So every `EVERY` steps each guided missile in everybody's sectors has a line `e`: its key, the step, a number of how its bodies
//! stand, and these words: how each of its three bodies stands, 16 bits each (`undocked::Stands`: 1 it is there, 2 held, 4 asleep,
//! 8 it can be pushed); where the first and the second one are, in the scene, as X4 has it; how fast the first one is; and how
//! near a player is to the missile here.
//! AND IN EVERY STEP each of them that is within `CLOSE` metres of a burst has a line `a`, one for each burst: its key, the step, the
//! same number of its bodies, and these words: whose the burst is; what it hangs on; when it began; how far it reaches and how long
//! it lasts; where it is on that, which is a place in the zone only if it hangs on nothing but the zone; and where the missile is
//! in the zone.
//! In `PERF_NEXT`, with check=true alone: `sown_yp_lines`; `sown_yp_bare`, those with no body at all, `sown_yp_asleep`, those of whose
//! bodies one sleeps, and `sown_yp_sum`, a number of how all of them stood: the same on every PC, or a missile can be touched on
//! one of them alone. `sown_yp_place`, a number of where the bodies were: the same as long as the scenes of the PCs have one
//! middle. `sown_yp_bursts`, the lines `a`, and `sown_yp_burst_sum`, a number of them all: the same on every PC.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::area_damage_sensor::{self, proposed as sensor};
use x4::data::{component, destructible, jolt_body, jolt_motion_properties};
use x4::{Address, Row, lockstep, registry};

use super::events::count;
use super::undocked::Stands;
use super::{asks, attention, exhaust, guided, leave, told};
use crate::session::join::join_body::find_body;

/// The letter of the lines.
const LETTER: u8 = b'e';
/// From one look to the next, in steps,
const EVERY: u64 = 8;
/// and so many behind the full ones, for these have other lines.
const BEHIND: u64 = 5;
/// Bodies a thing can have.
const BODIES: usize = 3;
/// See `Stands`: it is there, and it sleeps.
const THERE: u32 = 1;
const ASLEEP: u32 = 4;
/// Words of a line.
const WORDS: usize = 7;
/// The letter of the lines for a missile near a burst,
const BURST: u8 = b'a';
/// and how near that is, in metres: a burst reaches 100, and a missile flies some 20 in a step.
const CLOSE: f32 = 300.0;
/// In a burst: where it is on what it hangs on,
const AT: usize = 0x40;
/// and how far it reaches.
const REACHES: usize = 0x188;

/// See the head for these.
static LINES: AtomicU64 = AtomicU64::new(0);
static BARE: AtomicU64 = AtomicU64::new(0);
static SLEEP: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static PLACE: AtomicU64 = AtomicU64::new(0);
static BURSTS: AtomicU64 = AtomicU64::new(0);
static BURST_SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&LINES, &BARE, &SLEEP, &SUM, &PLACE, &BURSTS, &BURST_SUM]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_yp_lines", LINES.load(Relaxed)).u64("sown_yp_bare", BARE.load(Relaxed));
    row.u64("sown_yp_asleep", SLEEP.load(Relaxed)).hex64("sown_yp_sum", SUM.load(Relaxed));
    row.hex64("sown_yp_place", PLACE.load(Relaxed)).u64("sown_yp_bursts", BURSTS.load(Relaxed));
    row.hex64("sown_yp_burst_sum", BURST_SUM.load(Relaxed));
}

/// Two numbers of 32 bits as one word.
pub(super) const fn pair(low: u32, high: u32) -> u64 {
    low as u64 | (high as u64) << 32
}

/// The square of how far two places in one zone are apart.
fn apart(one: [f32; 3], other: [f32; 3]) -> f32 {
    one.iter().zip(other).map(|(one, other)| (one - other) * (one - other)).sum()
}

/// Whether a burst is near the missile at `missile` (`CLOSE`). It is `at` from the middle of what it hangs on, which is at `hangs`;
/// None: that is the zone. How that is turned is left out, so a burst on a ship may be as far from there as `at` says, any way.
pub(super) fn is_close(at: [f32; 3], hangs: Option<[f32; 3]>, missile: [f32; 3]) -> bool {
    let Some(hangs) = hangs else { return apart(at, missile) <= CLOSE * CLOSE };
    let out = apart(at, [0.0; 3]);
    // (a + b)^2 <= 2 (a^2 + b^2): a little too many lines, and none too few.
    apart(hangs, missile) <= 2.0 * (CLOSE * CLOSE + out)
}

/// Where the thing with the runtime ID `runtime` is in the `zone` a burst is in; None: it is the zone, nothing, or elsewhere.
fn place_in(zone: Address, runtime: u64) -> Option<[f32; 3]> {
    let own =
        registry::find(runtime).map(Address::of).filter(|&own| own != zone && !attention::is_space(own))?;
    let flight = told::flight_of(own).filter(|flight| flight.parent == attention::runtime_of(zone))?;
    let [x, y, z, ..] = flight.pose;
    Some([x, y, z])
}

/// How the bodies stand, in one word, and whether none is there, and whether one that is there sleeps.
pub(super) fn all(stands: [u32; BODIES]) -> (u64, bool, bool) {
    let word = stands.iter().rev().fold(0, |sum, &own| sum << 16 | u64::from(own & 0xffff));
    let is_there = |own: &u32| own & THERE != 0;
    (word, !stands.iter().any(is_there), stands.iter().any(|own| is_there(own) && own & ASLEEP != 0))
}

/// The bodies of the live missile `own`: how each stands, where the first two are, how fast the first one is.
fn bodies(own: Address) -> ([u32; BODIES], [[u32; 3]; 3]) {
    let three = |at: Address| at.load_plain::<[u32; 3]>();
    let records = own.offset(destructible::PHYSICS_RECORDS).load_plain::<[Address; BODIES]>();
    let (mut stands, mut places) = ([0; BODIES], [[0; 3]; 3]);
    for which in 0..BODIES {
        let Some(body) = find_body(own, which as u32) else { continue };
        stands[which] = Stands::of(records[which], body.body, false).0;
        if which < 2 {
            places[which] = three(body.body.offset(jolt_body::proposed::POSITION));
        }
        if which == 0 && !body.motion.is_null() {
            places[2] = three(body.motion.offset(jolt_motion_properties::proposed::JOLT_MOTION_VELOCITY));
        }
    }
    (stands, places)
}

/// A line for each burst the live missile `own` with the key `key` is near to.
fn bursts(key: u64, own: Address, tick: u64) {
    let zone = own.offset(component::PARENT.offset).load_plain::<Address>();
    let Some(flight) = told::flight_of(own).filter(|_| attention::is_space(zone)) else { return };
    let [x, y, z, ..] = flight.pose;
    for burst in exhaust::listed(zone).filter(|&own| !exhaust::lasts(own)) {
        let at = burst.offset(AT).load_plain::<[f32; 3]>();
        let hangs = burst.offset(sensor::SOURCE).load_plain::<u64>();
        if !is_close(at, place_in(zone, hangs), [x, y, z]) {
            continue;
        }
        // Whose it is may be no more while it still lasts, so the look at that is one that may fail.
        let who = burst.offset(area_damage_sensor::OWNER).read::<Address>().filter(|who| !who.is_null());
        let who = who.and_then(|who| who.offset(component::RUNTIME_ID.offset).read::<u64>());
        let whose = who.and_then(leave::key_by_all).unwrap_or(0);
        let lasts = burst.offset(sensor::LASTS.offset).load_plain::<f64>() as f32;
        let reaches = burst.offset(REACHES).load_plain::<f32>();
        let words = [
            whose,
            leave::key_by_all(hangs).unwrap_or(0),
            burst.offset(sensor::BEGAN.offset).load_plain::<u64>(),
            pair(reaches.to_bits(), lasts.to_bits()),
            pair(at[0].to_bits(), at[1].to_bits()),
            pair(at[2].to_bits(), x.to_bits()),
            pair(y.to_bits(), z.to_bits()),
            0,
        ];
        asks::of_words(BURST, key, tick as u32, all(bodies(own).0).0, words, WORDS);
        count(&BURSTS);
        let sum = words.into_iter().fold(key, |sum, word| lockstep::mix(sum ^ word));
        BURST_SUM.fetch_add(lockstep::mix(sum ^ tick), Relaxed);
    }
}

/// Every PC after step `tick`.
pub(super) fn go(tick: u64) {
    if !asks::wanted() {
        return;
    }
    guided::all().for_each(|(key, own)| bursts(key, own, tick));
    if tick % EVERY != BEHIND {
        return;
    }
    for (key, own) in guided::all() {
        let (stands, [first, second, speed]) = bodies(own);
        let (word, is_bare, is_asleep) = all(stands);
        let words = [
            word,
            pair(first[0], first[1]),
            pair(first[2], second[0]),
            pair(second[1], second[2]),
            pair(speed[0], speed[1]),
            pair(speed[2], 0),
            attention::here(own) as u64,
            0,
        ];
        asks::of_words(LETTER, key, tick as u32, word, words, WORDS);
        count(&LINES);
        BARE.fetch_add(is_bare.into(), Relaxed);
        SLEEP.fetch_add(is_asleep.into(), Relaxed);
        SUM.fetch_add(lockstep::seed(0, tick, key, word, 0, 0), Relaxed);
        PLACE.fetch_add(lockstep::seed(0, tick, key, words[1], words[2], words[3]), Relaxed);
    }
}
