//! Who is hostile to whom, when one of two ships is a company's (issue 79).
//!
//! X4 keeps a quarrel of two ships as a mark on ONE of them, against the other's whole faction. For its player it takes care
//! that the mark never lies on the player's ship: an attack on it leaves none, its scripts put it on the other ship, and the
//! player's ship, asked how it stands to another one, looks at that one's mark. "Its player" is player 1's company alone:
//! a ship of player 2's that was shot at once became hostile to ALL ships of the attacker's faction.
//! Here every company is treated as X4 treats player 1's, by the list of companies (never by X4's player faction of the
//! moment, which changes while a player's own act runs):
//! - An attack by somebody who is no player's leaves no mark on a company's ship. Between two companies X4's answer stands.
//! - A company's ship looks at the other ship's mark. With player 1's company it is the other company's ship that is looked
//!   at, as X4 does; between two other companies the more hostile of the two marks counts, whoever asks.
//!
//! The scripts' part is tools/dev/native_gate_company_boost.xml: without it, or without this, a company's ships would not
//! defend themselves. In one shared company no function of X4's is touched.
use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::faction;
use x4::facts::Slot;
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, Row};

use super::companies;

/// An object of X4's.
type Thing = *mut c_void;
/// The owner of an object, with or without its cover.
type Owner = extern "C" fn(Thing) -> usize;
/// Who keeps an object's marks (its pilot, else itself): (object, where to) -> where to.
type Keeper = extern "C" fn(Thing, *mut Thing) -> usize;
/// How an object stands to a faction.
type ToFaction = extern "C" fn(Thing, usize) -> f32;
/// The same as a range: (object, where to, faction, by its cover, time) -> where to.
type RangeToFaction = extern "C" fn(Thing, *mut Range, usize, u8, f64) -> usize;
/// How an object stands to another one.
type ToThing = extern "C" fn(Thing, Thing) -> f32;
/// The same as a range: (object, where to, the other, by its cover, by the other's cover, time) -> where to.
type RangeToThing = extern "C" fn(Thing, *mut Range, Thing, u8, u8, f64) -> usize;
/// Whether an attack leaves a mark: (who is attacked, who attacks).
type Marks = extern "C" fn(Thing, Thing) -> u8;
/// The lowest and the highest.
type Range = [f32; 2];

/// X4's virtual functions: the owner as others see it ...
const COVER: Slot = Slot(0x1610 / 8);
/// ... and the true one ...
const OWNER: Slot = Slot(0x1620 / 8);
/// ... who keeps the marks ...
const KEEPER: Slot = Slot(0x1660 / 8);
/// ... how it stands to a faction ...
const TO_FACTION: Slot = Slot(0x1720 / 8);
/// ... and as a range.
const RANGE_TO_FACTION: Slot = Slot(0x1730 / 8);

/// How many functions of X4's go through here.
const DOORS: usize = 6;
/// The doors' places: a person's range and standing, a thing's, and the two questions whether an attack leaves a mark.
const PERSON_RANGE: usize = 0;
/// A person's standing.
const PERSON: usize = 1;
/// A thing's range.
const THING_RANGE: usize = 2;
/// A thing's standing.
const THING: usize = 3;
/// An object that cannot be destroyed is attacked.
const OBJECT_MARKS: usize = 4;
/// One that can be.
const DESTRUCTIBLE_MARKS: usize = 5;
/// The doors.
static TAKEN: Doors<DOORS> = Doors::untaken();

/// Answers by the other's mark, by the more hostile of two, attacks that left no mark. This PC's own numbers: its picture
/// asks too.
static COUNTS: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
/// The count of answers by the other's mark.
const TURNED: usize = 0;
/// The count of answers by both.
const BOTH: usize = 1;
/// The count of attacks without a mark.
const UNMARKED: usize = 2;

/// Whose mark answers.
#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    /// The asker's own.
    Own,
    /// The other's.
    Other,
    /// The more hostile of the two.
    Both,
}

/// Two who are asked about: who asks, the other, whose mark answers.
struct Pair {
    /// Who asks.
    asker: Thing,
    /// The other.
    other: Thing,
    /// Whose mark.
    by: By,
}

/// Whose mark answers a ship of company `asker` about one of `other` (0: no company); None: X4's own way.
fn by(asker: u8, other: u8) -> Option<By> {
    match (asker, other) {
        (0, _) => None,
        _ if asker == other => None,
        (_, 0) | (1, _) => Some(By::Other),
        (_, 1) => Some(By::Own),
        _ => Some(By::Both),
    }
}

