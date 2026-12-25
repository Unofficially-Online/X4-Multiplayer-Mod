//! The cockpit view is the view of X4's own player, whichever player's scope is open.
//!
//! On every PC the camera in use hangs on X4's own player's object, slot 1's: for each picture that object is lent the
//! room of the PC's own player. X4's way back to the cockpit (0x9f9fe0) hangs the camera on the universe's player, and
//! inside slot k's scope that is slot k's object. The camera then stood on an object that no picture lends a room, and
//! that is off the tree of parents while its player walks: the interface found no space above it (`super`'s crash).
//! Who asks inside a scope is X4's business: the player's Move in a scene, a teleport, a thing that is gone, a script.
//! So the cure is where all of them pass: the two calls of which one hangs the camera, through the camera's anchor
//! scene in everyday play, straight while a full-screen scene runs.
//!
//! For that one call the universe's player is X4's own, as it is outside every scope, where a key press does the same:
//! X4 compares the two to change the keys' context (cockpit, outside view) and to listen at the thing looked at. The
//! camera and the keys are this PC's alone; the scope's player is back before the next instruction of X4's.
//!
//! What it does not do: a foreign player's asker that nobody judges still ends this PC's outside view (the view's mode
//! is set before the call). It then ends in the right cockpit.
//!
//! A cure, so no switch; code that is not X4's stays as it is (`sv_state` 2).
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::universe;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, Row, gate, image};

use crate::players::slots::pilot_slots;

/// X4's functions, five and six arguments (the sixth is not read by the first); both hang on their second.
type Hang = extern "C" fn(usize, usize, usize, usize, usize, usize) -> usize;
/// Ours in their place: theirs, then the caller's frame up to the address that one returns to.
type Ours = extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize) -> usize;
/// The jumps to ours.
type Page = CodePage<4096>;
/// Room for each.
const STRIDE: u32 = 16;

/// A call of the way back to the cockpit.
struct Call {
    /// Where, and the start of the 16 bytes it lies in.
    site: u32,
    /// X4's bytes.
    code: [u8; 5],
    /// The function called and its head.
    callee: (u32, [u8; 16]),
    /// Ours.
    ours: Ours,
}
/// Both: hang the camera's anchor scene under the anchor, then the camera; the camera straight (a full-screen scene).
const CALLS: [Call; 2] = [
    Call {
        site: 0x9f_a191,
        code: [0xe8, 0x9a, 0xd5, 0xee, 0xff],
        callee: (0x8e_7730, *b"\x48\x89\x5c\x24\x10\x48\x89\x6c\x24\x18\x48\x89\x74\x24\x20\x57"),
        ours: hang::<0>,
    },
    Call {
        site: 0x9f_a16b,
        code: [0xe8, 0xd0, 0x3c, 0xf8, 0xff],
        callee: (0x97_de40, *b"\x4c\x89\x44\x24\x18\x48\x89\x54\x24\x10\x53\x56\x57\x48\x83\xec"),
        ours: hang::<1>,
    },
];
/// X4's code round them, the same in both builds: the frame that `Ours` reads through, the anchor's way to each call.
const ROUND: [(u32, &[u8]); 3] = [
    (0x9f_9fe5, b"\x55\x48\x83\xec\x40\xf7\x05"),
    (0x9f_a160, b"\x48\x8b\xd7\xc6\x44\x24\x20\x01\x48\x8b\xce"),
    (0x9f_a180, b"\x24\x28\x01\x45\x33\xc9\x4c\x8b\xc6\xc6\x44\x24\x20\x00\x48\x8b\xd7"),
];

