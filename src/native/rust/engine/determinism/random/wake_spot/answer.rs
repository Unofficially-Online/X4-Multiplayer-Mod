//! Who gets a look for a free place when it wakes, and the word its direction comes from (frame thread, in a step).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::Word;
use x4::data::{component, thread_state};
use x4::guard::{self, Flow};
use x4::{Address, Cell, Row, gate, image, lockstep, tls};

use super::{CACHED_BAY, ON, SAFE_POS, changed};
use crate::determinism::creation::world_identity;
use crate::perf::sector_owner::boxes;

/// X4's question `CACHED_BAY`: the ship, where the bay goes (0: none); it answers that place.
pub(super) type Ask = extern "C" fn(usize, usize) -> usize;
/// X4's `SAFE_POS`: the zone, where the place goes, the obstacles (0: X4 lists them), where the ship stands; on the stack
/// a cache, the size, the ship, three more, the direction (0: drawn) and ten more, handed on as they are.
#[rustfmt::skip]
pub(super) type Look = extern "C" fn(
    usize, usize, usize, usize, u64, u64, usize, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64,
) -> usize;

/// The domain of the ships' words.
const DOMAIN: u64 = 0x5834_4c57_414b_4553;
/// The most ships named in one row.
const NAMED: usize = 4;

/// A ship the two answers part: the step, the ship, its parent, the one in the view cache (keys the same everywhere).
type Parted = [u64; 4];

/// What happened (the status row): `COUNT_NAMES`.
static COUNTS: [AtomicU64; COUNT_NAMES.len()] = [const { AtomicU64::new(0) }; COUNT_NAMES.len()];
/// Their names: ships asked for; those whose parent changed in the step; those X4 would have left out and we do not, and
/// the other way round; looks with a word of their own; without one (no key); ships that got another place; ships X4
/// answered for, or whose look had the common word, because no step ran or another thread asked; looks for one of two stuck
/// things (this client's own).
const COUNT_NAMES: [&str; 9] =
    ["ws_asked", "ws_came", "ws_more", "ws_less", "ws_words", "ws_no_key", "ws_moved", "ws_other", "ws_stuck"];
/// Ships the question was asked for.
const ASKED: usize = 0;
/// Ships whose parent changed in the step.
const CAME: usize = 1;
/// Ships X4 would have left out and we do not.
const MORE: usize = 2;
/// Ships X4 would have taken and we leave out.
const LESS: usize = 3;
/// Looks whose direction came from a word of their own.
const WORDS: usize = 4;
/// Looks without one: the ship has no key.
const NO_KEY: usize = 5;
/// Ships that got another place than where they stood.
const MOVED: usize = 6;
/// Ships X4 answered for: no step ran, or another thread asked.
const OTHER: usize = 7;
/// Looks for one of two things that touched for too long.
const STUCK: usize = 8;
/// Every answer and place so far in one number: the same on every client.
static HASH: Cell<u64> = Cell::new(0);
/// The last ships the answers part, the newest at `(MORE + LESS - 1) % NAMED`.
static PARTED: Cell<[Parted; NAMED]> = Cell::new([[0; 4]; NAMED]);

/// One more of `count`; how many there were.
fn bump(count: usize) -> u64 {
    COUNTS[count].fetch_add(1, Relaxed)
}

/// The session's step runs, on its thread: the simulation answers. Everywhere else X4 does.
pub(in crate::determinism::random) fn in_step() -> bool {
    gate::active() && gate::boot_phase() == 3 && gate::tick() != 0 && gate::on_frame_thread()
}

/// The component's key, the same on every client; 0: none.
pub(in crate::determinism::random) fn key_of(component: usize) -> u64 {
    if component == 0 {
        return 0;
    }
    world_identity::portable_key(
        Address::new(component).offset(component::RUNTIME_ID.offset).load_plain::<u64>(),
    )
}

/// The parent in the view cache that X4 reads on this thread.
fn cached_parent(ship: usize) -> usize {
    let selector = tls::x4_block().offset(thread_state::VIEW_SELECTOR).load_plain::<u32>();
    let index = if selector == 0 {
        &component::global::VIEW_CACHE_INDEX
    } else {
        &component::global::VIEW_CACHE_LATEST_INDEX
    };
    let bank = image::load_value::<u32>(index) as usize;
    Address::new(ship)
        .offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE)
        .load_plain::<usize>()
}

