//! What X4 has found out about the ways of a station's small traffic is not found out again (`X4MP_LANE_WAYS=2`, unset
//! `0`; `1` asks X4 every time and compares; `0/2`: client 1's, client 2's: a test's, every client gives the same
//! answers).
//!
//! When a zone's small traffic is laid, a job of X4's (0x8ad220) looks for every pair of the zone's things for the
//! nearest way point at which a craft fits beside the other thing and from which a way leads out, or to which one
//! leads in. It goes through all way points for each pair. For each it asks the other thing's octree whether the place
//! is free, and then walks the lanes from there to a way out. Both answers are the same for every pair that asks them:
//! at a big station that is most of the job. X4 alone lets the job run beside its frames. Here every client waits for
//! it at the end of the step, and the game stands for seconds.
//!
//! One job remembers both answers until it ends:
//! - a place beside a thing is free or it is not: by the thing's ID and the bits of the place;
//! - a way that is there stays, for the job only adds way points and lanes; "no way" holds until it has added one.
//!
//! A second job beside the first one asks X4 as ever (`lw_busy`). What does not fit into a table is asked again.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, guard, image, os};

use super::v3_register;

/// X4's walk over every pair of the zone's things: the whole time in question.
const PAIRS: u32 = 0x8b_9520;
/// The nearest way point beside a thing.
const NEAREST: u32 = 0x8b_09c0;
/// Whether a way leads out from a way point, or in to it.
const WAY: u32 = 0x8b_06b0;
/// Whether a place in a thing's octree is free.
const FREE: u32 = 0x108_e130;
/// The hooks, by the function they stand before.
const HOOKS: usize = 4;
/// X4's calls that are ours.
const CALL_COUNT: usize = 12;
/// The calls.
static CALLS: [Fact; CALL_COUNT] = [
    Fact::new(0x8a_de85, &[], None, PAIRS, SiteKind::Call, 0),
    Fact::new(0x8b_9b57, &[], None, NEAREST, SiteKind::Call, 0),
    Fact::new(0x8b_9b90, &[], None, NEAREST, SiteKind::Call, 0),
    Fact::new(0x8b_9bd5, &[], None, NEAREST, SiteKind::Call, 0),
    Fact::new(0x8b_9c12, &[], None, NEAREST, SiteKind::Call, 0),
    Fact::new(0x8b_a220, &[], None, NEAREST, SiteKind::Call, 0),
    Fact::new(0x8b_a29b, &[], None, NEAREST, SiteKind::Call, 0),
    Fact::new(0x8b_a2d8, &[], None, NEAREST, SiteKind::Call, 0),
    Fact::new(0x8b_a335, &[], None, NEAREST, SiteKind::Call, 0),
    Fact::new(0x8b_10b3, &[], None, WAY, SiteKind::Call, 0),
    Fact::new(0x8b_10d1, &[], None, WAY, SiteKind::Call, 0),
    Fact::new(0x8b_105b, &[], None, FREE, SiteKind::Call, 0),
];

/// (job, map, things, first list, second list).
type Pairs = extern "C" fn(usize, usize, usize, usize, usize) -> usize;
/// (job, out, map, place, box out, kind, the thing's ID, in or out).
type Nearest = extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize;
/// (job, map, the way point's key, 1 from it and 0 to it).
type Way = extern "C" fn(usize, usize, usize, usize) -> u8;
/// (octree, place, room asked for).
type Free = extern "C" fn(usize, usize, f32) -> u8;

/// The map's words that change when the job adds something: how many way points, lanes and lanes' ends it has.
const COUNTS: [usize; 3] = [0x28, 0x13_c6e0, 0x13_c718];

/// Asks X4 every time and compares. 2: what is known is not asked again.
const COMPARE: u32 = 1;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(v3_register::UNREAD);
/// Not tried in this session.
const UNTRIED: u32 = 0;
/// X4's calls are ours.
const ARMED: u32 = 1;
/// They are not: X4 does what it does.
const REFUSED: u32 = 2;
/// The calls.
static STATE: AtomicU32 = AtomicU32::new(UNTRIED);
/// Our patches of them.
static SITES: [Site; CALL_COUNT] = [const { Site::new() }; CALL_COUNT];
/// Our jumps' bytes.
const PAGE: usize = 4096;
/// The jumps, one for each hook (kept across sessions).
static STUBS: [Cell<Option<Stub<PAGE>>>; HOOKS] = [const { Cell::new(None) }; HOOKS];

