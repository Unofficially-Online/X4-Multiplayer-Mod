//! Is the picture's copy of where each player stands as new on this client as on the others?
//!
//! X4 writes a copy of every object's parent and place once a step and answers most questions for a place out of it: a
//! gun's aim, a door that asks who stands before it. In two test games one client's answer was another one's in the
//! first steps behind a player's arrival (out in a suit; aboard a new ship), as if its copy were a step older.
//!
//! Every step, behind the galaxy's build, each player's chain (their body, what it stands in, the ship or suit, its zone,
//! up to the sector) is compared with X4's own live answer at the build's time; and once more when the next step begins,
//! with what the build had left: whoever writes into the copy between the two shows there.
//!
//! The row's `copy_chain=STEPS/LINKS/OTHER` counts (OTHER: steps that begin with the other bank as the one to read),
//! `copy_chain_late=P/M/L,...` for each player: parents that were not the live one, places more than 1 cm from the live
//! one, places not published at all (X4 asks live there); `copy_chain_moved=N` links changed between build and step;
//! `copy_chain_last=STEP:PLAYER:LINK:WHAT:CM,...` the last ones (link 0 the body; WHAT p parent, m place, w changed).
//! Read the rows of all clients side by side: an entry on one alone is the fault, the same on all is X4's own way.
//! Observes only.
use core::ffi::c_void;

use x4::data::{component, component_view_cache, sector, universe};
use x4::math::sqrtf;
use x4::{Address, Cell, Row, float, gate, image};

use crate::players::slots::pilot_slots;

/// Players looked at.
const PLAYERS: usize = 8;
/// Links of one chain.
const LINKS: usize = 10;
/// The last entries kept.
const KEPT: usize = 8;
/// A place further away than this is another one (metres).
const APART: f32 = 0.01;
/// No distance: there is no place to compare.
const NONE: u32 = u32::MAX;

/// U::Component::GetTransformRelativeTo(thing, matrix, time, space, flag).
type RelativeFn = extern "C" fn(*mut c_void, *mut f32, f64, *mut c_void, u8);

/// One link as the build left it.
#[derive(Clone, Copy)]
struct Link {
    /// The thing; 0: the chain is over.
    at: usize,
    /// Its parent in the copy.
    parent: usize,
    /// Its published place's block.
    block: usize,
    /// The place in it.
    place: [f32; 3],
}

impl Link {
    /// No link.
    const NONE: Self = Self { at: 0, parent: 0, block: 0, place: [0.0; 3] };
}

/// One difference.
#[derive(Clone, Copy)]
struct Seen {
    /// The step.
    step: u64,
    /// The player, from 1.
    player: u32,
    /// The link in their chain.
    link: u32,
    /// What: its letter in the row.
    what: u8,
    /// Centimetres apart (`NONE`: no place to compare).
    cm: u32,
}

/// The step whose first build was looked at (the later builds of a step are the parentless ones').
static BUILT: Cell<u64> = Cell::new(u64::MAX);
/// The bank that build wrote.
static BANK: Cell<usize> = Cell::new(0);
/// The chains as it left them.
static LEFT: Cell<[[Link; LINKS]; PLAYERS]> = Cell::new([[Link::NONE; LINKS]; PLAYERS]);
/// Builds and links looked at; steps that began with the other bank to read.
static LOOKED: Cell<[u64; 3]> = Cell::new([0; 3]);
/// Each player's parents, places and missing places.
static LATE: Cell<[[u64; 3]; PLAYERS]> = Cell::new([[0; 3]; PLAYERS]);
/// Links changed between a build and the next step.
static MOVED: Cell<u64> = Cell::new(0);
/// Differences in all, and the last ones.
static COUNT: Cell<usize> = Cell::new(0);
/// The last ones.
static LAST: Cell<[Seen; KEPT]> =
    Cell::new([Seen { step: 0, player: 0, link: 0, what: b'-', cm: NONE }; KEPT]);

/// How far apart, in centimetres; None: not more than `APART`. A place that is no number is far.
fn apart(a: &[f32; 3], b: &[f32; 3]) -> Option<u32> {
    let [x, y, z] = [0, 1, 2].map(|i| a[i] - b[i]);
    let far = sqrtf(x * x + (y * y + z * z));
    if far <= APART {
        None
    } else if far < 1.0e7 {
        Some(float::to_u32_c(f64::from(far * 100.0)))
    } else {
        Some(NONE - 1)
    }
}

/// Keep a difference.
fn note(step: u64, player: usize, link: usize, what: u8, cm: u32) {
    let n = COUNT.get();
    COUNT.set(n + 1);
    LAST.set_at(n % KEPT, Seen { step, player: player as u32 + 1, link: link as u32, what, cm });
}

/// The bank's entry of `at`: its parent there and its block.
fn entry(at: Address, bank: usize) -> Option<(usize, Address)> {
    let view = at.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE);
    let parent = view.read::<usize>()?;
    Some((parent, view.offset(component_view_cache::proposed::POSE_BLOCK).read::<Address>()?))
}

/// The first three numbers of a block.
fn place_in(block: Address) -> Option<[f32; 3]> {
    let mut place = [0.0; 3];
    (!block.is_null() && block.read_slice(&mut place)).then_some(place)
}

/// Player `k`'s own body (from 0).
fn body(k: usize) -> Address {
    if k == 0 {
        let world = image::load_global(&universe::global::INSTANCE);
        let own = world.offset(universe::PLAYER.offset);
        if world.is_null() { Address::NULL } else { own.read::<Address>().unwrap_or(Address::NULL) }
    } else {
        pilot_slots::c_api::slot_player(k as u32 + 1)
    }
}

