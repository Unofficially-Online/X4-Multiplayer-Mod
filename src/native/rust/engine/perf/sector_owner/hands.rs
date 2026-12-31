//! A SHIP THAT CHANGED HANDS BETWEEN THE WORD AND THE RECORD. What ends a ship of an owned sector, or takes something from
//! it, is told by the owner and done some steps later on every PC (`records`). In between the ship may become somebody
//! else's by what every PC does: a player claims it, a mission gives it away. X4 knows no such moment: there what the script
//! says counts at once, and who claims the ship behind that has it. Here the record came last (READING; no game has shown
//! it): a scout that turned pirate took itself back from the player who had just claimed it, and one that was to end blew up
//! under its new owner.
//!
//! So such a record says whose the ship was when it was told, by the hash of the faction's name, and in its step every PC
//! compares. When it is another's by now, the record is not done. Whose a ship is changes only in steps all PCs share, so all
//! of them say the same. Which kinds are like that stands in the table of all kinds (`records::OfWhom`) and in that of X4's
//! actions (`doings::ACTS`): a new one does not compile without an answer.
//!
//! A script that gives its own ship to another faction goes on at once, and what it tells next is about a ship of the new
//! one, while the change itself is still on its way. The owner remembers from whom to whom until its record comes
//! (`OnTheWay`), or a pirate's first word would be void. When a player claims the ship before that, the change will not be
//! done, and who sits there now speaks for the player's ship.
//!
//! What somebody has in their pockets is theirs, whoever has the ship: nobody asks there, and where in a ship or a station
//! people stand is not the same on every PC. A thing that has no owner, or one without a name, says 0: such a record is done
//! whoever has it.
//!
//! Rows: `sown_hands_records` counts the records of the kinds that ask, `sown_hands_asked` those that named somebody, and
//! `sown_hands_owner`, `_wares`, `_out`, `_life`, `_led` and `_money` those that were not done, by what they would have done;
//! with `sown_hands_sum` all are the same on every PC.
//! Each PC's own: `sown_hands_words`, how often a change on its way was the answer, and `sown_hands_asks_anew`, ships that live
//! on and ask for the crossing anew that had given way to their death (`leave::die`).
//! Not covered: a deal stands with both its sides whoever has the ship, as in X4, and pays what it takes. X4 calls a ship's
//! orders off when it gets another true owner. Here that is the record's step, so what a scout that turned pirate had ordered
//! itself since the word goes as well, and it begins again with what it does without an order.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, object};
use x4::{Address, Cell, Row, gate, lockstep};

use super::events::count;
use super::{leave, values};

/// What a record does to a ship when that is still whose it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Takes {
    /// It gets another owner, or shows another one.
    Owner,
    /// Wares come out of its holds.
    Wares,
    /// It lays out or sends out what it carries.
    Out,
    /// It ends.
    Life,
    /// It gets another leader, or loses its own.
    Leader,
    /// Money goes into its account or out of it.
    Money,
}

/// How many kinds of these there are.
const KINDS: usize = Takes::Money as usize + 1;
/// Changes of a ship's owner on their way at one time, at most. X4's scripts do that for a scout that turns pirate, for an
/// escort and for the drones of a station; a crate they reserve in the same way is no ship (`reserved`).
pub(super) const ROOM: usize = 32;
/// The random word's domain of `SUM`, "X4LHANDS".
const DOMAIN: u64 = 0x5834_4c48_414e_4453;

/// A place for one of them that is free.
const FREE: [u64; 3] = [0; 3];

/// The new owners this PC has told and that are not in force yet: the ship's key and the hashes of the names, from whom to
/// whom, the oldest first.
pub(super) struct OnTheWay([Cell<[u64; 3]>; ROOM]);

impl OnTheWay {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(FREE) }; ROOM])
    }

    /// `ship` is to go from `was` to `whose`. With no room left the oldest goes: a word about that ship may be void then, on
    /// every PC.
    pub(super) fn add(&self, ship: u64, was: u64, whose: u64) {
        let free = self.0.iter().position(|own| own.get() == FREE);
        let at = free.unwrap_or_else(|| {
            self.remove(0);
            ROOM - 1
        });
        self.0[at].set([ship, was, whose]);
    }

    /// Whose `ship`, which is that of `now`, is to be when all that is on its way for it has come: a change from somebody whose
    /// it is not then will not be done. None: `now` keeps it.
    pub(super) fn of(&self, ship: u64, now: u64) -> Option<u64> {
        let of_ship = self.0.iter().map(Cell::get).filter(|own| *own != FREE && own[0] == ship);
        let last = of_ship.fold(now, |whose, [_, was, to]| if is_same(was, whose) { to } else { whose });
        (last != now).then_some(last)
    }

    /// The record of the first one told for `ship` has come.
    pub(super) fn done(&self, ship: u64) {
        if let Some(at) = self.0.iter().position(|own| own.get() != FREE && own.get()[0] == ship) {
            self.remove(at);
        }
    }

    /// None any longer.
    fn clear(&self) {
        self.0.iter().for_each(|own| own.set(FREE));
    }

    /// The one at `at` goes, and those behind it move up.
    fn remove(&self, at: usize) {
        for (i, own) in self.0.iter().enumerate().skip(at) {
            own.set(self.0.get(i + 1).map_or(FREE, Cell::get));
        }
    }
}

