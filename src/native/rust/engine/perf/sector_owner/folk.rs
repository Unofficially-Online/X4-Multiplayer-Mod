//! WHAT THE PEOPLE OF A SHIP DO AND KEEP IN MIND, THING BY THING, for the log of a test. A look (`equal`) has one number for all of
//! it (`travel::sum_people`), and two bits of that are what its list says about it.
//! MEASURED in the games of kit 0520: 11 of 23 looks that found something in players' meetings found nothing else, and each cost
//! a round of some 70 steps; in hl20-loop a ship was otherwise in it behind a whole turn, too, and the sector opened loud. In
//! what they were otherwise no log could say.
//! So a PC that reads a ship by itself writes a line in that step: `(` and the key, how many things, one number for all, and then
//! each thing with 16 bits of a number made of it, all in hex. Every PC reads the same ships in the same step, so a reader lays two lines side
//! by side. THE THINGS, by their names there (`Thing`):
//!   100 + n what the n-th order says, the one by default last, and 200 + n the number all PCs know that order by;
//!   300 + p what who is at the post p does (0: a script X4 did not begin by itself), and 400 + p all that person keeps in mind;
//!   1xxxxx a name the ship's pilot keeps something under, by the last 20 bits of X4's hash of it (`values::hash`), and
//!   2xxxxx + p times 100000 one of the person at the post p.
//! The names stand last, for a line has `asks::LONG` things at the most; its number is made of all.
//! AND WHERE ALL STANDS THAT IS ABOARD A PLAYER'S SHIP: `*` and its key, in the same form (`Aboard`).
//! MEASURED (test-meets-0523 and -0524, world 4): player 1 went into player 2's sector, and his ship was otherwise in the pose part
//! alone in eight looks and in five; the sector opened 636 and 435 steps behind the hand-over, for that ship by itself. It rested
//! at one place, and all lines about it and its people were alike all the time. So something in it moves by a PC's own clock,
//! and no line says what. A look leaves out where the people stand who are told of (`persons::told_of`), nobody and nothing else.
//!   1xxxxx a person who is told of, 2xxxxx one who is not, 3xxxxx a player, each by the last 20 bits of the key, with the
//!   place and the way they look, or what moves them when they do not stand still;
//!   heaps 0 to 1f, all else that has a place of its own there: a thing is in the heap of its key modulo 20 (hex).
//! Written when the log asks for it (check=true), and only of a ship or station that is read by itself. It tells nothing and
//! changes nothing.
use x4::data::class_id;
use x4::{Address, Cell, lockstep, registry};

use super::pilot::{self, Works};
use super::values::Writer;
use super::{asks, boards, borders, equal, leave, orders, persons, pieces, travel};

/// The line's letter.
const LETTER: u8 = b'(';
/// The letter of the line about where all stands.
const STANDS: u8 = b'*';
/// Heaps of what is aboard and nobody.
const HEAPS: u64 = 32;
/// Words of one order or one value, at most: a longer one goes by how long it is.
const ROOM: usize = 1 << 11;
/// Bits of a name's hash that stand in the line.
const NAME_BITS: u32 = 20;
/// Things of one kind, at most, so that each has a name of its own.
const EACH: u64 = 1 << 8;

/// The words of what is made a number of, on the frame thread.
static WORDS: [Cell<u32>; ROOM] = [const { Cell::new(0) }; ROOM];

/// What a number in the line is of. See the file's head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Thing {
    /// What the order at this place says.
    Order(u64),
    /// The number it has for all.
    Number(u64),
    /// What the person at this post does,
    Work(u32),
    /// and all they keep in mind.
    Mind(u32),
    /// What the ship's pilot keeps under the name with this hash.
    Pilots(u64),
    /// What the person at this post does.
    Theirs(u32, u64),
}

