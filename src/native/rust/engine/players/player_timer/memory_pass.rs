//! X4's player remembers five kinds of things for a time: what it scanned, what a long-range scan showed it, whose panels it
//! hacked, which mission offers it was told of, and which stations tell it their prices. In its Move one of the five is
//! looked through for what is over, and one number of the whole program says whose turn it is (six Moves a round, nothing in
//! the sixth). X4 has one player. Here every player's Move turns that number, so with two players each memory was looked
//! through for one of the two alone, and which one hung on how many Moves had run on this PC. With dynamic sector loading a
//! PC does not even run every player's Move. So a thing was forgotten on one PC and known on another: MEASURED in three-player
//! test games (s4-0557b-12-ring3 from step 8,120: an offer was new on two PCs and known on the third, and X4's mission scripts
//! heard of it there alone), and in reports of eight sessions of 0.29.4 to 0.29.5.6.
//!
//! Here the look belongs to the session's step: every player's memory number `step mod 6`, on every PC, in one order; so each
//! memory is looked through as often as X4 has it for its one player. The Moves' own look is held off meanwhile (`hold`): the
//! number is set to the turn in which X4 looks at nothing.
//!
//! X4's own functions do it, inside the scope of the player, as in its Move. Frame thread, at the step's start, no scope open.
//! When X4's code there is another one than expected, the Moves look, as before.
use x4::c::Opaque;
use x4::{Address, AtomicU64, Cell, Ordering::Relaxed, Row};

use super::c_api;
use super::fleet_pass::{at, target};
use super::state::STATE;
use super::types::STAND_IN_TAG;
use crate::players::slots::pilot_slots::c_api as slots;

/// The last slot.
const LAST_SLOT: u32 = 8;
/// The keys' tag of these looks (`STAND_IN_TAG` + a table index is a Move's, + 0x1_0000 the look for fleets).
const LOOK_TAG: u64 = STAND_IN_TAG | 0x2_0000;

/// X4's round of the memories, and the turn in which it looks at none and begins anew.
const ROUND: u64 = 6;
const NONE: u32 = 5;
/// The memories in the player, in the order of X4's turns.
const MEMORIES: [usize; 5] = [0x7410, 0x1_2ff0, 0x8_83b0, 0x8_90a0, 0x4_d9d0];
/// In a memory: how many things it has.
const ITEMS: usize = 0x38;
/// In a memory's table of functions: the one that lets go of what is over.
const LOOK: usize = 0x10;

/// Where the Move reads the number, writes the next one and begins anew: a four-byte displacement follows each.
const NUMBER: [(u32, &[u8]); 3] =
    [(0x71_31cc, &[0x8b, 0x05]), (0x71_31d2, &[0xff, 0xc0, 0x89, 0x05]), (0x71_31f3, &[0x89, 0x1d])];
/// What the Move does with it: which number leads where,
const TURNS: (u32, [u8; 25]) = (
    0x71_31da,
    [
        0x83, 0xe8, 0x01, 0x74, 0x40, 0x83, 0xe8, 0x01, 0x74, 0x32, 0x83, 0xe8, 0x01, 0x74, 0x24, 0x83, 0xe8,
        0x01, 0x74, 0x16, 0x83, 0xf8, 0x01, 0x74, 0x08,
    ],
);
/// and what is there: `MEMORIES` from the last to the first, and the call at `LOOK`.
const PLACES: (u32, [u8; 51]) = (
    0x71_31f9,
    [
        0xeb, 0x31, 0x49, 0x8d, 0x8f, 0xd0, 0xd9, 0x04, 0x00, 0xeb, 0x22, 0x49, 0x8d, 0x8f, 0xa0, 0x90, 0x08,
        0x00, 0xeb, 0x19, 0x49, 0x8d, 0x8f, 0xb0, 0x83, 0x08, 0x00, 0xeb, 0x10, 0x49, 0x8d, 0x8f, 0xf0, 0x2f,
        0x01, 0x00, 0xeb, 0x07, 0x49, 0x8d, 0x8f, 0x10, 0x74, 0x00, 0x00, 0x48, 0x8b, 0x01, 0xff, 0x50, 0x10,
    ],
);

/// X4's function of a memory: lets go of what is over.
type LookFn = extern "C" fn(Address);

/// The step of the last pass, 0 none.
static LIVE: AtomicU64 = AtomicU64::new(0);
/// X4's number.
static TURN: Cell<Address> = Cell::new(Address::NULL);
/// What it was when the session took over, and one more (0: not yet): every PC has its own, which was the fault.
static FIRST: AtomicU64 = AtomicU64::new(0);
/// Looks at a memory with something in it, and scopes refused.
static LOOKS: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// Things let go, by memory.
static GONE: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
/// The memory looked at.
static MEMORY: Cell<Address> = Cell::new(Address::NULL);

/// Where X4 keeps the number, when its code is what we know: all three places name the same one.
fn number() -> Option<Address> {
    use x4::image::{bytes_are, mapped};
    let is_known = mapped(TURNS.0) && bytes_are(TURNS.0, &TURNS.1) && bytes_are(PLACES.0, &PLACES.1);
    let [read, write, anew] = NUMBER.map(|code| is_known.then(|| target(code)).flatten());
    read.filter(|_| read == write && read == anew)
}

/// The function that looks `memory` through; none for what is no memory.
fn look_of(memory: Address) -> Option<LookFn> {
    let functions = at(memory, 0);
    (!functions.is_null()).then(|| at(functions, LOOK)).and_then(|look| look.as_c_fn::<LookFn>())
}

