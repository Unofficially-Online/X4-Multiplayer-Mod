//! What a side has learned can not be destroyed. A ship that shoots at something with a least hull (X4 gives one to the ships of
//! missions and stories) breaks off when it is hit back, and writes the thing down for its whole side: in a list at the one who
//! speaks for it (`NOTE` at the `representative`), somewhere else in the universe. Who of that side chooses a target from then on
//! leaves it out (X4's `lib.target.selection`), for the rest of the game.
//! In an owned sector that shot falls on the owner's PC alone, and so his was the only one whose side knew. MEASURED (board50-eyes,
//! kit 0550f): PC 1 worked out a sector where a ship shot at such a freighter and left it alone from then on; behind the
//! opening the same ship heard of it on both PCs, all that X4's script asks of the target was alike to the last digit, and in
//! 2,146 PC 2 took it and PC 1 did not. That was one order and one shared number more on one PC. board50-ways and board53-ways
//! parted by it in 2,299. That it was this list is READING: it is the one thing that script goes by that was not in those rows.
//!
//! So the owner tells it (`news`), and in the step of that record every PC writes it down, the owner too. Until then nobody has
//! it. X4's scripts look whether there is a list, make a new one with the thing in it when there is none, and else put it to the
//! end. The first is one write, which is seen (`wing_notes::on_write`); so who is about to write finds no list, and only the script
//! that chooses reads it (`is_hidden`). What a pilot writes down for itself, where a side has nobody to speak for it, stays its
//! own and goes with it (`boards::TABLES`).
//!
//! The same on every PC: `sown_lr_done`, things written down so; `_sum`, a number of who, what, when and how long the list was
//! then; `_asked`, how often a ship that every PC works out chose behind such a list: above 0 says that this was needed. Each PC's
//! own: `_told`; `_known`, told already or on every PC. Goal 0: `_unsent`, no room; `_missing`, who speaks for the side or the
//! thing was not here in the record's step.
//! Not covered: a ship that chooses again before the record's step finds the thing once more, and shoots at it once more. When the
//! sector of who speaks for the side is handed over the list goes, on every PC (`boards::TABLES`): that side learns anew.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, value};
use x4::{Address, Row, gate, lockstep, registry};

use super::commands::{Runs, tells};
use super::events::count;
use super::firsts::NAME;
use super::values::{Fresh, Maker, Reader};
use super::{asked, boards, leave, news, shared_tables};
use crate::determinism::scripts::md::script_rng;

/// The note, a list of things.
pub(super) const NOTE: &[u8] = b"$indestructibleobjects";
/// X4's script that goes by it.
pub(super) const READER: &str = "lib.target.selection";
/// The first word of such news, where that for a script has its `news::Ear`.
pub(super) const CODE: u32 = 24;
/// The random word's domain of `SUM`, "X4LLEARN".
const DOMAIN: u64 = 0x5834_4c4c_4541_524e;

/// Things this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// those the side knew already,
static KNOWN: AtomicU64 = AtomicU64::new(0);
/// and those there was no room for among the records.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Things written down, the same on every PC.
static DONE: AtomicU64 = AtomicU64::new(0);
/// Who speaks for the side or the thing was not here.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Made of every record done: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Times a ship every PC works out went by a list somebody told: the same on every PC.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    for own in [&DONE, &SUM, &ASKED] {
        own.store(0, Relaxed);
    }
}

/// The script `name()` of the ship or pilot at `own`, in an owned sector, asks the thing at `object` for `asked`: it is about to
/// write into the list of its side, and finds none.
pub(super) fn is_hidden(
    [own, object]: [usize; 2],
    asked: Address,
    name: impl FnOnce() -> [u8; NAME],
) -> bool {
    own != object && asked::is_note(asked, NOTE) && asked::letters(&name()) != READER.as_bytes()
}

/// A script every PC runs asks the thing at `object` for `asked`.
pub(super) fn is_asked(object: usize, asked: Address) {
    let is_one = DONE.load(Relaxed) > 0 && object != 0 && asked::is_note(asked, NOTE);
    if is_one && !boards::held(Address::new(object), NOTE).is_null() {
        count(&ASKED);
    }
}

/// The runtime ID the value at `at` holds; 0: it is no object.
pub(super) fn object_in(at: Address) -> u64 {
    if at.load_plain::<u32>() != value::TYPE_COMPONENT {
        return 0;
    }
    at.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>()
}

/// A script writes `what` at `who` under `name`. True: nobody writes it now, it is such a list and is told, or another PC tells
/// it.
pub(super) fn is_told(who: Address, name: Address, what: Address) -> bool {
    if !asked::is_note(name, NOTE) || what.load_plain::<u32>() != value::proposed::TYPE_LIST {
        return false;
    }
    let is_ours = match tells() {
        Runs::Everyone => return false,
        own => own == Runs::Here,
    };
    let own = script_rng::open_ai_scopes().next().map_or(0, |(_, context, _)| news::entity_of(context));
    let Some(person) = registry::find(object_in(who)).map(Address::of).filter(|at| at.value() != own) else {
        return false;
    };
    let all = || shared_tables::values_of(what);
    let can_be_told = |at: Address| leave::key_told(object_in(at)).is_some();
    if !can_be_told(who) || !all().all(can_be_told) {
        return false; // nobody else has it, so nobody else can miss it
    }
    if is_ours {
        let before = boards::held(person, NOTE);
        for thing in all() {
            let is_known = shared_tables::values_of(before).any(|own| object_in(own) == object_in(thing));
            let send = || {
                news::send(|out| {
                    out.word(CODE);
                    out.value(who);
                    out.value(thing);
                })
            };
            count(if is_known {
                &KNOWN
            } else if send() {
                &TOLD
            } else {
                &UNSENT
            });
        }
    }
    true
}

/// Every PC: write down what `from` says; what came of it, None when it says nothing.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let maker = Maker::of_x4(leave::runtime_of);
    let (mut who, mut thing) = (Fresh::new(), Fresh::new());
    let (who, thing) = (who.at(), thing.at());
    maker.value(&mut from, who)?;
    maker.value(&mut from, thing)?;
    let live = |at: Address| registry::find(object_in(at)).map(Address::of);
    let is_person = |own: &Address| {
        own.component().and_then(|own| own.is_class(class_id::proposed::ENTITY as i32)) == Some(true)
    };
    let long = match (live(who).filter(is_person), live(thing)) {
        (Some(person), Some(_)) => {
            let held = boards::held(person, NOTE);
            if shared_tables::is_list(held) {
                shared_tables::comes_once(held, thing)
            } else {
                let mut made = Fresh::new();
                maker.objects(made.at(), &[object_in(thing)]);
                boards::hold(person, NOTE, made.at());
                1
            }
        }
        _ => 0,
    };
    let key = |at: Address| leave::key_told(object_in(at)).unwrap_or(0);
    let sum = SUM.load(Relaxed) ^ DOMAIN;
    SUM.store(lockstep::seed(sum, gate::tick(), key(who), key(thing), long as u64, 0), Relaxed);
    Some(if long > 0 { &DONE } else { &MISSING })
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_lr_told", &TOLD),
        ("sown_lr_known", &KNOWN),
        ("sown_lr_unsent", &UNSENT),
        ("sown_lr_done", &DONE),
        ("sown_lr_missing", &MISSING),
        ("sown_lr_asked", &ASKED),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_lr_sum", SUM.load(Relaxed));
}