/// The answer: `ours` in a step with value 2, else `x4s`.
const fn decided(mode: u32, in_step: bool, ours: bool, x4s: bool) -> bool {
    if in_step && mode == ON { ours } else { x4s }
}

/// The simulation's answer: a look for every ship but one that `came` in this step or that has no parent: X4 looks in the
/// parent's zone and would fall without one.
const fn gets_look(parent: usize, came: bool) -> bool {
    parent != 0 && !came
}

/// `x` goes into `HASH`.
fn fold(x: u64) {
    HASH.set(lockstep::mix(HASH.get() ^ x));
}

/// In the place of X4's first call: `out` gets 0 when the ship gets its look, itself when it stays where it is. X4 has
/// asked before that the ship is in no docking bay.
pub(super) extern "C" fn ask(ship: usize, out: usize) -> usize {
    let at = Address::new(out);
    if let Some(own) = image::address(CACHED_BAY).as_c_fn::<Ask>() {
        own(ship, out);
    }
    let (parent, cached) =
        (Address::new(ship).offset(component::PARENT.offset).load_plain::<usize>(), cached_parent(ship));
    let bay = at.load_plain::<usize>();
    let x4s = bay == 0 && parent == cached;
    let in_step = in_step();
    let came = changed::in_step(gate::tick(), ship);
    let ours = gets_look(parent, came);
    if in_step {
        bump(ASKED);
        if came {
            bump(CAME);
        }
        fold(key_of(ship) ^ u64::from(ours));
        if ours != x4s {
            let n = COUNTS[MORE].load(Relaxed) + COUNTS[LESS].load(Relaxed);
            bump(if ours { MORE } else { LESS });
            PARTED.set_at(n as usize % NAMED, [gate::tick(), key_of(ship), key_of(parent), key_of(cached)]);
        }
    } else {
        bump(OTHER);
    }
    let mode = super::mode();
    if mode == ON {
        // the branch behind the call is gone: this is the whole answer
        at.store_plain::<usize>(if decided(mode, in_step, ours, x4s) { 0 } else { ship });
    }
    out
}

/// Why a ship is looked for a place: it wakes, or it is stuck. Each has words of its own.
#[derive(Clone, Copy)]
enum Why {
    /// It wakes.
    Wakes,
    /// It touched another one for too long.
    Stuck,
}

/// The ship's own word for its look in step `step`.
const fn word(step: u64, ship: u64, why: Why) -> u64 {
    lockstep::seed(DOMAIN, step, ship, why as u64, 0, 0)
}

/// `all` with the word of the ship `key` on this thread; the caller's comes back, also when X4 unwinds.
fn with_word(key: u64, why: Why, all: impl FnOnce() -> usize) -> usize {
    let Some(rng) = Word::<u64>::at(tls::random_word_address()).filter(|_| key != 0) else {
        bump(NO_KEY);
        return all();
    };
    bump(WORDS);
    let callers = rng.get();
    guard::finally_flow(
        || {
            rng.set(word(gate::tick(), key, why));
            Flow::Done(all())
        },
        |_| rng.set(callers),
    )
}

/// In the place of X4's second call: the same call, with the ship's own word on the thread meanwhile.
#[allow(clippy::too_many_arguments)]
#[rustfmt::skip]
pub(super) extern "C" fn look(
    zone: usize, out: usize, listed: usize, from: usize, a5: u64, a6: u64, ship: usize, a8: u64, a9: u64, a10: u64,
    a11: u64, a12: u64, a13: u64, a14: u64, a15: u64, a16: u64, a17: u64, a18: u64, a19: u64, a20: u64, a21: u64,
) -> usize {
    let Some(own) = image::address(SAFE_POS).as_c_fn::<Look>() else { return out };
    let all = || own(
        zone, out, listed, from, a5, a6, ship, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18, a19, a20, a21,
    );
    if !in_step() {
        bump(OTHER);
        return all();
    }
    let before = Address::new(from).load_plain::<[u32; 3]>();
    boxes::watch(ship);
    let to = if super::mode() == ON { with_word(key_of(ship), Why::Wakes, all) } else { all() };
    let place = Address::new(out).load_plain::<[u32; 3]>();
    boxes::looked(key_of(ship), before, place);
    if place != before {
        bump(MOVED);
    }
    place.into_iter().for_each(|part| fold(u64::from(part)));
    to
}

