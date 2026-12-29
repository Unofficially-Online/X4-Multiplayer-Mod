//! The charge's build-up sound. X4 starts it in its own charge start, which ours stands in for, so until 28
//! Dec nobody in a session heard one and a player could not tell by ear when to let go. The sound is looked
//! up on every client alike, as X4's send does for each slot; it is heard by the player who charges, on that
//! player's PC alone. X4 ends it itself at the send and when its own code leaves the mode.
use x4::data::player;
use x4::{Address, image};

use super::c_api;
use super::state::STATE;
use super::types::{CHARGE_SOUND_OFFSET, DEFAULT_SCANNER_OFFSET};

/// The sound of the scanner aboard the ship this player flies (X4's charge start, the same four steps).
fn sound_of(player_object: Address) -> Option<Address> {
    let ship = flown_ship(player_object)?;
    let scanner = c_api::ship_scanner(ship);
    let mut scanner_macro = if scanner.is_null() { scanner } else { c_api::equipment_macro(scanner) };
    if scanner_macro.is_null() {
        let holder = image::address_in(c_api::base(), player::global::LRS_DEFAULTS.rva).read::<Address>()?;
        if holder.is_null() {
            return None;
        }
        scanner_macro = holder.offset(DEFAULT_SCANNER_OFFSET);
    }
    let defaults = c_api::scanner_defaults(scanner_macro);
    if defaults.is_null() { None } else { Some(defaults.offset(CHARGE_SOUND_OFFSET)) }
}

/// The first object the player controls (X4's can test holds it to be the ship they sit in).
fn flown_ship(player_object: Address) -> Option<Address> {
    let mut at = player_object.offset(player::CONTROLLED_OBJECTS).read::<Address>()?;
    let end = player_object.offset(player::CONTROLLED_OBJECTS_END).read::<Address>()?;
    while at.value() < end.value() {
        let object = at.read::<Address>()?;
        if !object.is_null() {
            return Some(object);
        }
        at = at.offset(8);
    }
    None
}

/// Slot `k`'s charge began: its sound, here when this is that player's PC.
pub fn begin(k: u32, player_object: Address) {
    if !c_api::sound_set() {
        return;
    }
    let Some(sound) = sound_of(player_object) else {
        STATE.sound_none.set(STATE.sound_none.get() + 1);
        return;
    };
    if k != c_api::own_slot() {
        return;
    }
    c_api::sound_start(player_object, sound);
    STATE.sound_starts.set(STATE.sound_starts.get() + 1);
    if voice(player_object) != 0 {
        STATE.sound_voices.set(STATE.sound_voices.get() + 1);
    }
}

/// Slot `k`'s charge ended without a send: its sound too.
pub fn end(k: u32, player_object: Address) {
    if c_api::sound_set() && k == c_api::own_slot() && voice(player_object) != 0 {
        c_api::sound_stop(player_object);
        STATE.sound_stops.set(STATE.sound_stops.get() + 1);
    }
}

/// The voice that plays for this player's charge (0: none).
pub fn voice(player_object: Address) -> u32 {
    player_object.offset(player::LRS_CHARGE_VOICE).load_plain::<u32>()
}