/// The thread whose job remembers, 0 none. The tables are that thread's.
static OWNER: AtomicU32 = AtomicU32::new(0);
/// The job's number: entries of older ones are nothing.
static ROUND: AtomicU64 = AtomicU64::new(0);
/// The thing beside which the job looks now.
static THING: AtomicU64 = AtomicU64::new(0);

/// Rows of a table looked at for one key.
const PROBES: usize = 8;
/// Places: the job's number and the answer, the thing, the place's bits.
static PLACES: [[AtomicU64; 4]; 1 << 17] = [const { [const { AtomicU64::new(0) }; 4] }; 1 << 17];
/// Ways: the job's number and the answer, the way point and the direction, `COUNTS` when it was asked.
static WAYS: [[AtomicU64; 5]; 1 << 14] = [const { [const { AtomicU64::new(0) }; 5] }; 1 << 14];

/// Jobs that remembered.
static JOBS: AtomicU64 = AtomicU64::new(0);
/// Jobs that found another one at it.
static BUSY: AtomicU64 = AtomicU64::new(0);
/// Their time, all and the longest.
static TIME: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Places: asked, known.
static PLACE_COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Ways: asked, known.
static WAY_COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// A "no way" asked again because the job had added something.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Entries written over another one of the same job.
static PUSHED: AtomicU64 = AtomicU64::new(0);
/// Compare: X4's answer was another one (must stay 0).
static WRONG: AtomicU64 = AtomicU64::new(0);

/// The switch, this client's part of it, read once: `COMPARE`, 2, anything else is off.
fn mode() -> u32 {
    v3_register::read(c"X4MP_LANE_WAYS", &MODE)
}

/// The part is asked for.
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// What is known is not asked again.
pub(super) fn remembers() -> bool {
    mode() == 2
}

/// Frame thread, a step begins: X4's calls are ours from the first one on.
pub(crate) fn step_begin() {
    if requested() && STATE.load(Relaxed) == UNTRIED {
        let taken = (0..CALL_COUNT).all(take_over);
        if !taken {
            let _ = put_back();
        }
        STATE.store(if taken { ARMED } else { REFUSED }, Relaxed);
    }
}

/// The hook of a call that goes to `target`, and its place among them.
fn hook(target: u32) -> (usize, Code) {
    match target {
        PAIRS => (0, Code::of::<Pairs>(pairs)),
        NEAREST => (1, Code::of::<Nearest>(nearest)),
        WAY => (2, Code::of::<Way>(way)),
        _ => (3, Code::of::<Free>(free)),
    }
}