/// In the place of X4's call in its physics step: the same look for the smaller of two things that touched for too long,
/// with that one's own word on the thread meanwhile. Where it is put is the same on every client that has the pair, and
/// a client that has it alone takes nothing from the word all share.
#[allow(clippy::too_many_arguments)]
#[rustfmt::skip]
pub(super) extern "C" fn apart(
    zone: usize, out: usize, listed: usize, from: usize, a5: u64, a6: u64, stuck: usize, a8: u64, a9: u64, a10: u64,
    a11: u64, a12: u64, a13: u64, a14: u64, a15: u64, a16: u64, a17: u64, a18: u64, a19: u64, a20: u64, a21: u64,
) -> usize {
    let Some(own) = image::address(SAFE_POS).as_c_fn::<Look>() else { return out };
    let all = || own(
        zone, out, listed, from, a5, a6, stuck, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18, a19, a20, a21,
    );
    if !in_step() {
        bump(OTHER);
        return all();
    }
    bump(STUCK);
    if super::mode() == ON { with_word(key_of(stuck), Why::Stuck, all) } else { all() }
}

/// Nothing happened yet (a session begins).
pub(super) fn forget() {
    changed::forget();
    super::published::forget();
    COUNTS.iter().for_each(|count| count.store(0, Relaxed));
    HASH.set(0);
    PARTED.set([[0; 4]; NAMED]);
}

/// The status row's fields; `ws_last`: the last ships whose answers differ, `step:ship:parent:cached`.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, count) in COUNT_NAMES.into_iter().zip(&COUNTS) {
        row.u64(name, count.load(Relaxed));
    }
    row.u64("ws_lost", changed::lost()).hex64("ws_hash", HASH.get()).key("ws_last");
    list(row, &PARTED.get());
}

/// `ships` as text, each a step and its keys; the unused ones (step 0) not, `-` for none.
pub(super) fn list<const N: usize>(row: &mut Row<'_>, ships: &[[u64; N]]) {
    if ships.iter().all(|ship| ship[0] == 0) {
        row.append_text("-");
    }
    for (i, ship) in ships.iter().filter(|ship| ship[0] != 0).enumerate() {
        if i != 0 {
            row.append_text(",");
        }
        row.append_u64(ship[0]);
        for key in &ship[1..] {
            row.append_text(":").append_hex_u64(*key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ours only in a step and only when it is on; X4's everywhere else.
    #[test]
    fn who_answers() {
        for (mode, in_step, ours) in
            [(ON, true, true), (ON, false, false), (1, true, false), (1, false, false)]
        {
            assert_eq!(decided(mode, in_step, true, false), ours);
            assert_eq!(decided(mode, in_step, false, true), !ours);
        }
    }

    /// A look for a ship in a zone, unless it came there in this step.
    #[test]
    fn who_gets_a_look() {
        assert!(gets_look(0x10, false));
        assert!(!gets_look(0x10, true) && !gets_look(0, false) && !gets_look(0, true));
    }

    /// A word hangs on the step and the ship alone.
    #[test]
    fn a_ship_has_its_own_word() {
        let wakes = |step, ship| word(step, ship, Why::Wakes);
        assert_eq!(wakes(3242, 0x5_2517), lockstep::seed(DOMAIN, 3242, 0x5_2517, 0, 0, 0), "as it always was");
        assert_ne!(wakes(3242, 0x5_2517), wakes(3242, 0x5_253d));
        assert_ne!(wakes(3242, 0x5_2517), wakes(3243, 0x5_2517));
        assert_ne!(wakes(3242, 0x5_2517), word(3242, 0x5_2517, Why::Stuck));
    }
}