/// The more hostile of two ranges.
fn worse(one: Range, two: Range) -> Range {
    if two[0] < one[0] { two } else { one }
}

/// Where, and X4's first instructions there.
fn doors() -> [Door; DOORS] {
    let door = |at: u32, head: &'static [u8], ours: Code| Door { at, head, ours };
    let first = &[0x48, 0x89, 0x5c, 0x24, 0x08]; // mov [rsp+8], rbx
    let second = &[0x48, 0x89, 0x5c, 0x24, 0x10]; // mov [rsp+0x10], rbx
    [
        door(0x55_6030, second, Code::of::<RangeToThing>(person_range)),
        door(0x55_5e70, second, Code::of::<ToThing>(person)),
        door(0x3e_9a30, first, Code::of::<RangeToThing>(thing_range)),
        door(0x3e_9770, first, Code::of::<ToThing>(thing)),
        door(0x6d_5790, first, Code::of::<Marks>(object_marks)),
        door(0x52_0300, first, Code::of::<Marks>(destructible_marks)),
    ]
}

/// Once a step, behind it, when the companies are known: the doors as soon as there is more than one.
pub(super) fn step() {
    if companies::are_several() {
        TAKEN.take(&faction::proposed::function::SET_RELATION, doors);
    }
}

/// The gate stops: X4's functions back.
pub(super) fn restore() -> bool {
    TAKEN.give_back(doors)
}

/// The status row's field, in a game of more than one company: the doors (1: ours); answers by the other's mark, by the
/// more hostile of two, attacks that left no mark.
pub(super) fn fields(row: &mut Row<'_>) {
    if TAKEN.state() != 0 {
        row.key("own_foes").append_uint(TAKEN.state());
        for count in &COUNTS {
            row.append_text("/").append_u64(count.load(Relaxed) as u64);
        }
    }
}

/// One more of `what`.
fn count(what: usize) {
    COUNTS[what].fetch_add(1, Relaxed);
}

/// The owner of `thing`: as others see it (`COVER`), or the true one (`OWNER`).
fn owner(thing: Thing, which: Slot) -> usize {
    vtable_entry_of_live::<Owner>(thing, which)(thing)
}

/// The number of a company, 0 for any other faction.
fn number(company: usize) -> u8 {
    companies::number_of_known(Address::new(company))
}

/// Who keeps the marks of `thing`.
fn keeper(thing: Thing) -> Thing {
    let mut found = ptr::null_mut();
    vtable_entry_of_live::<Keeper>(thing, KEEPER)(thing, &raw mut found);
    found
}

/// The pair, when the asker is a company's and the other somebody else's; None: X4's own way.
fn pair(asker: Thing, asker_owner: usize, other: Thing) -> Option<Pair> {
    let other_owner = owner(other, OWNER);
    let by = by(number(asker_owner), number(other_owner)).filter(|_| other_owner != 0)?;
    Some(Pair { asker, other, by })
}

/// A person (a pilot) asks: it keeps its marks itself.
fn of_person(asker: Thing, other: Thing) -> Option<Pair> {
    let mine = owner(asker, OWNER);
    if other.is_null() || number(mine) == 0 { None } else { pair(asker, mine, other) }
}

/// A thing asks: one with a pilot hands the question on to them (X4's own way, and then a person asks).
fn of_thing(asker: Thing, other: Thing) -> Option<Pair> {
    let mine = owner(asker, OWNER);
    if other.is_null() || number(mine) == 0 || keeper(asker) != asker {
        return None;
    }
    let other = keeper(other);
    if other.is_null() { None } else { pair(asker, mine, other) }
}

/// How `keeper` stands to the owner of `to`, by its marks.
fn stands(keeper: Thing, to: Thing) -> f32 {
    vtable_entry_of_live::<ToFaction>(keeper, TO_FACTION)(keeper, owner(to, COVER))
}

/// The same as a range; `cover`: by the keeper's cover, `to_cover`: by the other's.
fn ranges(keeper: Thing, cover: u8, to: Thing, to_cover: u8, time: f64) -> Range {
    let mut range = [0.0; 2];
    let faction = owner(to, if to_cover == 0 { OWNER } else { COVER });
    let ask = vtable_entry_of_live::<RangeToFaction>(keeper, RANGE_TO_FACTION);
    ask(keeper, &raw mut range, faction, cover, time);
    range
}

