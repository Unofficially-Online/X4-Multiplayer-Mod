//! WHO HAS A BODY WHEN A SECTOR OPENS (row 497). X4 gives a body to the people of a ship a player is near, and takes it away when
//! the ship is near no longer (READING, 0x6bf900). A ship that changes its zone is out of the world for a moment, and one that was
//! near before and is far behind it is taken for one that was never near: it keeps what it had, as `far_parts` says of its parts.
//! In a sector with an owner each PC goes by its own player alone, so that is each PC's own.
//! MEASURED (fight480-0595u, both logs): 9e573 opened in 3,821. Three ships there were far on both PCs, at level 8, and had 39,
//! 26 and 27 parts left over on PC 2, where a player had come in beside them; `far_parts` took these out in 3,823 and 3,824. The pilots
//! in the cockpits of just these three had a body on PC 2 alone, from 3,821 on. In 51 games with such rows it was so in three, all
//! of them fights, for 31 people, each time on the PC that came in.
//! WHAT THAT DOES: who has a body looks each second whom to greet, far or not. So `sown_gg_looks` went apart from 3,860 on, and a
//! greeting takes numbers all PCs share (row 210 parted by one). No game is known to have parted by these.
//!
//! So whoever is in a far ship or station gives up the body, by the call with which X4 takes it (`clips::ends`), when X4 has looked
//! on every PC who is near. Not in the opening's own step: there each PC goes by its own player still, and what `clips` has just
//! begun beside another one would end here (share-audit, READING). So that none of them looks whom to greet until then, their clocks
//! are set in that step like all others (`waits`). X4 has a mark for who is near, and makes a body only when that changes: it goes,
//! too, or nobody would ever see them again here. `X4MP_FAR_PEOPLE=0`: they keep it and all is counted, for a counter-proof. The
//! same on every PC.
//! And behind an opening, when X4 has looked on every PC who is near (`greetings::AGAIN`), everybody in the sector with a body is
//! counted, and behind a ship's way out of a sector with an owner everybody in the ship.
//! In `PERF_NEXT`, the same on every PC: `sown_bq_bodies`, how many they were, and `sown_bq_sum`, a number of who and when: unlike
//! says that somebody has a body on one PC alone. Each PC's own: `sown_bq_far`, those of them in a ship or station nobody is
//! near, `sown_bq_last`, the last of these, and `sown_bq_us`, the longest time one look took; `sown_bq_took`, the
//! bodies taken: above 0 on one PC alone says that this was needed and stands; `sown_bq_marked`, those of them X4 had the mark
//! for still, so it had missed that nobody is near; `sown_bq_talks`, those left, for they were in a conversation, and `sown_bq_level`,
//! those left, for somebody is near to them if not to what they are in.
//! Not covered: who goes on by one PC's word (`underway`), and who floats in space by themselves.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::npc;
use x4::{Address, Row, gate, lockstep, net, os};

use super::attention::{Kind, NEARBY, here, is_space, kind_of, may_have_floor, runtime_of};
use super::events::count;
use super::pieces::us_since;
use super::{built, clips, greetings, leave, persons, underway};

/// The switch.
const SWITCH: &CStr = c"X4MP_FAR_PEOPLE";
/// In a person: they are in a conversation. X4 sets it as one begins (0x117ae90, 0x1178c80) and takes it back (0x117bf80).
const IN_TALK: usize = 0x4fa;
/// In a thing: X4's mark that somebody is near. It asks for it before it gives or takes anything (slot 689), and sets it (0x4b7700).
const MARK: usize = npc::proposed::ACTIVE;
/// So deep below a sector is somebody in a room of a station, at most.
const DEPTH: usize = 16;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See the module's head for all of these.
static TOOK: AtomicU64 = AtomicU64::new(0);
static TALKS: AtomicU64 = AtomicU64::new(0);
static MARKED: AtomicU64 = AtomicU64::new(0);
static LEVEL: AtomicU64 = AtomicU64::new(0);
static BODIES: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static FAR: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static LONGEST_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    [&BODIES, &SUM, &FAR, &LAST, &LONGEST_US, &TOOK, &TALKS, &MARKED, &LEVEL]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// Where the way down to the people is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum In {
    /// In space.
    Space,
    /// In a ship or station somebody is near to,
    Near,
    /// or nobody.
    Far,
}

