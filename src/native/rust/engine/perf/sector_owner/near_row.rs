//! For the log of a test (check=true, `asks`): why a person counts as near for the scripts every PC runs, and who puts them where.
//! MEASURED (rocks38-ore 1,795 and rocks34-orered, a dozen steps before both parted): two pilots were at the end of their walks
//! to their seats, and for one of them the PC without the bodies gave two answers the other did not give, in one step. X4 found
//! nothing to measure his way to the seat from there. `sown_at_sum` says only that one of five hundred was another one, and
//! nothing said what he was in.
//!
//! Each line has the person and four letters, one line a step for all. The first is the same on every PC when all is well but
//! for its second letter from the right and its first. The others are each PC's own, for only one has the bodies:
//! `=400d` what a script heard (`Heard`), `=400e` the first thing around them here that has a key, `=400f` the same of what they
//! were told to be in, `=4010` a script's put of somebody (`Put`), `=4011` and `=4012` the first thing with a key around them before
//! it and after it. 0 for a thing: there is none, or none with a key. Nothing is changed by any of this.
//! WHATEVER A SCRIPT ASKS OF. `sown_at_sum` parted by a single answer in two games more (oneway-owned-0557b between 4,040 and 4,100,
//! scan215-share-0558 between 4,940 and 5,000; MEASURED, share-audit), and no line said of which thing: the lines above are for
//! people. So `=4016` has every question in that sum, the thing and the level heard: the same on every PC, all of it. And
//! `=4017`, each PC's own, has for a thing that is no person what `=400d` has for people.
//! WHERE A PUT LEAVES THEM. `sown_ps_sum` parted in six games. In walk302-0570 it did between 4,820 and 4,880, where the lines
//! `=4010` to `=4012` are alike (MEASURED): the same people, the same rooms, so another place or turn there (READING). So
//! `=4018` and `=4019` have the place and the turn that sum goes by, the same on every PC, all of it, and `=401a`, each PC's own,
//! what holds the person there. READING: a seat in a part that moves, which X4 moves beside a player alone.
//! WHO STANDS ELSEWHERE AS A SECTOR OPENS (row 458). MEASURED (some 180,000 people in the looks of 26 games): two stood in another
//! place on each PC, one of them (steer402-0587, 6,766) from the step behind the opening on, alike in the one before, and no line
//! said who put them there: those above are for sectors with an owner, and name eight people a step. So `i` and the person's key
//! is one line for each put, in every sector: 1 to 3 which way (`Put`), the number `SECTOR_OWNER_PEOPLE` has for that place and how
//! near it counts here, and where it is, in centimetres (`spot`). At most `MOST` a step, the first ones: scripts run in one order
//! on all PCs. 4 is for whom we laid where they were told to be (`clips::lays`), 5 for whom that could not be done.
use x4::{Address, Cell, gate};

use super::vacant::is_tied;
use super::{Decides, asks, attention, decides, leave, local, people_list, persons, told};

/// The numbers the log has for these lines: see the top of the file.
const HEARD: u32 = 0x400d;
/// See `HEARD`.
const AROUND: u32 = 0x400e;
/// See `HEARD`.
const TOLD_IN: u32 = 0x400f;
/// See `HEARD`.
const PUT: u32 = 0x4010;
/// The letter of the lines about one person each,
const PLACED: u8 = b'i';
/// so many in one step, at most.
const MOST: u64 = 24;
/// The step of the last ones, and how many it had.
static WRITTEN: Cell<(u64, u64)> = Cell::new((0, 0));
/// See `HEARD`.
const BEFORE: u32 = 0x4011;
/// See `HEARD`.
const AFTER: u32 = 0x4012;

/// See `HEARD`.
const LEVEL: u32 = 0x4016;
/// See `HEARD`.
const OTHERS: u32 = 0x4017;
/// See `HEARD`.
const SPOT: u32 = 0x4018;
/// See `HEARD`.
const TURN: u32 = 0x4019;
/// See `HEARD`.
const HELD: u32 = 0x401a;
/// The kinds of a person's ties to a chair and to a place of their own (`seats`).
const TIES: [u32; 2] = [5, 2];

/// What a script heard of how near somebody is to a person.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct Heard {
    /// The level it heard,
    pub(super) level: i32,
    /// and the one this PC has.
    pub(super) here: i32,
    /// Nothing was told of the thing the answer went by.
    pub(super) is_guessed: bool,
    /// It went by what they were told to be in, or were in when they were sent off.
    pub(super) is_told: bool,
    /// It is what X4 has here, and in no counter (`has_its_own`).
    pub(super) is_own: bool,
}

/// The last four bits of `own`, or all of them set when it has more.
fn letter(own: usize) -> u64 {
    own.min(0xf) as u64
}

impl Heard {
    /// From the right: the level heard, the one here, 1 guessed, 2 told, 4 X4's own; so many things around the person here.
    pub(super) fn word(self, around: usize) -> u64 {
        let [level, here] = [self.level, self.here].map(|own| letter(own.max(0) as usize));
        let how = u64::from(self.is_guessed) | u64::from(self.is_told) << 1 | u64::from(self.is_own) << 2;
        level | here << 4 | how << 8 | letter(around) << 12
    }
}