/// The standing of a pair.
fn standing(pair: &Pair) -> f32 {
    let own = || stands(pair.asker, pair.other);
    let others = || stands(pair.other, pair.asker);
    match pair.by {
        By::Own => own(),
        By::Other => {
            count(TURNED);
            others()
        }
        By::Both => {
            count(BOTH);
            own().min(others())
        }
    }
}

/// The range of a pair.
fn range(pair: &Pair, cover: u8, other_cover: u8, time: f64) -> Range {
    let own = || ranges(pair.asker, cover, pair.other, other_cover, time);
    let others = || ranges(pair.other, other_cover, pair.asker, cover, time);
    match pair.by {
        By::Own => own(),
        By::Other => {
            count(TURNED);
            others()
        }
        By::Both => {
            count(BOTH);
            worse(own(), others())
        }
    }
}

/// A range written where X4 wants it.
fn put(out: *mut Range, range: Range) -> usize {
    let at = Address::new(out as usize);
    at.store_plain(range[0]);
    at.offset(size_of::<f32>()).store_plain(range[1]);
    out as usize
}

/// How a person stands to `other`, as a range.
extern "C" fn person_range(this: Thing, out: *mut Range, other: Thing, cover: u8, others: u8, time: f64) -> usize {
    match of_person(this, other) {
        Some(pair) => put(out, range(&pair, cover, others, time)),
        None => TAKEN
            .x4::<RangeToThing>(PERSON_RANGE)
            .map_or(out as usize, |x4| x4(this, out, other, cover, others, time)),
    }
}

/// How a person stands to `other`.
extern "C" fn person(this: Thing, other: Thing) -> f32 {
    match of_person(this, other) {
        Some(pair) => standing(&pair),
        None => TAKEN.x4::<ToThing>(PERSON).map_or(0.0, |x4| x4(this, other)),
    }
}

/// How a thing stands to `other`, as a range.
extern "C" fn thing_range(this: Thing, out: *mut Range, other: Thing, cover: u8, others: u8, time: f64) -> usize {
    match of_thing(this, other) {
        Some(pair) => put(out, range(&pair, cover, others, time)),
        None => TAKEN
            .x4::<RangeToThing>(THING_RANGE)
            .map_or(out as usize, |x4| x4(this, out, other, cover, others, time)),
    }
}

/// How a thing stands to `other`.
extern "C" fn thing(this: Thing, other: Thing) -> f32 {
    match of_thing(this, other) {
        Some(pair) => standing(&pair),
        None => TAKEN.x4::<ToThing>(THING).map_or(0.0, |x4| x4(this, other)),
    }
}

/// Whether an attack of `attacker` leaves a mark on `victim`; `door`: X4's own answer.
fn marks(door: usize, victim: Thing, attacker: Thing) -> u8 {
    let is_ours = !attacker.is_null() && number(owner(victim, OWNER)) != 0;
    if is_ours && number(owner(attacker, COVER)) == 0 {
        count(UNMARKED);
        return 0;
    }
    TAKEN.x4::<Marks>(door).map_or(0, |x4| x4(victim, attacker))
}

/// An object that cannot be destroyed is attacked.
extern "C" fn object_marks(victim: Thing, attacker: Thing) -> u8 {
    marks(OBJECT_MARKS, victim, attacker)
}

/// One that can be destroyed is attacked.
extern "C" fn destructible_marks(victim: Thing, attacker: Thing) -> u8 {
    marks(DESTRUCTIBLE_MARKS, victim, attacker)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everybody who is no company's is X4's business, and so is one company among itself.
    #[test]
    fn others_stay_x4s() {
        assert!((0..=8).all(|other| by(0, other).is_none()));
        assert!((1..=8).all(|company| by(company, company).is_none()));
    }

    /// Every company's ship looks at the mark of a ship that is no company's, as player 1's does.
    #[test]
    fn every_company_is_as_player_ones() {
        assert!((1..=8).all(|company| by(company, 0) == Some(By::Other)));
    }

    /// Between two companies both sides get one answer, whoever asks.
    #[test]
    fn two_companies_agree() {
        for other in 2..=8 {
            assert_eq!((by(1, other), by(other, 1)), (Some(By::Other), Some(By::Own)));
            for third in (2..=8).filter(|&third| third != other) {
                assert_eq!(by(other, third), Some(By::Both));
            }
        }
    }

    /// The more hostile range counts, in either order.
    #[test]
    fn the_more_hostile_counts() {
        let (calm, foe) = ([0.0, 0.1], [-1.0, -0.5]);
        assert_eq!((worse(calm, foe), worse(foe, calm)), (foe, foe));
    }
}
