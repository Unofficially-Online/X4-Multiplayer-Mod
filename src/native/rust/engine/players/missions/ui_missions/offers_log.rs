//! Which offers this PC holds, for whoever compares two PCs' logs: UI_MISSIONS_STATE gets one number made of the
//! lasting names of all open offers (`names_compute`), the same on both PCs while they hold the same ones, and of the
//! last change who came and who went, each by its name, with its script's cue and the key of the object it was made at.
//! The same offer can be about something else on another PC: MEASURED in test-goon-0506a, step 16,722, one scan mission of
//! one station, the names' number alike, and another place to scan on each PC, for a script of every PC had looked for a
//! ship with ore and found one more on player 2's. So `offers_held` is made of what the offers hold too: type, level,
//! reward, objectives, and every thing and ware the scripts that make the offer have in a variable, the target among them.
//! `held` are those numbers of the ones who came, in their order. An offer is read when it is first seen, so the number says
//! nothing about a PC that joined later.
//! Read alone: nothing in the game asks for it.
use x4::data::{self, component, cue, mission_offer::proposed as offer};
use x4::lockstep::mix;
use x4::{Address, Cell, Row, gate};

use super::c_api;
use super::cues_find;
use super::managers_read::{read_count, read_list, read_manager};
use super::names_compute::LIST_MAX;
use super::names_find::{content_at, read_live};
use crate::determinism::creation::world_identity;
use crate::perf::sector_owner::wrote;

/// The offers are looked at when their number changed, and in every step whose number is a multiple of this.
const EVERY: u64 = 20;
/// The offers of one change that are written out; the others are a number.
const NAMED: usize = 4;
/// The text's room.
const TEXT: usize = 768;
/// A cue's path is cut here.
const PATH: usize = 72;
/// The anchor of a cue's named variables, in the cue: X4's tree of them, as its save writer goes through it (0x111a260),
const VARIABLES: usize = 0x210;
/// and how many there are.
const VARIABLE_COUNT: usize = 0x238;
/// A cue and its parents, at most.
const DEEP: usize = 16;

/// An offer: its cue's runtime ID on this PC, its lasting name (0: unreadable so far) and what it held when that was read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Held {
    /// The ID.
    id: u64,
    /// The name.
    name: u64,
    /// See `holds`.
    held: u64,
}

/// No offer.
const NOBODY: Held = Held { id: 0, name: 0, held: 0 };

/// What the last look found.
static HELD: Cell<[Held; LIST_MAX]> = Cell::new([NOBODY; LIST_MAX]);
/// How many, and X4's number of offers then.
static COUNT: Cell<(usize, i32)> = Cell::new((0, -1));
/// The offers of this look.
static IDS: Cell<[u64; LIST_MAX]> = Cell::new([0; LIST_MAX]);
/// The text of the last change.
static LINE: Cell<[u8; TEXT]> = Cell::new([0; TEXT]);
/// Its length.
static LENGTH: Cell<usize> = Cell::new(0);

/// The number of all names, whatever their order; how many have none; the number of what the named ones hold.
fn sum(held: &[Held]) -> (u64, usize, u64) {
    held.iter().fold((0, 0, 0), |(names, nameless, all), h| match h.name {
        0 => (names, nameless + 1, all),
        name => (names.wrapping_add(mix(name)), nameless, all.wrapping_add(mix(mix(name) ^ h.held))),
    })
}

/// Entry `i` of X4's list.
fn entry(manager: Address, i: usize) -> Option<Address> {
    let list = manager.offset(data::mission_manager::OFFERS).read::<Address>()?;
    Some(list.offset(i * offer::SIZE as usize))
}

/// What the offer at `entry`, whose cue has the ID `id`, holds, the target its scripts chose with it: they have it in a
/// variable of the cue or of one of its parents.
fn holds(id: u64, entry: Option<Address>) -> u64 {
    let is_one = |at: &Address| !at.is_null();
    let parent = |at: &Address| at.offset(cue::PARENT).read::<Address>().filter(is_one);
    core::iter::successors(Some(cues_find::cue(id)).filter(is_one), parent)
        .take(DEEP)
        .filter(|at| at.offset(VARIABLE_COUNT).read::<u64>().is_some_and(|count| count != 0))
        .fold(u64::from(entry.and_then(content_at).unwrap_or(0)), |sum, at| {
            sum.wrapping_add(wrote::things_in(at.offset(VARIABLES)))
        })
}

/// The offers of `now` that are not in `before`, by ID.
fn others<'a>(now: &'a [Held], before: &'a [Held]) -> impl Iterator<Item = Held> + 'a {
    now.iter().copied().filter(|h| before.iter().all(|b| b.id != h.id))
}

/// Entry `i` of X4's list in words: `<object's key>:<the cue's path>`.
fn words(row: &mut Row<'_>, manager: Address, i: usize) {
    let entry = entry(manager, i);
    let object = entry
        .and_then(|entry| entry.offset(offer::PLACE).read::<Address>())
        .filter(|place| !place.is_null())
        .and_then(|place| place.offset(component::RUNTIME_ID.offset).read::<u64>());
    row.append_hex_u64(object.filter(|&id| id != 0).map_or(0, world_identity::portable_key)).append_text(":");
    let at = entry.and_then(|entry| entry.read::<u64>()).map_or(Address::NULL, cues_find::cue);
    let definition = if at.is_null() { None } else { at.offset(cue::DEFINITION).read::<usize>() };
    let mut path = [0u8; 1024];
    let n = definition.and_then(|definition| c_api::static_path(definition, &mut path)).unwrap_or(0);
    row.append_chars(&path[..n.min(PATH)]);
}