/// How many things `memory` has.
fn items(memory: Address) -> u64 {
    memory.offset(ITEMS).load_plain::<u64>()
}

/// Lets go of what is over in `MEMORY`. Runs as a player's Move does.
extern "C" fn look(_player: Opaque) {
    if let Some(look) = look_of(MEMORY.get()) {
        look(MEMORY.get());
    }
}

/// The memory whose turn it is in `step`; none in the sixth.
fn turn(step: u64) -> Option<usize> {
    usize::try_from(step % ROUND).ok().filter(|&which| which < MEMORIES.len())
}

/// Every step of a session with slots, on the frame thread.
pub fn pass(step: u64) {
    if !STATE.installed.is_set() {
        return;
    }
    if TURN.get().is_null() {
        let Some(number) = number() else { return }; // then the Moves look, as before
        TURN.set(number);
        FIRST.store(u64::from(number.load_plain::<u32>()) + 1, Relaxed);
    }
    LIVE.store(step, Relaxed);
    let Some(which) = turn(step) else { return };
    if slots::scope_slot() != 0 || slots::presentation_open() != 0 {
        REFUSED.fetch_add(1, Relaxed); // never at a step's start: another PC would look
        return;
    }
    for k in 1..=LAST_SLOT {
        let player = if k == 1 { slots::canonical_player() } else { c_api::slot_player(k) };
        let memory = player.offset(MEMORIES[which]);
        if player.is_null() || items(memory) == 0 {
            continue;
        }
        if k != 1 && c_api::scope_enter(k) == 0 {
            REFUSED.fetch_add(1, Relaxed);
            continue;
        }
        let before = items(memory);
        MEMORY.set(memory);
        c_api::move_keyed(look, Opaque::of_value(player.value()), LOOK_TAG | u64::from(k));
        LOOKS.fetch_add(1, Relaxed);
        GONE[which].fetch_add(before.saturating_sub(items(memory)), Relaxed);
        if k != 1 {
            c_api::scope_leave(k);
        }
    }
}

/// In front of a player's Move: the session looks, so that Move looks at none of its memories.
pub(super) fn hold(step: u64) {
    let live = LIVE.load(Relaxed);
    if live != 0 && live.abs_diff(step) <= 1 && !TURN.get().is_null() {
        TURN.get().store_plain::<u32>(NONE);
    }
}

/// A new session.
pub(super) fn clear() {
    for value in GONE.iter().chain([&LIVE, &FIRST, &LOOKS, &REFUSED]) {
        value.store(0, Relaxed);
    }
    TURN.set(Address::NULL);
}

/// Fields of the module's row, once a session looked. All but `memory_first` are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    if LIVE.load(Relaxed) != 0 {
        written(row);
    }
}

pub(super) fn written(row: &mut Row<'_>) {
    row.u64("memory_looks", LOOKS.load(Relaxed));
    row.u64("memory_refused", REFUSED.load(Relaxed));
    let names = ["memory_scans", "memory_long_scans", "memory_hacks", "memory_offers", "memory_prices"];
    for (name, count) in names.into_iter().zip(&GONE) {
        row.u64(name, count.load(Relaxed));
    }
    row.u64("memory_first", FIRST.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every memory has its turn once in six steps, as X4 has it for its one player, whatever PC it is.
    #[test]
    fn each_memory_has_its_turn() {
        let turns: [Option<usize>; 7] = core::array::from_fn(|i| turn(6_000 + i as u64));
        assert_eq!(turns, [Some(0), Some(1), Some(2), Some(3), Some(4), None, Some(0)]);
        assert_eq!(NONE, 5, "the turn in which X4's Move looks at none");
    }

    /// The places in X4's code are those of the list, from the last to the first.
    #[test]
    fn the_memories_are_those_x4_names() {
        for (i, place) in MEMORIES.iter().rev().enumerate() {
            let code = &PLACES.1[2 + 9 * i..];
            assert_eq!(code[..3], [0x49, 0x8d, 0x8f]);
            assert_eq!(code[3..7], u32::try_from(*place).expect("small").to_le_bytes());
        }
        assert_eq!(usize::from(PLACES.1[50]), LOOK);
    }

    /// X4's own function of the memory is called with the memory, and a memory without a table is left alone.
    #[test]
    fn x4s_own_function_looks() {
        extern "C" fn forgets_two(memory: Address) {
            memory.offset(ITEMS).store_plain::<u64>(items(memory) - 2);
        }
        let functions = [0, 0, forgets_two as *const () as usize];
        let mut memory = [0usize; 8];
        memory[0] = functions.as_ptr() as usize;
        memory[ITEMS / 8] = 5;
        MEMORY.set(Address::new(memory.as_mut_ptr() as usize));
        look(Opaque::NULL);
        assert_eq!(items(MEMORY.get()), 3);
        MEMORY.get().store_plain::<usize>(0);
        look(Opaque::NULL);
        assert_eq!(items(MEMORY.get()), 3);
    }

    /// The Moves' own look is held off only while the session looks.
    #[test]
    fn the_moves_look_again_after_the_session() {
        let mut number = 2u32;
        TURN.set(Address::new(&raw mut number as usize));
        let after = |step| {
            TURN.get().store_plain::<u32>(2);
            hold(step);
            TURN.get().load_plain::<u32>()
        };
        assert_eq!(after(100), 2);
        LIVE.store(100, Relaxed);
        assert_eq!([after(100), after(101), after(102)], [NONE, NONE, 2]);
        clear();
        assert!(TURN.get().is_null());
    }
}