/// X4's call `n` goes to its hook; false: it was not X4's.
fn take_over(n: usize) -> bool {
    let (site, fact) = (&SITES[n], &CALLS[n]);
    if site.installed() {
        return true;
    }
    if !image::mapped(fact.rva) || !image::mapped(fact.target) {
        return false;
    }
    let (which, code) = hook(fact.target);
    site.aim_call(fact, c"lane_ways", None);
    let stub = STUBS[which].get().or_else(|| Stub::near(fact, code, |start| site.reaches(start)));
    let Some(stub) = stub else { return false };
    STUBS[which].set(Some(stub));
    site.aim_call(fact, c"lane_ways", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// X4's calls as they were; false: one did not go back.
fn put_back() -> bool {
    SITES.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back)
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.store(UNTRIED, Relaxed);
    put_back()
}

/// This thread's job remembers.
fn mine() -> bool {
    OWNER.load(Relaxed) == os::thread_id()
}

/// Where `key` stands in a table of job `round`, or where it goes: the row, and whether it is there.
fn row_of<const WORDS: usize>(table: &[[AtomicU64; WORDS]], round: u64, key: &[u64]) -> (usize, bool) {
    let mixed = key.iter().fold(0xcbf2_9ce4_8422_2325_u64, |sum, word| {
        let sum = (sum ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        sum ^ (sum >> 32)
    });
    let at = |step: usize| (mixed as usize).wrapping_add(step) & (table.len() - 1);
    for step in 0..PROBES {
        let row = &table[at(step)];
        if row[0].load(Relaxed) >> 1 != round {
            return (at(step), false);
        }
        if key.iter().zip(&row[1..]).all(|(word, kept)| kept.load(Relaxed) == *word) {
            return (at(step), true);
        }
    }
    PUSHED.fetch_add(1, Relaxed);
    (at((mixed >> 61) as usize), false)
}

/// Writes `words` and the answer into a row.
fn keep<const WORDS: usize>(
    row: &[AtomicU64; WORDS],
    round: u64,
    yes: bool,
    words: impl Iterator<Item = u64>,
) {
    row[0].store((round << 1) | u64::from(yes), Relaxed);
    for (kept, word) in row[1..].iter().zip(words) {
        kept.store(word, Relaxed);
    }
}

/// What X4 answers, compared with what was known; else what was known alone.
fn answer(known: Option<bool>, ask: impl FnOnce() -> bool) -> bool {
    match known {
        Some(known) if mode() != COMPARE => known,
        Some(known) => {
            let yes = ask();
            WRONG.fetch_add(u64::from(yes != known), Relaxed);
            yes
        }
        None => ask(),
    }
}

/// In the place of the job's walk over the pairs.
extern "C" fn pairs(job: usize, map: usize, things: usize, first: usize, second: usize) -> usize {
    let Some(own) = image::address(PAIRS).as_c_fn::<Pairs>() else { return 0 };
    if OWNER.compare_exchange(0, os::thread_id(), AcqRel, Acquire).is_err() {
        BUSY.fetch_add(1, Relaxed);
        return own(job, map, things, first, second);
    }
    ROUND.fetch_add(1, Relaxed);
    THING.store(0, Relaxed);
    let start = os::now_ns();
    guard::finally(
        || own(job, map, things, first, second),
        || {
            let time = os::now_ns().saturating_sub(start);
            JOBS.fetch_add(1, Relaxed);
            TIME[0].fetch_add(time, Relaxed);
            TIME[1].fetch_max(time, Relaxed);
            OWNER.store(0, Release);
        },
    )
}

/// In the place of the eight calls for the nearest way point: beside which thing the places are asked for.
#[allow(clippy::too_many_arguments, reason = "X4's")]
extern "C" fn nearest(
    job: usize,
    out: usize,
    map: usize,
    place: usize,
    size: usize,
    kind: usize,
    thing: usize,
    ends: usize,
) -> usize {
    if mine() {
        THING.store(thing as u64, Relaxed);
    }
    let own = image::address(NEAREST).as_c_fn::<Nearest>();
    own.map_or(0, |own| own(job, out, map, place, size, kind, thing, ends))
}

/// In the place of the two questions for a way.
extern "C" fn way(job: usize, map: usize, point: usize, from: usize) -> u8 {
    let ask = || image::address(WAY).as_c_fn::<Way>().is_some_and(|own| own(job, map, point, from) != 0);
    if !mine() {
        return u8::from(ask());
    }
    WAY_COUNTS[0].fetch_add(1, Relaxed);
    let round = ROUND.load(Relaxed);
    let key = [point as u64 | u64::from(from & 0xff != 0)];
    let counts = COUNTS.map(|at| Address::new(map).offset(at).load_plain::<u64>());
    let (at, there) = row_of(&WAYS, round, &key);
    let row = &WAYS[at];
    let yes = row[0].load(Relaxed) & 1 != 0;
    let holds = there && (yes || counts.iter().zip(&row[2..]).all(|(now, then)| then.load(Relaxed) == *now));
    WAY_COUNTS[1].fetch_add(u64::from(holds), Relaxed);
    AGAIN.fetch_add(u64::from(there && !holds), Relaxed);
    let yes = answer(holds.then_some(yes), ask);
    if !holds {
        keep(row, round, yes, key.into_iter().chain(counts));
    }
    u8::from(yes)
}

/// In the place of the question for a free place.
extern "C" fn free(octree: usize, place: usize, room: f32) -> u8 {
    let ask = || image::address(FREE).as_c_fn::<Free>().is_some_and(|own| own(octree, place, room) != 0);
    let thing = THING.load(Relaxed);
    if !mine() || thing == 0 || room.to_bits() != 0 {
        return u8::from(ask());
    }
    PLACE_COUNTS[0].fetch_add(1, Relaxed);
    let round = ROUND.load(Relaxed);
    let [x, y, z]: [u32; 3] = Address::new(place).load_plain();
    let key = [thing, u64::from(x) | (u64::from(y) << 32), u64::from(z)];
    let (at, there) = row_of(&PLACES, round, &key);
    let row = &PLACES[at];
    let known = there.then(|| row[0].load(Relaxed) & 1 != 0);
    PLACE_COUNTS[1].fetch_add(u64::from(there), Relaxed);
    let yes = answer(known, ask);
    if !there {
        keep(row, round, yes, key.into_iter());
    }
    u8::from(yes)
}

/// The `PERF_ENGINE` row's fields (cumulative).
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("lw", STATE.load(Relaxed));
    row.uint("lw_mode", mode());
    for (name, value) in [
        ("lw_jobs", &JOBS),
        ("lw_busy", &BUSY),
        ("lw_ns", &TIME[0]),
        ("lw_long_ns", &TIME[1]),
        ("lw_places", &PLACE_COUNTS[0]),
        ("lw_places_known", &PLACE_COUNTS[1]),
        ("lw_ways", &WAY_COUNTS[0]),
        ("lw_ways_known", &WAY_COUNTS[1]),
        ("lw_ways_again", &AGAIN),
        ("lw_pushed", &PUSHED),
        ("lw_wrong", &WRONG),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each function has its calls, and each hook stands before one function.
    #[test]
    fn every_call_has_its_hook() {
        let of = |target| CALLS.iter().filter(|call| call.target == target).count();
        assert_eq!([PAIRS, NEAREST, WAY, FREE].map(of), [1, 8, 2, 1]);
        assert_eq!([PAIRS, NEAREST, WAY, FREE].map(|target| hook(target).0), [0, 1, 2, 3]);
        assert!(CALLS.iter().enumerate().all(|(n, call)| CALLS[n + 1..].iter().all(|o| o.rva != call.rva)));
    }

    /// An entry is found by its whole key and only in its job.
    #[test]
    fn an_entry_is_its_key_in_its_job() {
        static TABLE: [[AtomicU64; 4]; 16] = [const { [const { AtomicU64::new(0) }; 4] }; 16];
        let key = [7, 1 << 40, 3];
        let (at, there) = row_of(&TABLE, 1, &key);
        assert!(!there);
        keep(&TABLE[at], 1, true, key.into_iter());
        assert_eq!(row_of(&TABLE, 1, &key), (at, true));
        assert_eq!(TABLE[at][0].load(Relaxed), 3);
        assert!(!row_of(&TABLE, 1, &[7, 1 << 40, 4]).1);
        assert!(!row_of(&TABLE, 1, &[8, 1 << 40, 3]).1);
        assert!(!row_of(&TABLE, 2, &key).1);
    }

    /// A full table gives a row all the same, and what is written there is found.
    #[test]
    fn a_full_table_forgets() {
        static TABLE: [[AtomicU64; 2]; 8] = [const { [const { AtomicU64::new(0) }; 2] }; 8];
        for key in 1..=64_u64 {
            let (at, there) = row_of(&TABLE, 5, &[key]);
            assert!(!there && at < 8);
            keep(&TABLE[at], 5, key % 2 == 0, [key].into_iter());
            let (at, there) = row_of(&TABLE, 5, &[key]);
            assert!(there && TABLE[at][0].load(Relaxed) == (5 << 1) | u64::from(key % 2 == 0));
        }
    }
}
