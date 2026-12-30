//! `X4MP_LOST_WRECK` (unset: on; 0: as before, for a test): the own ship of a player who is not in it, once it is a wreck.
//!
//! X4 keeps a destroyed large ship as a wreck for about 30 minutes: it is still known under its number, its life byte
//! stays 0 and it has a hull again. Only its state says that it is no ship any more (`pilot_slots::seat`, `wrecked`).
//! `dying` asks the life byte and the hull, so a large ship that was shot down while its player walked on a station or
//! sat at a post of another ship stayed his ship. A slot with a ship gets no view point for the place its player walks
//! in, X4 let that place go, and he stood there and could not walk unless another player came.
//!
//! Now it is a loss as a small ship's end is: he walks on without a ship. Who sits at a post of another ship gets up
//! first, whatever the size of the lost ship: until now a small one's end counted as the death of a player who sat safe
//! in another ship. Who walks about in the own ship as it becomes a wreck, and lives, gets a suit as when a small ship
//! ends around him; before this he stayed in the wreck. A player at the controls: as before.
//! The same on every client: a switch of the host.
//! X4 may refuse to let a player get up. Then he is counted dead as before this cure (the row `refused:k,die:k`), in the
//! same step on every PC; the game goes on (`pfslot_lost_rise` in `pilot_foot_slots/owner.h` says what still stops it).
//! In the `PILOT_DEATH_STATUS` row `wreck=<the switch>/<wrecks that were a loss>/<players who got up from a post for it>/
//! <players whom X4 refused it>`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

use x4::data::cam_cull::COMP_STATE_OFFSET;
use x4::data::component;
use x4::{Address, CText, Row};

use super::c_api::{self, PilotSlot};
use super::pins_verify::event;
use crate::perf::switches;

/// The switch: 0 off.
const SWITCH: &CStr = c"X4MP_LOST_WRECK";
/// `SETTING`: not read yet.
const UNREAD: u8 = 0;
/// `SETTING`: on.
const ON: u8 = 1;
/// `SETTING`: off.
const OFF: u8 = 2;

/// The switch as it was when first asked.
static SETTING: AtomicU8 = AtomicU8::new(UNREAD);
/// Wrecks that were a loss.
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// Players who got up from a post of another ship because their own was lost.
static RISEN: AtomicU64 = AtomicU64::new(0);
/// Players whom X4 did not let get up: counted dead.
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// The setting in the switch's value; on, unless it is 0.
fn parse(length: u32, first: u8) -> u8 {
    if (length, first) == (1, b'0') { OFF } else { ON }
}

/// Whether it is on.
fn on() -> bool {
    let mut value = SETTING.load(Relaxed);
    if value == UNREAD {
        let mut text = [0u8; 4];
        value = parse(switches::setting(SWITCH, &mut text), text[0]);
        SETTING.store(value, Relaxed);
    }
    value == ON
}

/// `state` of a wreck. 2 is an object that is being built, which is nobody's loss.
const WRECK: u32 = 1;

/// X4's state of an object: 0 while it is in order. None when it can not be read.
fn state(object: Address) -> Option<u32> {
    if object.is_null() { None } else { object.offset(COMP_STATE_OFFSET as usize).read::<u32>() }
}

/// A ship that lives: neither a wreck nor on its way out.
fn is_sound(ship: Address) -> bool {
    state(ship) == Some(0) && ship.offset(component::LIFECYCLE).read::<u8>() == Some(0)
}

/// Slot k's player sits at a post of another ship than the own one, and that ship lives.
fn at_other_post(k: u32) -> bool {
    c_api::seated(k) != 0 && c_api::walking(k) == 0 && is_sound(c_api::aboard_ship(k))
}

/// The own ship of slot k (2 to 8) is a wreck while its player is on foot or at a post of another ship.
pub fn is_lost(k: u32, slot: *const PilotSlot) -> bool {
    let away = k >= 2
        && c_api::seated(k) != 0
        && !c_api::seat_ship(k).is_null()
        && (c_api::walking(k) != 0 || at_other_post(k));
    let lost = away
        && c_api::pilot_seen(slot) != 0
        && state(c_api::pilot_found(slot)) == Some(WRECK)
        && on();
    if lost {
        WRECKS.fetch_add(1, Relaxed);
    }
    lost
}

/// `c_api::lost_rise`: it failed, and the game stops.
const FAILED: i32 = 0;
/// `c_api::lost_rise`: X4 said no, and the player sits where he sat.
const NOT_ALLOWED: i32 = 2;

/// The own ship is lost: who sits at a post of another ship gets up. Whom X4 refuses it stays aboard, which the caller
/// takes for a death. False: it failed, and the game stops.
pub fn gets_up(k: u32) -> bool {
    if k < 2 || !at_other_post(k) || !on() {
        return true;
    }
    match c_api::lost_rise(k) {
        FAILED => return false,
        NOT_ALLOWED => {
            REFUSED.fetch_add(1, Relaxed);
            event(CText::of(c"refused"), k);
        }
        _ => {
            RISEN.fetch_add(1, Relaxed);
        }
    }
    true
}

/// The row's part.
pub fn status(row: &mut Row<'_>) {
    row.append_text(" wreck=").append_uint(u32::from(on()));
    row.append_text("/").append_u64(WRECKS.load(Relaxed)).append_text("/").append_u64(RISEN.load(Relaxed));
    row.append_text("/").append_u64(REFUSED.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_on_unless_the_switch_is_0() {
        assert_eq!(parse(0, 0), ON);
        assert_eq!(parse(1, b'1'), ON);
        assert_eq!(parse(1, b'0'), OFF);
    }

    #[test]
    fn a_wreck_is_no_sound_ship() {
        let mut ship = [0u8; 0x100];
        let at = |ship: &[u8; 0x100]| Address::new(ship.as_ptr() as usize);
        assert!(is_sound(at(&ship)));
        ship[COMP_STATE_OFFSET as usize] = 1;
        assert_eq!(state(at(&ship)), Some(WRECK));
        assert!(!is_sound(at(&ship)));
        ship[COMP_STATE_OFFSET as usize] = 0;
        ship[component::LIFECYCLE] = 1;
        assert!(!is_sound(at(&ship)));
        assert!(!is_sound(Address::NULL));
    }
}
