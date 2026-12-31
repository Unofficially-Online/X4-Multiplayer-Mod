//! When the place of a ship in its formation is known already.
//!
//! X4's UpdateFormationState (0xe953b0) writes the formation bank from the leader's runtime ID, the ship's index, the
//! members' count and the formation's shape, a small object no code changes after it was built (another shape is
//! another object). Two shapes also use the time: Randomized and RotatingCircle, never answered here. After an
//! update one word is kept per ship: whose it is, and a hash over the ship, those inputs and the bank it wrote. The same
//! word again says that the update would write the same bank.
//!
//! X4MP_PIPE_FAR's own questions keep the words here, by the ship's Agent: of two ships on one slot the last one updated
//! is known and the other forgotten; it costs that one an update, and it says nothing about its place
//! (`Place::Forgotten`). Which ships those are hangs on this PC's addresses. X4MP_V3_REGISTER keeps them with the ship's
//! row in its own tables (`against`), so that every PC knows the same.
use core::ffi::c_void;

use x4::data::{formation, navigation_agent};
use x4::{Address, Cell};

use crate::determinism::navigation::path_parallel::fast_cheap::AGENT_FORMATION_PARENT;

/// The table's slots (a power of two; 512 KiB, about nine for each formation ship of a large save).
const SLOTS: usize = 1 << 16;
/// A word's bits that say whose it is; the others are the hash.
const WHOSE: u64 = 0xffff << 48;
/// The words, by the ship's Agent.
static WORDS: Cell<[u64; SLOTS]> = Cell::new([0; SLOTS]);

/// The ship's index in its formation (Agent).
const INDEX: usize = 0xf28;
/// An object's runtime ID.
const RUNTIME_ID: usize = 8;
/// The formation bank's bytes X4 writes, whole words: leader, type, spread, the place's matrix, the shape's count.
const BANK_WORDS: usize = 0x58 / 8;
/// The words of the place's matrix among them.
const MATRIX: core::ops::Range<usize> = 0x10 / 8..0x50 / 8;
/// The shape's virtual function that answers its type.
const SHAPE_TYPE_SLOT: usize = 8;
/// A shape's ships a line (all shapes).
const SHAPE_LINE: usize = 8;
/// A shape's two roll flags (all shapes).
const SHAPE_FLAGS: usize = 0x10;
/// The distance of a shape by distance.
const SHAPE_DISTANCE: usize = 0x18;
/// A shape round a point: its axes, four vectors.
const SHAPE_AXES: usize = 0x20;
/// Its radius and the flag of its side.
const SHAPE_RADIUS: usize = 0x60;

/// What is known of a ship's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// UpdateFormationState would write into the bank what it holds.
    Known,
    /// It would write something else: an input or the bank changed since the ship's last update.
    Changed,
    /// Nothing: there is another ship's word, or none.
    Forgotten,
    /// It moves with the time.
    Moving,
}

/// A shape's type function.
type TypeFn = extern "C" fn(*mut c_void) -> i32;

/// The fields a shape's place is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Its place never moves (Dummy).
    Still,
    /// By distance (Single file, V, lines, crosses, triangles, ...).
    Distance,
    /// Round a point (Circle, Half circle, Point guard, Inverse point guard).
    Round,
    /// It uses the time, or is not known: never answered.
    Moving,
}

/// X4's shape types (each class's GetType).
pub(super) const fn kind(shape_type: i32) -> Kind {
    match shape_type {
        1 => Kind::Still,
        4 | 5 | 10..=27 => Kind::Distance,
        6..=9 => Kind::Round,
        _ => Kind::Moving,
    }
}

/// A 64-bit hash of words.
struct Hash(u64);

