//! The answers: their counts and their rows (frame thread, in a step).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate};

use super::marks;
use super::ring::{self, Said};
use crate::determinism::creation::world_identity;

/// `component`: 0 whole, 1 a wreck.
const WRECK: usize = 0x68;

/// The answers, a row's `kind` as in the test kits. 'Can I see it': its number is nobody's.
const KIND_NOBODY: u8 = 2;
/// It is in another sector.
const KIND_ELSEWHERE: u8 = 3;
/// The radar has no contact with it.
const KIND_UNSEEN: u8 = 4;
/// No answer: a large ship died.
const KIND_DIED: u8 = 5;
/// The asker is in no sector.
const KIND_NO_SECTOR: u8 = 6;
/// Yes.
const KIND_SEEN: u8 = 9;

/// The deaths of large ships named in the line.
const NAMED: usize = 4;
/// `cansee` of nobody.
const NOBODY: usize = 0;
/// Of one in another sector.
const ELSEWHERE: usize = 1;
/// Not seen.
const UNSEEN: usize = 2;
/// Seen.
const SEEN: usize = 3;
/// Askers in no sector.
const NO_SECTOR: usize = 4;
/// Large ships that died.
const LARGE_DIED: usize = 5;
/// Those of them that are a wreck now.
const LARGE_WRECK: usize = 6;
/// The counts' names.
const NAMES: [&str; 7] =
    ["ta_nobody", "ta_elsewhere", "ta_unseen", "ta_seen", "ta_no_sector", "ta_large_died", "ta_large_wreck"];
/// What happened, by `NAMES`.
static COUNTS: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];
/// The last large ships that died, the newest at `(ta_large_died - 1) % NAMED`: the step, the key, how it is now.
static LARGE: Cell<[(u64, u64, u64); NAMED]> = Cell::new([(0, 0, 0); NAMED]);

/// A new session.
pub(super) fn forget() {
    COUNTS.iter().for_each(|count| count.store(0, Relaxed));
    LARGE.set([(0, 0, 0); NAMED]);
    ring::forget();
}

/// One more; how many there were.
fn count(what: usize) -> u64 {
    COUNTS[what].fetch_add(1, Relaxed)
}

/// The object's key, the same on every PC; 0: none.
fn key_of(object: Address) -> u64 {
    if object.is_null() {
        return 0;
    }
    world_identity::portable_key(object.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// The key of what it hangs on.
fn parent_key(object: Address) -> u64 {
    key_of(object.offset(component::PARENT.offset).load_plain::<Address>())
}

/// How an object is, in one number: from the right a wreck, how far its death has come, 0, its attention, one byte
/// each; then `reason`.
fn packed(wreck: u32, life: u8, attention: i32, reason: u32) -> u64 {
    u64::from(u32::from_le_bytes([wreck as u8, life, 0, attention as u8])) | u64::from(reason) << 32
}

/// How `object` is.
fn state_of(object: Address, reason: u32) -> u64 {
    packed(
        object.offset(WRECK).load_plain::<u32>(),
        object.offset(component::LIFECYCLE).load_plain::<u8>(),
        object.offset(component::ATTENTION.offset).load_plain::<i32>(),
        reason,
    )
}

/// One more row, and what of it must be the same on every PC into the sum: of the state a wreck, and dead or not. The
/// attention can be one PC's own, a number that is nobody's always is.
fn keep(said: Said) {
    let state = if said.kind == KIND_NOBODY { 0 } else { said.state & 0xffff };
    marks::add(marks::TOLD, gate::tick(), &[said.kind.into(), said.owner, said.target, state]);
    ring::keep(said);
}

/// Nobody has the number `runtime` that `cansee` was asked of.
pub(super) fn nobody(runtime: u64) {
    count(NOBODY);
    let target = world_identity::portable_key(runtime);
    keep(Said { kind: KIND_NOBODY, target, state: runtime, ..Said::NONE });
}

/// `asker` is in no sector: it sees nobody.
pub(super) fn no_sector(asker: Address) {
    count(NO_SECTOR);
    let (owner, owner_in) = (key_of(asker), parent_key(asker));
    keep(Said { kind: KIND_NO_SECTOR, owner, owner_in, ..Said::NONE });
}

/// `target` is not in the sector of `asker`.
pub(super) fn elsewhere(asker: Address, target: Address) {
    count(ELSEWHERE);
    answered(KIND_ELSEWHERE, asker, target);
}

/// The radar's answer.
pub(super) fn seen(asker: Address, target: Address, is_seen: bool) {
    count(if is_seen { SEEN } else { UNSEEN });
    answered(if is_seen { KIND_SEEN } else { KIND_UNSEEN }, asker, target);
}

/// The row of an answer about a target that is there.
fn answered(kind: u8, asker: Address, target: Address) {
    keep(Said {
        kind,
        owner: key_of(asker),
        target: key_of(target),
        state: state_of(target, 0),
        target_in: parent_key(target),
        owner_in: parent_key(asker),
        ..Said::NONE
    });
}

/// The large `ship` died of `reason`; how it is now.
pub(super) fn died(ship: Address, reason: u32) {
    let (target, state) = (key_of(ship), state_of(ship, reason));
    let newest = count(LARGE_DIED) as usize % NAMED;
    if state & 0xff == 1 {
        count(LARGE_WRECK);
    }
    let mut named = LARGE.get();
    named[newest] = (gate::tick(), target, state);
    LARGE.set(named);
    keep(Said { kind: KIND_DIED, target, state, target_in: parent_key(ship), ..Said::NONE });
}

/// The line's fields: `NAMES`, how many answers `ring` was given, then `LARGE`: `ta_large=step/key/state,..`.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, count) in NAMES.iter().zip(&COUNTS) {
        row.u64(name, count.load(Relaxed));
    }
    row.u64("ta_rows", ring::count());
    row.key("ta_large");
    for (step, key, state) in LARGE.get() {
        row.append_u64(step).append_text("/").append_hex_u64(key).append_text("/").append_hex_u64(state);
        row.append_text(",");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each part of an object's state has a place of its own, where the test kits have it.
    #[test]
    fn a_state_is_read_byte_by_byte() {
        assert_eq!(packed(1, 2, 7, 0x51), 0x51_0700_0201);
        assert_eq!(packed(0, 0, 5, 0) & 0xffff, 0); // whole and alive
        assert_ne!(packed(0, 2, 5, 0) & 0xff00, 0); // dead, no wreck
    }
}