/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// 0 not tried, 1 ours, 2 refused.
static STATE: AtomicU32 = AtomicU32::new(0);
/// Views given back to X4's own player, by `CALLS`.
static TURNED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Of the first and of the last one: the step, the scope's slot, the 9.00 address X4's asker goes on at (0: not X4's).
static TURNS: [[AtomicU64; 3]; 2] = [const { [const { AtomicU64::new(0) }; 3] }; 2];

/// Whom the camera hangs on instead of `anchor`, when that is the scope's player `now` (or nobody, a player off the
/// tree) and not X4's own, `first`. With no player in the universe (X4's teardown) `first` may be gone: X4 as it is.
fn viewer(anchor: usize, now: usize, first: usize) -> Option<usize> {
    (first != 0 && now != 0 && now != first && (anchor == now || anchor == 0)).then_some(first)
}

/// Views given back so far.
fn turned() -> u64 {
    TURNED.iter().map(|n| n.load(Relaxed)).sum()
}

/// Keep who asked, through call `which`.
fn keep(which: usize, turn: [u64; 3]) {
    let first = turned() == 0;
    TURNED[which].fetch_add(1, Relaxed);
    for kept in TURNS.iter().skip(usize::from(!first)) {
        for (to, value) in kept.iter().zip(turn) {
            to.store(value, Relaxed);
        }
    }
}

/// X4 hangs the camera in use for the cockpit view, by call `I`.
extern "C" fn hang<const I: usize>(
    a: usize,
    anchor: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    _: usize,
    _: usize,
    _: usize,
    asker: usize,
) -> usize {
    let Some(x4) = image::address(CALLS[I].callee.0).as_c_fn::<Hang>() else { return 0 };
    let player = image::load_value::<Address>(&universe::global::INSTANCE).offset(universe::PLAYER.offset);
    let scope = player.load_plain::<Address>();
    let first = pilot_slots::c_api::canonical_player();
    let Some(viewer) = viewer(anchor, scope.value(), first.value()) else {
        return x4(a, anchor, c, d, e, f);
    };
    let by = Address::new(asker);
    let by = if image::contains(by.as_c().cast()) { image::rva900_of(by) as u64 } else { 0 };
    keep(I, [gate::tick(), u64::from(pilot_slots::c_api::scope_slot()), by]);
    player.store_plain(first);
    let answer = x4(a, viewer, c, d, e, f);
    player.store_plain(scope);
    answer
}

/// Call `i` of our page.
fn call(page: Page, i: usize) -> Option<[u8; 5]> {
    let rel = patch::rel32(image::address(CALLS[i].site), page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    Some(patch::call_bytes(rel))
}

/// The page with the jumps, when X4's code is the code we know.
fn prepare() -> Option<Page> {
    let known = |at: u32, code: &[u8]| image::mapped(at) && image::bytes_are(at, code);
    let known = ROUND.iter().all(|(at, code)| known(*at, code))
        && CALLS.iter().all(|call| known(call.site, &call.code) && known(call.callee.0, &call.callee.1));
    if !known {
        return None;
    }
    let near = &x4::data::player_controller::proposed::function::GET_TRANSFORM;
    let page = Page::near(near, |page| (0..CALLS.len()).all(|i| call(page, i).is_some()))?;
    let jumps = |(i, call): (usize, &Call)| (i as u32 * STRIDE, Code::of::<Ours>(call.ours));
    page.write(|writer| CALLS.iter().enumerate().map(jumps).all(|(at, ours)| writer.jump(at, ours)))
        .then_some(page)
}

/// Both calls, X4's for ours or back; false: at least one was neither. Each is one write inside 16 bytes, one whole
/// instruction.
fn swap(page: Page, on: bool) -> bool {
    let base = Address::new(image::base() as usize);
    CALLS.iter().enumerate().fold(true, |ok, (i, x4)| {
        call(page, i).is_some_and(|ours| {
            let (from, to) = if on { (x4.code, ours) } else { (ours, x4.code) };
            patch::swap_block(base, x4.site, &from, &to)
        }) && ok
    })
}

/// A step begins (frame thread): the cure is in from the first one.
pub(super) fn step_begin() {
    if STATE.load(Relaxed) != 0 {
        return;
    }
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    let both = page.is_some_and(|page| swap(page, true));
    if let (false, Some(page)) = (both, page) {
        swap(page, false); // the one that was taken
    }
    STATE.store(if both { 1 } else { 2 }, Relaxed);
}

/// X4's calls back (the gate's stop).
pub(super) fn restore() -> bool {
    STATE.swap(0, Relaxed) != 1 || PAGE.get().is_some_and(|page| swap(page, false))
}

/// Fields of the `PERF_ENGINE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sv_state", STATE.load(Relaxed));
    row.key("sv_turned").append_u64(TURNED[0].load(Relaxed));
    row.append_text("/").append_u64(TURNED[1].load(Relaxed));
    if turned() == 0 {
        return;
    }
    let [first, last] = &TURNS;
    for (i, name) in ["sv_step", "sv_slot", "sv_by"].into_iter().enumerate() {
        row.key(name);
        for (kept, between) in [(first, ""), (last, "/")] {
            row.append_text(between);
            let value = kept[i].load(Relaxed);
            if i == 2 {
                row.append_hex_u64(value)
            } else {
                row.append_u64(value)
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a scope's player gives way, and only to X4's own; a thing looked at stays.
    #[test]
    fn the_view_is_x4s_own_players() {
        assert_eq!(viewer(2, 2, 1), Some(1));
        assert_eq!(viewer(0, 2, 1), Some(1)); // slot 2 walks: nothing above it
        assert_eq!(viewer(1, 1, 1), None); // outside every scope: X4 as it is
        assert_eq!(viewer(0, 1, 1), None);
        assert_eq!(viewer(7, 2, 1), None);
        assert_eq!(viewer(1, 2, 1), None);
        assert_eq!(viewer(2, 2, 0), None); // no session
        assert_eq!(viewer(0, 0, 1), None); // no player: X4 takes everything down
    }

    /// Each call is whole in 16 bytes, calls the function whose head is checked, and the anchor goes there.
    #[test]
    fn the_calls_are_x4s() {
        for call in &CALLS {
            assert!(call.site % 16 <= 11);
            let rel = i64::from(i32::from_le_bytes([call.code[1], call.code[2], call.code[3], call.code[4]]));
            assert_eq!((call.code[0], i64::from(call.site) + 5 + rel), (0xe8, i64::from(call.callee.0)));
            assert!(ROUND.iter().any(|(at, code)| {
                at + code.len() as u32 == call.site && code.windows(3).any(|x4| x4 == [0x48, 0x8b, 0xd7])
            }));
        }
    }

    /// The first asker stays, the last one is replaced; the two calls count apart.
    #[test]
    fn who_asked_is_kept() {
        for (step, which) in [(5, 0), (6, 1), (9, 0)] {
            keep(which, [step, 2, 0x71_3091]);
        }
        assert_eq!(TURNED.each_ref().map(|n| n.load(Relaxed)), [2, 1]);
        assert_eq!(TURNS.each_ref().map(|turn| turn[0].load(Relaxed)), [5, 9]);
    }
}