/// See `OnTheWay`, on the frame thread.
static CHANGES: OnTheWay = OnTheWay::new();
/// Records of the kinds that ask: the same on every PC.
static RECORDS: AtomicU64 = AtomicU64::new(0);
/// Records that named somebody: the same on every PC.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Those that were not done, by `Takes`: the same on every PC,
static LEFT: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
/// and which ships, from whom, to whom: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// How often a change on its way was the answer: each PC's own.
static WORDS: AtomicU64 = AtomicU64::new(0);
/// Ships that live on and ask for their crossing anew: each PC's own.
static ASKS_ANEW: AtomicU64 = AtomicU64::new(0);

/// Every PC does a record of a kind that asks (`records::OfWhom`).
pub(super) fn one_comes() {
    count(&RECORDS);
}

/// Another session begins.
pub(super) fn forget() {
    CHANGES.clear();
    SUM.store(0, Relaxed);
}

/// The owner, when it tells a record about `thing`: whose that is, or is to be by what it has told already. 0: nobody's
/// whose name can be told.
pub(super) fn whose(thing: Address) -> u64 {
    let now = now(thing);
    let runtime = thing.offset(component::RUNTIME_ID.offset).read::<u64>();
    let told = runtime.and_then(leave::key_told).and_then(|key| CHANGES.of(key, now));
    if told.is_some() {
        count(&WORDS);
    }
    told.unwrap_or(now)
}

/// Whose `thing` is now. A person is nobody's.
fn now(thing: Address) -> u64 {
    let is_object = thing.component().and_then(|own| own.is_class(class_id::proposed::OBJECT as i32));
    if is_object == Some(true) { owner_of(thing) } else { 0 }
}

/// Whose the ship, station or crate at `object` is, whatever flag it flies.
pub(super) fn owner_of(object: Address) -> u64 {
    let owner = object.offset(object::TRUE_OWNER).load_plain::<Address>();
    Some(owner).filter(|own| !own.is_null()).and_then(values::name_hash).unwrap_or(0)
}

/// The owner has told that the ship with the key `ship` is to go from `was` to `whose`.
pub(super) fn tells(ship: u64, was: u64, whose: u64) {
    CHANGES.add(ship, was, whose);
}

/// A ship that was to die asks for its crossing anew.
pub(super) fn one_asks_anew() {
    count(&ASKS_ANEW);
}

/// The record of that has come back to the PC that told it.
pub(super) fn comes(ship: u64) {
    CHANGES.done(ship);
}

/// Every PC in a record's step: `thing`, with the key `key`, has changed hands since the record was told, when it was that of
/// `told`. What the record `takes` stays with it then.
pub(super) fn has_changed(takes: Takes, key: u64, thing: Address, told: u64) -> bool {
    if told == 0 {
        return false;
    }
    count(&ASKED);
    let now = now(thing);
    if is_same(told, now) {
        return false;
    }
    count(&LEFT[takes as usize]);
    let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, told, now, takes as u64);
    SUM.store(sum, Relaxed);
    true
}

/// See `has_changed`. What has no owner now was given up by the one it had: it is another's as well.
pub(super) const fn is_same(told: u64, now: u64) -> bool {
    told == 0 || told == now
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_hands_records", RECORDS.load(Relaxed));
    row.u64("sown_hands_asked", ASKED.load(Relaxed));
    for (takes, name) in [
        (Takes::Owner, "sown_hands_owner"),
        (Takes::Wares, "sown_hands_wares"),
        (Takes::Out, "sown_hands_out"),
        (Takes::Life, "sown_hands_life"),
        (Takes::Leader, "sown_hands_led"),
        (Takes::Money, "sown_hands_money"),
    ] {
        row.u64(name, LEFT[takes as usize].load(Relaxed));
    }
    row.hex_u64("sown_hands_sum", SUM.load(Relaxed));
    row.u64("sown_hands_words", WORDS.load(Relaxed));
    row.u64("sown_hands_asks_anew", ASKS_ANEW.load(Relaxed));
}