impl Thing {
    /// Its name in the line.
    pub(super) fn name(self) -> u64 {
        let of_kind = |kind: u64, at: u64| kind * EACH + at.min(EACH - 1);
        let named = |who: u64, hash: u64| who << NAME_BITS | hash & ((1 << NAME_BITS) - 1);
        match self {
            Self::Order(at) => of_kind(1, at),
            Self::Number(at) => of_kind(2, at),
            Self::Work(post) => of_kind(3, post.into()),
            Self::Mind(post) => of_kind(4, post.into()),
            Self::Pilots(hash) => named(1, hash),
            Self::Theirs(post, hash) => named(2 + u64::from(post), hash),
        }
    }
}

/// Who or what a number in the line about where all stands is of, by its key. See the file's head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Aboard {
    /// A person who is told of,
    Told(u64),
    /// one who is not,
    Untold(u64),
    /// a player,
    Player(u64),
    /// and any other thing.
    Thing(u64),
}

impl Aboard {
    /// Its name in the line; things of one heap have the same.
    pub(super) fn name(self) -> u64 {
        let named = |who: u64, key: u64| who << NAME_BITS | key & ((1 << NAME_BITS) - 1);
        match self {
            Self::Told(key) => named(1, key),
            Self::Untold(key) => named(2, key),
            Self::Player(key) => named(3, key),
            Self::Thing(key) => key % HEAPS,
        }
    }
}

/// The line about where all stands in the ship `own` with this key.
fn stands(key: u64, own: Address) {
    let Some(all) = pieces::objects_of(own) else { return };
    let is =
        |at: Address, class: u32| at.component().and_then(|own| own.is_class(class as i32)) == Some(true);
    let mut heaps = [0; HEAPS as usize];
    asks::of_things(STANDS, key, |write| {
        for &runtime in all {
            let Some(at) = registry::find(runtime).map(Address::of).filter(|&at| at != own) else { continue };
            let Some(number) = persons::placed(at) else { continue };
            let its = leave::key_by_all(runtime).unwrap_or(0);
            let what = if persons::is_person(at) {
                if persons::is_told(runtime) { Aboard::Told(its) } else { Aboard::Untold(its) }
            } else if is(at, class_id::proposed::ENTITY) && borders::is_player(|class| Some(is(at, class))) {
                Aboard::Player(its)
            } else {
                Aboard::Thing(its)
            };
            match what {
                Aboard::Thing(_) => heaps[what.name() as usize] ^= lockstep::mix(its ^ number),
                _ => write(what.name(), number),
            }
        }
        (0..).zip(heaps).filter(|own| own.1 != 0).for_each(|(heap, number)| write(heap, number));
    });
}

/// A look has read the ship with this key and runtime ID by itself in this step, as every PC does.
pub(super) fn note(key: u64, runtime: u64) {
    if !asks::wanted() {
        return;
    }
    let Some(own) = travel::object(runtime).filter(|&own| pilot::has_posts(own)) else {
        return;
    };
    if equal::is_a_players(key) {
        stands(key, own);
    }
    let writer = || Writer::new(&WORDS, leave::key_by_all, |_| ());
    let compared = || writer().for_comparing();
    let ordered = || orders::comparing(&WORDS);
    let works = Works::find();
    asks::of_things(LETTER, key, |write| {
        let mut thing = |what: Thing, number: u64| write(what.name(), number);
        let pilot = pilot::of(own).filter(|_| pilot::is_ship(own));
        if pilot.is_some() {
            let mut at = 0;
            orders::each(own, ordered, |number, says| {
                thing(Thing::Order(at), says);
                thing(Thing::Number(at), number);
                at += 1;
            });
        }
        for (post, person) in travel::others(own) {
            let work = travel::word_of(works.of(person)).map_or(0, |work| 1 + u64::from(work));
            thing(Thing::Work(post), work);
            let mut mind = 0;
            boards::each(person, writer, |name, holds| mind = lockstep::mix(mind ^ name ^ holds));
            thing(Thing::Mind(post), mind);
        }
        if let Some(pilot) = pilot {
            boards::each(pilot, compared, |name, holds| thing(Thing::Pilots(name), holds));
        }
        for (post, person) in travel::others(own) {
            boards::each(person, writer, |name, holds| thing(Thing::Theirs(post, name), holds));
        }
    });
}
