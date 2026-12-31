//! What a server's X4 leaves out besides the picture (`X4MP_SERVER_REST=N`, 16 when unset, `0` nothing). Nobody looks at it
//! and nobody sits before it, yet in every step X4 moved its menus and HUD, walked the scene for the player's camera and
//! drew the menus, all for a picture that `parked` leaves out (2.9 of 12.6 ms a step in a new game, 4.6 of 28.6 on a busy
//! save; 29 December). In a step without a picture, from step `FROM` on:
//! - X4's UI move rests (`ui_thread::run_apart`). The probe's step, which brings every player's commands, runs ahead of it
//!   by itself (`X4MP_PIPE_HUD`); without that order nothing rests.
//! - No camera walks its scene, and neither the menus nor the HUD's boxes are drawn (`pipe_hud::cameras`, `ui_thread`).
//!
//! One step in N does all of it as ever, picture or not: it empties the menus' queues, keeps the Multiplayer page alive, by
//! which the launcher talks to X4, and takes ended shakes off the player's camera, which X4 does nowhere but in the walk.
//! The worlds stay alike: menus and walk are each PC's own already. Another player's X4 walks another scene from another
//! place and has other menus open, and what they draw of random numbers and IDs is kept apart (render_rng, runtime_ids).
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Ordering, Row};

use super::state::STATE;
use crate::perf::switches;

/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// One full step in so many when the switch is not set.
const USUAL: u32 = 16;
/// The first step that may rest: X4's menus have been built by then.
const FROM: u64 = 300;

/// The switch's value.
static EVERY: AtomicU32 = AtomicU32::new(UNREAD);
/// UI moves left out.
static MENUS: AtomicU64 = AtomicU64::new(0);
/// Cameras that did not walk.
static WALKS: AtomicU64 = AtomicU64::new(0);

/// The switch: one or two digits; unset: `USUAL`; anything else: 0.
fn parse(length: u32, text: &[u8]) -> u32 {
    match (length, text) {
        (0, _) => USUAL,
        (1, [a @ b'0'..=b'9', ..]) => u32::from(a - b'0'),
        (2, [a @ b'1'..=b'9', b @ b'0'..=b'9', ..]) => u32::from(a - b'0') * 10 + u32::from(b - b'0'),
        _ => 0,
    }
}

/// One full step in so many; 0: nothing rests. Read once.
fn every() -> u32 {
    let known = EVERY.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 4];
    let length = switches::setting(c"X4MP_SERVER_REST", &mut text);
    let read = parse(length, &text);
    EVERY.store(read, Relaxed);
    read
}

/// The step of `tick` is `without` a picture and rests at a stride of `every`.
fn rests(without: bool, every: u32, tick: u64) -> bool {
    without && every != 0 && tick >= FROM && !tick.is_multiple_of(u64::from(every))
}

/// Nobody will see this step (any thread): it has no picture, and it is not the full one of its stride.
pub(crate) fn blind() -> bool {
    STATE.patched.load(Ordering::Relaxed) != 0 && rests(true, every(), x4::gate::tick())
}

/// X4's UI move of this step is left out (MoveWorker, slot 6, behind the probe's own step).
pub(crate) fn menus() -> bool {
    let rest = blind();
    MENUS.fetch_add(u64::from(rest), Relaxed);
    rest
}

/// One camera did not walk its scene.
pub(crate) fn walked_not() {
    WALKS.fetch_add(1, Relaxed);
}

/// The rest's fields of the `PERF_ENGINE` row, on a parked PC alone.
pub(crate) fn fields(row: &mut Row<'_>) {
    if STATE.armed.get() != 0 {
        row.uint("rest_every", every());
        row.u64("rest_menus", MENUS.load(Relaxed));
        row.u64("rest_walks", WALKS.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset is the usual stride, `0` and nonsense are off.
    #[test]
    fn the_switch() {
        let read = |text: &[u8]| parse(text.len() as u32, text);
        assert_eq!((read(b""), read(b"0"), read(b"8"), read(b"30")), (USUAL, 0, 8, 30));
        assert_eq!((read(b"x"), read(b"1x"), read(b"08"), read(b"100")), (0, 0, 0, 0));
    }

    /// Only a step without a picture rests, not while X4 builds its menus, and never with the switch off.
    #[test]
    fn only_a_step_nobody_sees() {
        assert!(rests(true, USUAL, FROM) && !rests(false, USUAL, FROM));
        assert!(!rests(true, 0, FROM) && !rests(true, USUAL, FROM - 1));
    }

    /// One step in N is a full one, whatever N: a shake that has ended leaves the camera there.
    #[test]
    fn one_step_in_so_many_is_full() {
        for every in 1..=99 {
            let full = (0..990).filter(|step| !rests(true, every, FROM + step)).count();
            assert!((990 / every as usize..=990 / every as usize + 1).contains(&full));
        }
    }
}
