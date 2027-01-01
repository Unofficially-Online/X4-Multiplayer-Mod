//! What people learn. X4's scripts give a pilot and the service crew of a ship an experience at the end of every trade, load,
//! fight, flight, repair and wait, and a station's manager one for every trade. X4 rolls dice for each skill it is good for:
//! mostly it grows for beginners, and seldom for masters. In an owned sector that script runs on the owner's PC alone, so
//! only there somebody learned, and nothing told it: no turn, no crossing and no hand-over holds a skill (READING). A ship's
//! scripts reckon with the skills of its crew in some fifty places. Once the ship is in a sector all PCs work out, they go
//! different ways.
//!
//! So the owner tells the experience (`records`): who gets it, its name by X4's hash, how much of it. In the record's step
//! every PC, the owner too, has X4 give it with the record's own random word. No script looks for the result in its next
//! lines but for X4's own test output.
//!
//! X4 gives less than a thousandth of an experience for a short wait; then the chance to learn, or to forget, is below a
//! thousandth of a small one. That is not worth a record: in an owned sector nobody gets it (`FAINT`).
//! WHO WAS MADE WHILE A SECTOR HAD AN OWNER has a number of each PC's own, and one name on all. The names were asked for by the
//! number, so nobody told of such a pilot's lessons, and he learned on the owner's PC alone (READING; share-rig saw it beside
//! the same fault in `melts`: `sown_sk_strangers` 28 in near52f-shots, 24 in shipped52f-a, MEASURED, and how many of those were
//! pilots of ships all PCs have no log says). Now a ship is named as wherever something is told of it (`leave::key_told`), and
//! somebody aboard by the ship: who has it has its crew. `sown_sk_by_name`, each PC's own, counts these lessons: above 0 says that
//! this was needed. `sown_sk_strangers` are then the small traffic's alone. If another PC lacks somebody `sown_sk_missing` says so.
//! Not covered: an experience for one of the crew by name, which only mission scripts give, and those run on every PC.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::controllable::proposed::PEOPLE;
use x4::data::{class_id, value, value_text};
use x4::{Address, Row, gate, lockstep, registry};

use super::commands::Runs;
use super::doings::ActFn;
use super::events::count;
use super::gives::seen;
use super::lacks::{self, CHANGES, Did, STEP};
use super::people::aboard;
use super::records::{self, Numbers};
use super::trade::sites::{Site, original};
use super::wanted::{who, x4s};
use super::{attention, built, leave, pilot, values};

/// X4 gives an experience to somebody: their skills, X4's hash of its name, whether to one alone, how much of it.
type LearnFn = extern "C" fn(Address, *const u64, u8, f32);
/// X4 gives an experience to everybody aboard with a role: the ship, the role, the hash, nothing, how much of it.
type CrewFn = extern "C" fn(Address, *const Role, *const u64, usize, f32);

/// See `LearnFn`,
const LEARN: u32 = 0x56_43a0;
/// and `CrewFn`.
const CREW: u32 = 0x45_a350;
/// They with the SHA-256 of 16 bytes, the same on 9.00 and 634655; `trade::sites` looks at them before it writes anything.
/// Of `CREW` they are the first ones; `LEARN` begins with a place among X4's data, which is another one on 634655, so they
/// are those behind it.
pub(super) const CALLED: [(u32, &CStr); 2] = [
    (LEARN + 0x11, c"d30f090f6fbc8cd2d262360ebc18c3f609705732777d611564f92cfd196163b3"),
    (CREW, c"8307a30cfc3ca8f4af998cded5c8e2be728c1c08d212e2fd6f532e894d9c3a40"),
];

/// Where the action says who gets it: a person,
const PERSON: usize = 0x28;
/// or a ship or station,
const SHIP: usize = 0x38;
/// and there one of the crew
const ONE: usize = 0x48;
/// or all with a role.
const ROLE: usize = 0x58;
/// The name of the experience,
const NAME: usize = 0x68;
/// and how much of it; nothing: all.
const PART: usize = 0x78;
/// A value's type: a role of the crew.
const TYPE_ROLE: u32 = 0x4c;
/// In a person: what `LearnFn` takes, the work and then the skills.
pub(super) const SKILLS: usize = 0x3d0;
/// Those are seven bytes.
pub(super) const WORK_AND_SKILLS: u64 = u64::MAX >> 8;
/// Where a role has its mark, by which `CrewFn` finds the people. It reads nothing else of it.
const MARK: usize = 0x16c;

