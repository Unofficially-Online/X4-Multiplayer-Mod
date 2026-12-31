//! WHOSE BODY GOES WITH A RECORD. X4 has a record of each body of a ship, and lets a body go by the number in it: it takes out
//! of the scene, and then out of the list of all bodies, whatever stands at that number's place (READING, 0xbeb20 with
//! 0x1406150 and 0x13c4bf0). It asks neither how often the place was given before nor whose body it is. So a record with an old
//! number would take the body of somebody else with it, and that one's record would lead to nothing from then on.
//! MEASURED (rooms191-0566): behind a hand-over a small ship had its record, and no body in the scene, on one PC (`bodied`). That
//! it lost it so is INFERENCE, and this is what looks for it: where X4 lets the body of a record go, ahead of all it does there,
//! this asks what stands at the place, and says so when it is not that record's own.
//! NOTHING IS CHANGED: X4 does what it did.
//!
//! In `PERF_SINCE`, all each PC's own: `sown_gb_went`, bodies that went while sectors have owners, above 0 says that this looks;
//! `sown_gb_others`, how often somebody else's stood there, and `sown_gb_nobodys`, how often nobody's: goals 0. `_first` is the
//! first of these: the step, who of X4's asked for it (the place its call returns to, 9.00), the key of whose record it was, the
//! key of whose body it was, 0 nobody's, and the number, with 1 above it when another one stood there, and 2 when it was that
//! very number and led to another record. In the log of a test each is named in its step, too: `X` and the key of the one whose
//! record it was, then that of the other with the last 16 bits of the number, and that place in X4 with the 1 or 2.
//! A thing without a name for all has its runtime ID there, which is this PC's own.
//! Not covered: a body that goes in another way. Of ships' bodies there is no other (READING: all who call 0x13c4bf0).
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, physics_body, physics_body_record};
use x4::{Address, Row, gate, image};

use super::events::count;
use super::trade::sites::{Site, original};
use super::{asks, leave};
use crate::session::join::join_body::body_at;

/// X4 lets the body of a record go: the record.
pub(super) type GoesFn = extern "C" fn(Address);

/// The letter of a test's line.
const LETTER: u8 = b'X';
/// Of one step so many are named at most; all are counted.
const ROOM: usize = 16;
/// What is noted of one: who called, the runtime IDs of whose record and of whose body it was, and the number with `HOW`.
const WORDS: usize = 4;
/// Where, above a number, stands how the body there was another's: 1 it had another number, 2 the same.
const HOW: u32 = 32;

/// Those of this step. X4 lets bodies go on more than one thread, and they are named between two steps.
static NOTED: [[AtomicU64; WORDS]; ROOM] = [const { [const { AtomicU64::new(0) }; WORDS] }; ROOM];
/// How many they are.
static USED: AtomicUsize = AtomicUsize::new(0);
/// See the head.
static WENT: AtomicU64 = AtomicU64::new(0);
/// See the head.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// See the head.
static NOBODYS: AtomicU64 = AtomicU64::new(0);
/// See the head: the first one's step, 0: there was none; and what was noted of it, by keys.
static FIRST: [AtomicU64; WORDS + 1] = [const { AtomicU64::new(0) }; WORDS + 1];

/// Another session begins.
pub(super) fn forget() {
    USED.store(0, Relaxed);
    [&WENT, &OTHERS, &NOBODYS].into_iter().chain(&FIRST).for_each(|own| own.store(0, Relaxed));
}

/// Whose body stands where the number of a record says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whose {
    /// That record's own,
    Its,
    /// somebody else's,
    Anothers,
    /// or nobody's: the place is free, or there is no such place.
    Nobodys,
}

/// The number of a record's body is `number`; `stands`: the number of the body at its place, and whether that is this record's.
pub(super) const fn whose(number: u32, stands: Option<(u32, bool)>) -> Whose {
    match stands {
        None => Whose::Nobodys,
        Some((own, true)) if own == number => Whose::Its,
        Some(_) => Whose::Anothers,
    }
}

/// X4 lets the body of `record` go, and goes on at `back`.
extern "C" fn on_goes(record: Address, back: Address) {
    if super::requested() {
        looks(record, back);
    }
    original::<GoesFn>(Site::BodyGoes)(record);
}
x4::return_address_hook!(x4sown_body_goes, on_goes, 1);

/// The word at `at`; None: null, or nothing can be read there.
fn word(at: Address) -> Option<Address> {
    at.read::<Address>().filter(|own| !own.is_null())
}

/// The runtime ID of whom the live `record` belongs to; 0: nobody.
fn owner(record: Address) -> u64 {
    let own = word(record.offset(physics_body_record::proposed::OWNER.offset));
    own.and_then(|own| own.offset(component::RUNTIME_ID.offset).read::<u64>()).unwrap_or(0)
}

/// See the head.
fn looks(record: Address, back: Address) {
    let body = word(record.offset(physics_body_record::proposed::BODY));
    let scene = word(record.offset(physics_body_record::proposed::SCENE));
    let Some((body, scene)) = body.zip(scene) else { return };
    let Some(number) = body.offset(physics_body::proposed::ID).read::<u32>() else { return };
    count(&WENT);
    let stands = body_at(scene, number);
    let (other, how) = match whose(number, stands.map(|(own, of)| (own, of == record))) {
        Whose::Its => return,
        Whose::Anothers => {
            count(&OTHERS);
            stands.map_or((0, 0), |(own, of)| (owner(of), 1 + u64::from(own == number)))
        }
        Whose::Nobodys => {
            count(&NOBODYS);
            (0, 0)
        }
    };
    if let Some(to) = NOTED.get(USED.fetch_add(1, Relaxed)) {
        let words = [image::rva900_of(back) as u64, owner(record), other, how << HOW | u64::from(number)];
        to.iter().zip(words).for_each(|(to, own)| to.store(own, Relaxed));
    }
}

/// Between two steps: name those of the last one.
pub(super) fn tells() {
    let many = USED.swap(0, Relaxed).min(ROOM);
    for noted in &NOTED[..many] {
        let [caller, its, other, number] = noted.each_ref().map(|own| own.load(Relaxed));
        let [its, other] = [its, other].map(|own| leave::key_by_all(own).unwrap_or(own));
        if FIRST[0].load(Relaxed) == 0 {
            let words = [gate::tick(), caller, its, other, number];
            FIRST.iter().zip(words).for_each(|(to, own)| to.store(own, Relaxed));
        }
        if asks::wanted() {
            asks::of_things(LETTER, its, |write| {
                write(other, number);
                write(caller, number >> HOW);
            });
        }
    }
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_gb_went", WENT.load(Relaxed)).u64("sown_gb_others", OTHERS.load(Relaxed));
    row.u64("sown_gb_nobodys", NOBODYS.load(Relaxed));
    let [tick, words @ ..] = FIRST.each_ref().map(|own| own.load(Relaxed));
    row.key("sown_gb_first").append_u64(tick);
    words.into_iter().for_each(|own| _ = row.append_text(":").append_hex_u64(own));
}