/// Which of X4's ways to put somebody somewhere.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Put {
    /// A script puts them there (`persons::on_put`),
    There,
    /// at the end of a way at once, for they have no body here,
    AtOnce,
    /// or has them walk.
    Walks,
}

impl Put {
    /// From the right: which way, 1 if X4 did it, so many things around them before and after.
    pub(super) fn word(self, is_done: bool, [before, after]: [usize; 2]) -> u64 {
        self as u64 | u64::from(is_done) << 4 | letter(before) << 8 | letter(after) << 12
    }
}

/// How many things the live thing at `own` is in, one in the other, and the key of the first that has one.
fn around(own: Address) -> (usize, u64) {
    let key = |at: Address| leave::key_by_all(attention::runtime_of(at));
    let first = attention::chain(own).skip(1).find_map(key);
    (attention::chain(own).skip(1).count(), first.unwrap_or(0))
}

/// A script every PC runs heard `what` of the live thing at `own`, by way of `holder` if they were told to be in that.
pub(super) fn hears(own: Address, holder: Option<Address>, what: Heard) {
    if !asks::wanted() {
        return;
    }
    if !what.is_own {
        asks::answered(0, own.value(), LEVEL, what.level.max(0) as u64);
    }
    if !persons::is_person(own) {
        if !what.is_own {
            asks::answered(0, own.value(), OTHERS, what.word(around(own).0));
        }
        return;
    }
    let (many, first) = around(own);
    // In a place every PC works out all have the same.
    if what.is_own && many != 0 {
        return;
    }
    let named = |at: Address| leave::key_by_all(attention::runtime_of(at)).unwrap_or_else(|| around(at).1);
    asks::answered(0, own.value(), HEARD, what.word(many));
    asks::answered(0, own.value(), AROUND, first);
    asks::answered(0, own.value(), TOLD_IN, holder.map_or(0, named));
}

/// What holds a person in a place, from the right: 1 a chair, 2 a place of their own, 4 nothing moves them there, 8 a body.
pub(super) fn held_word(all: [bool; 4]) -> u64 {
    all.iter().rev().fold(0, |word, &own| word << 1 | u64::from(own))
}

/// A script every PC runs has put the live person at `own` somewhere near a player, and they `stand` so here: that goes to all.
pub(super) fn stands(own: Address, stand: persons::Person) {
    if !asks::wanted() {
        return;
    }
    asks::placed(SPOT, stand.place.map(f32::to_bits));
    asks::answered(0, own.value(), TURN, persons::turn_word(stand.turn).into());
    let [chair, place] = TIES.map(|kind| is_tied(own, kind));
    let held = held_word([chair, place, persons::is_still(own), stand.state & persons::BODY != 0]);
    asks::answered(0, own.value(), HELD, held);
}

/// A place in whole centimetres, 21 bits each from the right: what the lines have of it.
pub(super) fn spot(place: [f32; 3]) -> u64 {
    let bits = |own: f32| u64::from((own * 100.0) as i32 as u32 & 0x1f_ffff);
    place.into_iter().rev().fold(0, |all, own| all << 21 | bits(own))
}

/// One line more in step `tick` has room in `written`.
pub(super) fn has_room(written: &Cell<(u64, u64)>, tick: u64) -> bool {
    let many = Some(written.get()).filter(|own| own.0 == tick).map_or(0, |own| own.1);
    written.set((tick, many + 1));
    many < MOST
}

/// The line about the live `person`, whom X4 has put somewhere this `way`.
fn says(person: Address, way: u32) {
    let key = leave::key_by_all(attention::runtime_of(person));
    let Some((key, now)) = key.zip(persons::here(person)).filter(|_| has_room(&WRITTEN, gate::tick())) else {
        return;
    };
    let place = people_list::place_of(leave::key_by_all(now.parent).unwrap_or(0), now.place);
    let near = letter(attention::here(person).max(0) as usize);
    asks::of_ship(PLACED, key, way, u64::from(place) << 32 | near, spot(now.place));
}

/// The live `person` was to be laid where they were told to be, and `is_laid` there.
pub(super) fn laid(person: Address, is_laid: bool) {
    if asks::wanted() {
        says(person, if is_laid { 4 } else { 5 });
    }
}

/// X4 does `run` for a script, a put of the person at `who` this `way`; `is_done`: whether it did, by what it gives back.
pub(super) fn put<R>(way: Put, who: usize, run: impl FnOnce() -> R, is_done: impl Fn(&R) -> bool) -> R {
    let is_asked = asks::wanted() && attention::is_on() && told::is_common() && who != 0;
    let person = Some(Address::new(who)).filter(|&own| is_asked && persons::is_person(own));
    let Some(person) = person else { return run() };
    let sector = local::sector_key(who);
    let before = around(person);
    let done = run();
    if is_done(&done) {
        says(person, way as u32 + 1);
    }
    let after = around(person);
    if sector == 0 || after.0 == 0 || decides(sector) != Decides::Everyone {
        asks::answered(0, who, PUT, way.word(is_done(&done), [before.0, after.0]));
        asks::answered(0, who, BEFORE, before.1);
        asks::answered(0, who, AFTER, after.1);
    }
    done
}