/// Below such a part of an experience nobody gets it.
const FAINT_PART: f32 = 0.001;
/// Records that stay free for the ships and the sectors themselves.
const SPARE: usize = 256;
/// Mark of a record above the role's: it is for the crew.
const IS_CREW: u64 = 1 << 32;
/// The random word's domain of `SUM`, "X4LSKILL".
const DOMAIN: u64 = 0x5834_4c53_4b49_4c4c;

/// A role of the crew, as `CrewFn` reads it.
#[repr(C)]
pub(super) struct Role {
    /// Not read.
    _more: [u32; MARK / 4],
    /// See `MARK`.
    pub(super) mark: u32,
}

impl Role {
    /// The role with the mark `mark`.
    pub(super) const fn new(mark: u32) -> Self {
        Self { _more: [0; MARK / 4], mark }
    }
}

/// One experience.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lesson {
    /// The key of the person, or of the ship whose crew gets it.
    pub(super) who: u64,
    /// X4's hash of its name.
    pub(super) name: u64,
    /// The mark of the role; None: it is for the person alone.
    pub(super) crew: Option<u32>,
    /// How much of it.
    pub(super) part: f32,
}

impl Lesson {
    /// Its record, told in step `tick`.
    pub(super) fn numbers(&self, tick: u64) -> Numbers {
        let crew = self.crew.map_or(0, |mark| IS_CREW | u64::from(mark));
        let mut own = [self.who, self.name, crew, u64::from(self.part.to_bits()), 0, 0, 0, 0];
        own[STEP] = tick;
        own
    }

    /// What such a record says.
    pub(super) fn of(&[who, name, crew, part, ..]: &Numbers) -> Self {
        let crew = (crew & IS_CREW != 0).then_some(crew as u32);
        Self { who, name, crew, part: f32::from_bits(part as u32) }
    }
}

/// What this PC has done.
static DID: Did<CHANGES> = Did::new();

/// Experiences this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Left to the owner of the sector.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Too little to be told: nobody gets it.
static FAINT: AtomicU64 = AtomicU64::new(0);
/// For somebody only this PC has: X4 gives it here at once.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// For somebody made while the sector had an owner, whom all PCs know by one name.
static BY_NAME: AtomicU64 = AtomicU64::new(0);
/// Something else than X4's scripts of ships and stations ask for: nobody gets it.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// No room among the records: nobody gets it.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and of these, those for a crew.
static CREWS: AtomicU64 = AtomicU64::new(0);
/// Records about somebody who was gone.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Another PC did not have somebody who learned here. It stops nothing: `SUM` shows it.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Made of every record done and the skills after it: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    DID.clear();
    MISSING.store(0, Relaxed);
    SUM.store(0, Relaxed);
}

/// A script gives an experience: X4's whole action `own`.
pub(super) extern "C" fn on_learn(own: Address, state: usize, frame: usize) {
    if !is_held(own, frame) {
        original::<ActFn>(Site::Learn)(own, state, frame);
    }
}

/// See `on_learn`; true: X4 does nothing now.
fn is_held(own: Address, frame: usize) -> bool {
    match who() {
        Runs::Everyone => return false,
        Runs::Elsewhere => {
            count(&LEFT);
            return true;
        }
        Runs::Here => {}
    }
    let counter = match lesson(own, frame) {
        Err(counter) => counter,
        Ok(lesson) if lesson.part.abs() < FAINT_PART => &FAINT,
        Ok(lesson) => {
            let is_told =
                records::free() > SPARE && records::tell(records::LESSON, &lesson.numbers(gate::tick()));
            if is_told { &TOLD } else { &UNSENT }
        }
    };
    count(counter);
    !core::ptr::eq(counter, &STRANGERS)
}

/// The key by which the others know the thing with the runtime ID `runtime`, or somebody aboard one they know; None: only this PC
/// has it.
fn name_of(runtime: u64) -> Option<u64> {
    leave::key_of(runtime).or_else(|| {
        let is_ship = |own: &Address| {
            own.component().and_then(|own| own.is_class(class_id::proposed::CONTAINER as i32)) == Some(true)
        };
        let own = registry::find(runtime).map(Address::of)?;
        let ship = attention::chain(own).find(is_ship)?;
        leave::key_told(attention::runtime_of(ship))?;
        let key = leave::key_by_all(runtime)?;
        count(&BY_NAME);
        Some(key)
    })
}