impl Hash {
    /// One word more.
    #[inline(always)]
    fn add(&mut self, word: u64) {
        let x = (self.0 ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = x ^ (x >> 29);
    }
}

/// The formation's own part: members and shape. False: its shape moves, or it is not whole.
#[inline]
fn add_formation(hash: &mut Hash, formation: Address) -> bool {
    let begin = formation.offset(formation::MEMBERS).load_plain::<u64>();
    let end = formation.offset(formation::MEMBERS + 8).load_plain::<u64>();
    let shape = formation.offset(formation::proposed::SHAPE).load_plain::<Address>();
    if shape.is_null() {
        return false;
    }
    let vtable = shape.load_plain::<Address>();
    let Some(type_of) = vtable.offset(SHAPE_TYPE_SLOT).load_plain::<Address>().as_c_fn::<TypeFn>() else {
        return false;
    };
    let kind = kind(type_of(shape.as_c().cast()));
    hash.add(end.wrapping_sub(begin));
    hash.add(vtable.value() as u64);
    hash.add(shape.offset(SHAPE_LINE).load_plain::<u64>());
    hash.add(u64::from(shape.offset(SHAPE_FLAGS).load_plain::<u16>()));
    match kind {
        Kind::Still => {}
        Kind::Distance => hash.add(u64::from(shape.offset(SHAPE_DISTANCE).load_plain::<u32>())),
        Kind::Round => {
            for word in shape.offset(SHAPE_AXES).load_plain::<[u64; 8]>() {
                hash.add(word);
            }
            hash.add(u64::from(shape.offset(SHAPE_RADIUS).load_plain::<u32>()));
            hash.add(u64::from(shape.offset(SHAPE_RADIUS + 4).load_plain::<u8>()));
        }
        Kind::Moving => return false,
    }
    true
}

/// The shape of `formation` as one number, the same on every PC for the same shape; 0: there is none. Of a round one it does not
/// say where the middle is, and of one that moves with the time only the kind.
pub(crate) fn number_of(formation: Address) -> u64 {
    let shape = formation.offset(formation::proposed::SHAPE).load_plain::<Address>();
    if shape.is_null() {
        return 0;
    }
    let vtable = shape.load_plain::<Address>();
    let Some(type_of) = vtable.offset(SHAPE_TYPE_SLOT).load_plain::<Address>().as_c_fn::<TypeFn>() else {
        return 0;
    };
    let own = type_of(shape.as_c().cast());
    let mut hash = Hash(u64::from(own.unsigned_abs()));
    hash.add(shape.offset(SHAPE_LINE).load_plain::<u64>());
    hash.add(u64::from(shape.offset(SHAPE_FLAGS).load_plain::<u16>()));
    match kind(own) {
        Kind::Distance => hash.add(u64::from(shape.offset(SHAPE_DISTANCE).load_plain::<u32>())),
        Kind::Round => {
            hash.add(u64::from(shape.offset(SHAPE_RADIUS).load_plain::<u32>()));
            hash.add(u64::from(shape.offset(SHAPE_RADIUS + 4).load_plain::<u8>()));
        }
        Kind::Still | Kind::Moving => {}
    }
    hash.0
}

/// The bits of `agent` that choose its slot (the upper 16) and name it in its word (the next 16).
#[inline]
fn mixed(agent: Address) -> u64 {
    (agent.value() as u64 >> 4).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// The word of a formation ship whose formation bank is `bank`, never 0; None when its place moves.
#[inline]
pub(crate) fn word(agent: Address, bank: Address) -> Option<u64> {
    let leads = agent.offset(AGENT_FORMATION_PARENT).load_plain::<Address>();
    let flies = agent.offset(navigation_agent::FORMATION).load_plain::<Address>();
    let mut hash = Hash(agent.value() as u64);
    hash.add(u64::from(!leads.is_null()) | u64::from(!flies.is_null()) << 1);
    if !flies.is_null() {
        let first = flies.offset(formation::MEMBERS).load_plain::<Address>();
        if first.is_null() || first.value() == flies.offset(formation::MEMBERS + 8).load_plain::<usize>() {
            return None;
        }
        let leader = first.load_plain::<Address>();
        let ship = leader.offset(navigation_agent::COMPONENT).load_plain::<Address>();
        if ship.is_null() {
            return None;
        }
        hash.add(ship.offset(RUNTIME_ID).load_plain::<u64>());
        hash.add(agent.offset(INDEX).load_plain::<u64>());
        if !add_formation(&mut hash, flies) {
            return None;
        }
    }
    if !leads.is_null() && leads.value() != flies.value() && !add_formation(&mut hash, leads) {
        return None;
    }
    for (i, word) in bank.load_plain::<[u64; BANK_WORDS]>().into_iter().enumerate() {
        // a leader outside its own formation: X4 leaves the matrix as it is, and the two banks' may differ
        if !flies.is_null() || !MATRIX.contains(&i) {
            hash.add(word);
        }
    }
    hash.add(u64::from(bank.offset(BANK_WORDS * 8).load_plain::<u32>()));
    hash.add(u64::from(bank.offset(BANK_WORDS * 8 + 4).load_plain::<u8>()));
    // never 0, which is an empty slot
    Some(mixed(agent) << 16 & WHOSE | 1 << 48 | hash.0 & !WHOSE)
}

/// The table's slot of `agent`.
#[inline]
fn slot(agent: Address) -> Address {
    let i = (mixed(agent) >> 48) as usize & (SLOTS - 1);
    Address::new(WORDS.as_ptr() as usize).offset(i * size_of::<u64>())
}

/// The table's line of `agent` asked for.
#[inline]
pub(super) fn prefetch(agent: Address) {
    x4::mem::prefetch(slot(agent));
}

/// X4's UpdateFormationState just wrote `bank` for `agent` (the thread that ran it: one ship, one thread).
#[inline]
pub(crate) fn remember(agent: Address, bank: Address) {
    if let Some(word) = word(agent, bank) {
        slot(agent).store_plain::<u64>(word);
    }
}

/// What is known of the place of `agent`'s ship, whose formation bank is `bank`.
#[inline]
pub(crate) fn place(agent: Address, bank: Address) -> Place {
    known(word(agent, bank), slot(agent).load_plain::<u64>())
}

/// The same against the word `kept` elsewhere (0: none).
#[inline]
pub(crate) fn against(agent: Address, bank: Address, kept: u64) -> Place {
    known(word(agent, bank), kept)
}

/// A ship's `word` now against the one kept.
#[inline]
fn known(word: Option<u64>, kept: u64) -> Place {
    match word.map(|word| word ^ kept) {
        None => Place::Moving,
        Some(0) => Place::Known,
        Some(differ) if differ & WHOSE == 0 => Place::Changed,
        Some(_) => Place::Forgotten,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another hash is a change; another ship's word, or an empty slot, says nothing.
    #[test]
    fn another_ships_word_is_no_change() {
        let word = 0x0123 << 48 | 0x4567_89ab_cdef;
        assert_eq!(known(Some(word), word), Place::Known);
        assert_eq!(known(Some(word), word ^ 1), Place::Changed);
        assert_eq!(known(Some(word), word ^ 1 << 47), Place::Changed);
        assert_eq!(known(Some(word), word ^ 1 << 48), Place::Forgotten);
        assert_eq!(known(Some(word), 0), Place::Forgotten);
        assert_eq!(known(None, word), Place::Moving);
    }

    /// Agents 0xfa0 bytes apart: the many that share a slot do not share their name in it.
    #[test]
    fn ships_on_one_slot_are_told_apart() {
        extern crate std;
        let mut by_slot = std::collections::HashMap::new();
        let (mut shared, mut alike) = (0, 0);
        for i in 0..20_000usize {
            let bits = mixed(Address::new(0x2_1000_0000 + i * 0xfa0));
            let whose = bits << 16 & WHOSE | 1 << 48;
            if let Some(other) = by_slot.insert(bits >> 48, whose) {
                shared += 1;
                alike += u32::from(other == whose);
            }
        }
        assert!(shared > 100, "{shared}");
        assert_eq!(alike, 0);
    }
}