/// The text anew: `held` after `before`.
fn write(
    line: &mut [u8],
    held: &[Held],
    before: &[Held],
    mut words: impl FnMut(&mut Row<'_>, usize),
) -> usize {
    let mut row = Row::begin(line);
    let (all, nameless, hold) = sum(held);
    row.append_text(" offers_sum=").append_hex_u64_digits(all, 16);
    row.append_text(" offers_nameless=").append_u64(nameless as u64);
    row.append_text(" offers_held=").append_hex_u64_digits(hold, 16);
    for (key, now, then) in [(" came=", held, before), (" went=", before, held)] {
        row.append_text(key);
        let mut n = 0;
        for one in others(now, then) {
            if n < NAMED {
                row.append_text(if n == 0 { "" } else { "," }).append_hex_u64(one.name);
                if key == " came=" {
                    row.append_text("@");
                    words(&mut row, held.iter().position(|h| h.id == one.id).unwrap_or(0));
                }
            }
            n += 1;
        }
        if n > NAMED {
            row.append_text("+").append_u64((n - NAMED) as u64);
        } else if n == 0 {
            row.append_text("-");
        }
    }
    for (n, one) in others(held, before).take(NAMED).enumerate() {
        row.append_text(if n == 0 { " held=" } else { "," }).append_hex_u64(one.held);
    }
    if row.fits() { row.len() } else { 0 }
}

/// Look at the offers when it is time (UI thread, once a step).
fn look() {
    let manager = read_manager(data::mission_manager::global::INSTANCE.rva);
    let number = read_count(manager, data::mission_manager::OFFERS, offer::SIZE);
    let (n, last) = COUNT.get();
    if number == last && !gate::tick().is_multiple_of(EVERY) {
        return;
    }
    let Some(count) = IDS.with_mut(|ids| read_list(manager, data::mission_manager::OFFERS, offer::SIZE, ids))
    else {
        return;
    };
    let before = HELD.load();
    let before = &before[..n];
    COUNT.set((count, number));
    HELD.with_mut(|held| {
        for (i, one) in held[..count].iter_mut().enumerate() {
            let id = IDS.at(i);
            let known = before.iter().copied().find(|b| b.id == id && b.name != 0);
            *one = known.unwrap_or_else(|| {
                let name = read_live(id).unwrap_or(0);
                Held { id, name, held: if name == 0 { 0 } else { holds(id, entry(manager, i)) } }
            });
        }
        let held = &held[..count];
        let changed = others(held, before).next().is_some() || others(before, held).next().is_some();
        if changed || sum(held) != sum(before) || LENGTH.get() == 0 {
            LENGTH.set(LINE.with_mut(|line| write(line, held, before, |row, i| words(row, manager, i))));
        }
    });
}

/// The state's text in `out`, `n` bytes long, with the offers behind it: its length (`n` when they do not fit).
pub fn append(out: &mut [u8], n: i32) -> i32 {
    let Ok(at) = usize::try_from(n) else { return n };
    if at == 0 {
        return n;
    }
    look();
    let length = LENGTH.get();
    let end = at + length;
    if end >= out.len() {
        return n;
    }
    LINE.with_mut(|line| out[at..end].copy_from_slice(&line[..length]));
    out[end] = 0;
    end as i32
}

/// A new world: nothing is known.
pub fn forget() {
    COUNT.set((0, -1));
    LENGTH.set(0);
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::string::String;

    use super::*;

    /// The number does not depend on the order or on the IDs; the text names who came and who went.
    #[test]
    fn two_pcs_with_the_same_offers_say_the_same() {
        let of = |list: &[(u64, u64)]| {
            let mut held = [NOBODY; 8];
            for (one, &(id, name)) in held.iter_mut().zip(list) {
                *one = Held { id, name, held: name << 4 };
            }
            held
        };
        let (one, other) = (of(&[(1, 0x51), (2, 0x52), (3, 0x53)]), of(&[(9, 0x53), (7, 0x51), (8, 0x52)]));
        assert_eq!(sum(&one[..3]), sum(&other[..3]));
        assert_ne!(sum(&one[..3]), sum(&one[..2]));
        assert_eq!(sum(&of(&[(1, 0)])[..1]), (0, 1, 0));
        let mut elsewhere = other;
        elsewhere[1].held += 1;
        let (here, there) = (sum(&other[..3]), sum(&elsewhere[..3]));
        assert_eq!((here.0, here.1), (there.0, there.1));
        assert_ne!(here.2, there.2, "the same offers, one with another target");
        let mut line = [0u8; TEXT];
        let text = |line: &mut [u8], held: &[Held], before: &[Held]| {
            let n = write(line, held, before, |row, i| {
                row.append_text("at").append_u64(i as u64);
            });
            String::from_utf8(line[..n].to_vec()).expect("text")
        };
        let now = of(&[(1, 0x51), (3, 0x53), (4, 0x54)]);
        let said = text(&mut line, &now[..3], &one[..3]);
        assert!(said.contains(" offers_nameless=0 offers_held="), "{said}");
        assert!(said.ends_with(" came=54@at2 went=52 held=540"), "{said}");
        let said = text(&mut line, &now[..3], &now[..3]);
        assert!(said.ends_with(" came=- went=-"), "{said}");
        let many = of(&[(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)]);
        let said = text(&mut line, &many[..6], &[]);
        assert!(said.ends_with(" came=1@at0,2@at1,3@at2,4@at3+2 went=- held=10,20,30,40"), "{said}");
    }
}