/// Where `at` is under `parent` at `now`, asked of X4.
fn live_place(at: Address, parent: Address, now: f64) -> Option<[f32; 3]> {
    let ask = image::address(component::function::TRANSFORM_RELATIVE_TO.rva).as_c_fn::<RelativeFn>()?;
    // the identity: position, then three rows
    let mut matrix = [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0f32];
    ask(at.as_c().cast(), matrix.as_mut_ptr(), now, parent.as_c().cast(), 0);
    Some([matrix[0], matrix[1], matrix[2]])
}

/// A build of X4's copy ended (frame thread): `bank` and `now` are its own.
pub(crate) fn built(bank: u64, now: f64) {
    let step = gate::tick();
    if cfg!(test) || bank > 1 || !gate::active() || gate::loading() || BUILT.get() == step {
        return;
    }
    BUILT.set(step);
    BANK.set(bank as usize);
    let sectors = image::address(sector::global::VTABLE.rva).value();
    let mut links = 0;
    for k in 0..PLAYERS {
        let mut chain = [Link::NONE; LINKS];
        let mut at = body(k);
        for (i, link) in chain.iter_mut().enumerate() {
            if at.is_null() || at.read::<usize>().is_none_or(|class| class == sectors) {
                break;
            }
            let Some(parent) = at.offset(component::PARENT.offset).read::<Address>() else { break };
            let Some((copied, block)) = entry(at, bank as usize) else { break };
            links += 1;
            let mut late = LATE.at(k);
            let place = place_in(block);
            if copied != parent.value() {
                late[0] += 1;
                note(step, k, i, b'p', NONE);
            } else if i != 0 && !parent.is_null() {
                // (a body's place is its walk's, which asks the client's camera: not for us to ask)
                match place {
                    None => late[2] += 1,
                    Some(place) => {
                        if let Some(cm) = live_place(at, parent, now).and_then(|live| apart(&place, &live)) {
                            late[1] += 1;
                            note(step, k, i, b'm', cm);
                        }
                    }
                }
            }
            LATE.set_at(k, late);
            *link = Link {
                at: at.value(),
                parent: copied,
                block: block.value(),
                place: place.unwrap_or([0.0; 3]),
            };
            at = parent;
        }
        LEFT.set_at(k, chain);
    }
    let [builds, all, other] = LOOKED.get();
    LOOKED.set([builds + 1, all + links, other]);
}

/// A step begins (frame thread), nothing has moved: the copy is still what the last step's build left.
pub(crate) fn step_begin(step: u64) {
    if cfg!(test) || BUILT.get().wrapping_add(1) != step || !gate::active() || gate::loading() {
        return;
    }
    let read = image::read_global::<u32>(&component::global::VIEW_CACHE_LATEST_INDEX);
    if read != Some(BANK.get() as u32) {
        let [builds, all, other] = LOOKED.get();
        LOOKED.set([builds, all, other + 1]);
    }
    for k in 0..PLAYERS {
        for (i, left) in LEFT.at(k).iter().enumerate().take_while(|(_, left)| left.at != 0) {
            let now = entry(Address::new(left.at), BANK.get());
            let cm = match now {
                Some((parent, block)) if parent == left.parent && block.value() == left.block => {
                    match place_in(block).and_then(|place| apart(&place, &left.place)) {
                        Some(cm) if !block.is_null() => cm,
                        _ => continue,
                    }
                }
                _ => NONE,
            };
            MOVED.set(MOVED.get() + 1);
            note(step, k, i, b'w', cm);
        }
    }
}

/// The row's fields.
pub(crate) fn fields(row: &mut Row<'_>) {
    let mark = row.mark();
    let [builds, links, other] = LOOKED.get();
    row.key("copy_chain").append_u64(builds).append_text("/").append_u64(links);
    row.append_text("/").append_u64(other);
    row.key("copy_chain_late");
    for (k, late) in LATE.get().iter().enumerate() {
        row.append_text(if k == 0 { "" } else { "," });
        row.append_u64(late[0]).append_text("/").append_u64(late[1]).append_text("/").append_u64(late[2]);
    }
    row.u64("copy_chain_moved", MOVED.get());
    row.key("copy_chain_last");
    let count = COUNT.get();
    for n in count.saturating_sub(KEPT)..count {
        let seen = LAST.at(n % KEPT);
        row.append_text(if n == count.saturating_sub(KEPT) { "" } else { "," });
        row.append_u64(seen.step).append_text(":").append_uint(seen.player).append_text(":");
        row.append_uint(seen.link).append_text(":");
        row.append_char(seen.what).append_text(":");
        if seen.cm == NONE {
            row.append_text("-");
        } else {
            row.append_uint(seen.cm);
        }
    }
    row.keep_whole_or_clear(mark, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A centimetre is the same place, three metres are another, and no number is far away.
    #[test]
    fn places_apart() {
        let at = [1.0f32, 2.0, 3.0];
        assert_eq!(apart(&at, &at), None);
        assert_eq!(apart(&at, &[1.0, 2.009, 3.0]), None);
        assert_eq!(apart(&at, &[1.0, 5.0, 3.0]), Some(300));
        assert_eq!(apart(&at, &[f32::NAN, 2.0, 3.0]), Some(NONE - 1));
    }

    /// The last ones stand in the row in their order.
    #[test]
    fn the_last_ones_are_kept() {
        for n in 0..KEPT as u64 + 3 {
            note(n, 0, 2, b'm', 300);
        }
        let first = (COUNT.get() - KEPT) % KEPT;
        assert!(LAST.at(first).step < LAST.at((first + 1) % KEPT).step);
        assert_eq!(LAST.at((COUNT.get() - 1) % KEPT).step, KEPT as u64 + 2);
    }
}