/// What the action `own` gives, and whom. Err: why it can not be told.
fn lesson(own: Address, frame: usize) -> Result<Lesson, &'static AtomicU64> {
    let has = |at: usize| own.offset(at).load_plain::<u32>() != values::NOTHING;
    let object = |at: usize, class: u32| {
        let is_one = |runtime: u64| {
            let object = registry::find(runtime).map(Address::of).and_then(Address::component);
            object.and_then(|own| own.is_class(class as i32)) == Some(true)
        };
        let of = |kind, held| Some(held).filter(|&own| kind == value::TYPE_COMPONENT && is_one(own));
        let runtime = seen(own.offset(at), frame, of).ok_or(&REFUSED)?;
        name_of(runtime).ok_or(&STRANGERS)
    };
    let (who, crew) = if has(PERSON) {
        (object(PERSON, class_id::proposed::ENTITY)?, None)
    } else if has(SHIP) && has(ROLE) && !has(ONE) {
        let mark = seen(own.offset(ROLE), frame, |kind, held| {
            (kind == TYPE_ROLE && held != 0)
                .then(|| Address::new(held as usize).offset(MARK).load_plain::<u32>())
        });
        (object(SHIP, class_id::proposed::CONTAINER)?, Some(mark.ok_or(&REFUSED)?))
    } else {
        return Err(&REFUSED);
    };
    let name = seen(own.offset(NAME), frame, |kind, held| {
        let is_text = matches!(kind, value::proposed::TYPE_TEXT | value::proposed::TYPE_TEXT_OTHER);
        let text = Address::new(if is_text { held as usize } else { 0 });
        values::letters(text, value_text::proposed::TEXT).map(|own| values::hash(own.bytes()))
    });
    let part = if has(PART) { seen(own.offset(PART), frame, number) } else { Some(1.0) };
    Ok(Lesson { who, name: name.ok_or(&REFUSED)?, crew, part: part.ok_or(&REFUSED)? })
}

/// The value `held` of X4's type `kind` as X4 reads a fraction (0xd34980); None: it is no number.
pub(super) fn number(kind: u32, held: u64) -> Option<f32> {
    match kind {
        0 | 1 => Some(held as i32 as f32),
        2 | 3 => Some(held as i64 as f32),
        4..=6 => Some(f32::from_bits(held as u32)),
        7..=9 => Some(f64::from_bits(held) as f32),
        _ => None,
    }
}

/// Every PC: do the record.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    let Some(object) = lacks::object(&DID, (slot, kind, numbers), [&GONE, &MISSING]) else {
        return;
    };
    count(&DONE);
    let own = Lesson::of(numbers);
    let skills = object.offset(SKILLS);
    let name = &raw const own.name;
    built::with_word(own.who, own.name ^ numbers[2], || {
        if let Some(mark) = own.crew {
            let role = Role::new(mark);
            x4s::<CrewFn>(CREW)(object, &raw const role, name, 0, own.part);
        } else {
            x4s::<LearnFn>(LEARN)(skills, name, 1, own.part);
        }
        0
    });
    let all = if own.crew.is_some() && pilot::has_posts(object) {
        count(&CREWS);
        let crew = aboard(object.offset(PEOPLE));
        crew.fold(0, |all, (seed, work)| lockstep::seed(DOMAIN, all, seed, work, 0, 0))
    } else {
        skills.load_plain::<u64>() & WORK_AND_SKILLS
    };
    SUM.store(
        lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), own.who, own.name, numbers[3], all),
        Relaxed,
    );
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_sk_by_name", BY_NAME.load(Relaxed));
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_sk_told", &TOLD),
        ("sown_sk_left", &LEFT),
        ("sown_sk_faint", &FAINT),
        ("sown_sk_strangers", &STRANGERS),
        ("sown_sk_refused", &REFUSED),
        ("sown_sk_unsent", &UNSENT),
        ("sown_sk_done", &DONE),
        ("sown_sk_crews", &CREWS),
        ("sown_sk_gone", &GONE),
        ("sown_sk_missing", &MISSING),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_sk_sum", SUM.load(Relaxed));
}