/// The way from `from` on into a thing. What flies or stands by itself, and is no space, has a `level` of its own, a ship in a
/// dock too. None: nobody is in there. `has_floor` is asked inside of something alone: a sector has thousands of rocks.
pub(super) fn into(
    from: In,
    is_space: bool,
    level: Option<i32>,
    has_floor: impl FnOnce() -> bool,
) -> Option<In> {
    match level {
        _ if is_space => Some(In::Space),
        Some(level) if level >= NEARBY => Some(In::Near),
        Some(_) => Some(In::Far),
        None => (from != In::Space && has_floor()).then_some(from),
    }
}

/// `each` of the people below `own`, which the way led to by `from`, and what they are in.
fn people(own: Address, from: In, depth: usize, each: &mut impl FnMut(Address, In)) {
    if persons::is_person(own) {
        return each(own, from);
    }
    let level = (kind_of(own) == Kind::Outer).then(|| here(own));
    let way = into(from, level.is_some() && is_space(own), level, || may_have_floor(own));
    if let Some(way) = way.filter(|_| depth > 0) {
        built::children(own).for_each(|part| people(part, way, depth - 1, each));
    }
}

/// The live `person` has a body, and does not go on by one PC's word.
fn has_body(person: Address) -> bool {
    person.offset(npc::ANIMATION_STATE).load_plain::<u64>() != 0
        && underway::held(runtime_of(person)).is_none()
}

/// Every PC in the same step, at the game time `now`, before X4 has looked who is near: nobody with a body in a ship or station that
/// is far here looks whom to greet until `takes`.
pub(super) fn waits(own: Address, now: f64) {
    if IS_ON.load(Relaxed) {
        people(own, In::Space, DEPTH, &mut |person, way| {
            if way == In::Far && has_body(person) {
                greetings::waits(person, now);
            }
        });
    }
}

/// Every PC in the same step, between two steps, when X4 has looked: nobody in a far ship or station at or below `own` has a body
/// behind this.
pub(super) fn takes(own: Address) {
    if !IS_ON.load(Relaxed) {
        return;
    }
    let from = os::performance_counter();
    people(own, In::Space, DEPTH, &mut |person, way| {
        if way != In::Far || !has_body(person) {
            return;
        }
        if person.offset(IN_TALK).load_plain::<u8>() != 0 {
            return count(&TALKS);
        }
        if here(person) >= NEARBY {
            return count(&LEVEL);
        }
        let mark = person.offset(MARK);
        MARKED.fetch_add((mark.load_plain::<u8>() != 0).into(), Relaxed);
        mark.store_plain::<u8>(0);
        clips::ends(person);
        count(&TOOK);
    });
    LONGEST_US.fetch_max(us_since(from), Relaxed);
}

/// Every PC in the same step, when X4 has looked who is near: who has a body in the sector or ship at `own` is counted.
pub(super) fn looks(own: Address) {
    let from = os::performance_counter();
    people(own, In::Space, DEPTH, &mut |person, way| {
        if way == In::Space || !has_body(person) {
            return;
        }
        let key = leave::key_by_all(runtime_of(person)).unwrap_or(0);
        count(&BODIES);
        SUM.fetch_add(lockstep::seed(0, gate::tick(), key, 0, 0, 0), Relaxed);
        if way == In::Far {
            count(&FAR);
            LAST.store(key, Relaxed);
        }
    });
    LONGEST_US.fetch_max(us_since(from), Relaxed);
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_bq_bodies", BODIES.load(Relaxed)).hex64("sown_bq_sum", SUM.load(Relaxed));
    row.u64("sown_bq_far", FAR.load(Relaxed)).hex_u64("sown_bq_last", LAST.load(Relaxed));
    row.u64("sown_bq_us", LONGEST_US.load(Relaxed)).u64("sown_bq_took", TOOK.load(Relaxed));
    row.u64("sown_bq_marked", MARKED.load(Relaxed)).u64("sown_bq_talks", TALKS.load(Relaxed));
    row.u64("sown_bq_level", LEVEL.load(Relaxed));
}
