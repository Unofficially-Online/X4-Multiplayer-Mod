//! What the admission's attention changes leave behind: listeners X4 has destroyed that still stand in their object's
//! lists. X4's destructor takes a listener out for the MoveWorker's thread only; without that the object's next event
//! calls the dead one. The admission runs as that thread (C: session/join/move_worker.h), so `join_dead` stays 0.
//! C and Rust call these two functions: the join ships as C, and only Rust knows the thread identity.
use core::ffi::c_void;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, image};

use super::pipe_events;

/// A source's listener lists, one entry an event type, sorted.
const LISTS: usize = 0x28;
/// Bytes of an entry.
const ENTRY: usize = 0x28;
/// An entry's listeners.
const LISTENERS: usize = 8;
/// More of a kind is no list of X4's.
const MOST: usize = 1 << 16;
/// X4's listener destructor sets the table of its last base here: `lea rax, [rip + ...]`.
const LEAVES: (u32, [u8; 3]) = (0x99_86b4, [0x48, 0x8d, 0x05]);

/// Objects looked at, listeners met there, dead ones.
static MET: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// `run(what)` with the MoveWorker's thread identity, which waits; plain when there is none. For every piece of the
/// join on the main thread that makes X4 destroy something.
pub fn as_move_worker(run: Option<extern "C" fn(*mut c_void)>, what: *mut c_void) {
    if let Some(run) = run {
        pipe_events::as_move_worker(|| run(what));
    }
}

/// The words from `[at]` to `[at + 8]`, `step` bytes apart: nothing when they are no vector of X4's.
fn vector(at: Address, step: usize) -> impl Iterator<Item = Address> {
    let [from, to] = at.read::<[usize; 2]>().unwrap_or([0; 2]);
    let whole = from != 0 && to >= from && (to - from).is_multiple_of(step) && (to - from) / step <= MOST;
    (from..if whole { to } else { from }).step_by(step).map(Address::new)
}

/// Listeners in `source`'s lists, and how many of them have the table `dead` and no ID (the word behind it).
fn count(source: Address, dead: usize) -> (u64, u64) {
    let (mut met, mut gone) = (0, 0);
    let lists = source.offset(LISTS).read::<Address>().unwrap_or(Address::NULL);
    if lists.is_null() {
        return (met, gone);
    }
    for entry in vector(lists, ENTRY) {
        for at in vector(entry.offset(LISTENERS), size_of::<usize>()) {
            met += 1;
            // X4's allocator may have given the memory back
            let words = at.read::<Address>().and_then(|listener| listener.read::<[usize; 2]>());
            gone += u64::from(words.is_none_or(|[table, id]| table == dead && id == 0));
        }
    }
    (met, gone)
}

/// The function table a destroyed listener is left with; None in another X4.
fn dead_table() -> Option<usize> {
    if !image::mapped(LEAVES.0) || !image::bytes_are(LEAVES.0, &LEAVES.1) {
        return None;
    }
    let field = image::address(LEAVES.0).offset(LEAVES.1.len());
    Some(field.offset(4).value().wrapping_add_signed(field.load_plain::<i32>() as isize))
}

/// After X4 has changed the attention of `object` in the admission.
pub fn look(object: Address) {
    let Some(dead) = dead_table() else { return };
    let (met, gone) = count(object, dead);
    for (total, n) in MET.iter().zip([1, met, gone]) {
        total.fetch_add(n, Relaxed);
    }
}

/// Fields of the PERF_ENGINE row, on a joiner.
pub(crate) fn fields(row: &mut Row<'_>) {
    let [looked, met, dead] = MET.each_ref().map(|n| n.load(Relaxed));
    if looked != 0 {
        row.u64("join_attn_looked", looked);
        row.u64("join_listeners", met);
        row.u64("join_dead", dead);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two types with two and one listeners; the second type's is destroyed, the first type's second has the table
    /// of a destroyed one but an ID (a live object of that base).
    #[test]
    fn a_destroyed_listener_in_a_list_is_counted() {
        const TABLE: usize = 0x5000;
        let place = |words: &[usize]| words.as_ptr() as usize;
        let live = [0x7000usize, 5];
        let based = [TABLE, 6];
        let dead = [TABLE, 0];
        let first = [place(&live), place(&based)];
        let second = [place(&dead)];
        let entries = [
            [0x86usize, place(&first), place(&first) + 16, 0, 0],
            [0x1fc, place(&second), place(&second) + 8, 0, 0],
        ];
        let vector = [entries.as_ptr() as usize, entries.as_ptr() as usize + 2 * ENTRY, 0];
        let mut source = [0usize; 6];
        source[LISTS / 8] = place(&vector);
        assert_eq!(count(Address::new(place(&source)), TABLE), (3, 1));
        source[LISTS / 8] = 0;
        assert_eq!(count(Address::new(place(&source)), TABLE), (0, 0));
    }
}
