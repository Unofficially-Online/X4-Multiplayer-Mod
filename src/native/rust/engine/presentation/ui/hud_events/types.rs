//! The HUD events the module raises and their names as X4's UI knows them.
use core::ffi::CStr;

/// weaponGroupChanged.
pub const WEAPONS: i32 = 1;
/// teleportSucceeded.
pub const SHIP: i32 = 2;
/// playerActivityChanged.
pub const ACTIVITY: i32 = 3;
/// flightControlStarted.
pub const FLIGHT_STARTED: i32 = 4;
/// flightControlStopped.
pub const FLIGHT_STOPPED: i32 = 5;
/// The radar taken away and made anew, for the ship the player sits in (enableRadar, off and on).
pub const RADAR: i32 = 6;
/// One past the last kind (C: HUDEV_KINDS).
pub const KINDS: usize = 7;

/// X4's event names by kind (kind 0 has none).
pub const NAMES: [&CStr; KINDS] = [
    c"",
    c"weaponGroupChanged",
    c"teleportSucceeded",
    c"playerActivityChanged",
    c"flightControlStarted",
    c"flightControlStopped",
    c"enableRadar",
];

/// The mission hint event's size in bytes (C: HUDEV_HINT_SIZE).
pub const HINT_BYTES: usize = 0x20;
/// The alignment X4's allocator is asked for.
pub const HINT_ALIGNMENT: u32 = 16;
/// Where the hint event holds the mission's ID (C: HUDEV_HINT_MISSION).
pub const HINT_MISSION: usize = 0x18;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_names_match_x4_ui_events() {
        assert_eq!(WEAPONS, 1);
        assert_eq!(SHIP, 2);
        assert_eq!(ACTIVITY, 3);
        assert_eq!(FLIGHT_STARTED, 4);
        assert_eq!(FLIGHT_STOPPED, 5);
        assert_eq!(RADAR, 6);
        assert_eq!(KINDS, 7);
        assert_eq!(NAMES.len(), KINDS);
        assert_eq!(NAMES[0], c"");
        assert_eq!(NAMES[WEAPONS as usize], c"weaponGroupChanged");
        assert_eq!(NAMES[SHIP as usize], c"teleportSucceeded");
        assert_eq!(NAMES[ACTIVITY as usize], c"playerActivityChanged");
        assert_eq!(NAMES[FLIGHT_STARTED as usize], c"flightControlStarted");
        assert_eq!(NAMES[FLIGHT_STOPPED as usize], c"flightControlStopped");
        assert_eq!(NAMES[RADAR as usize], c"enableRadar");
    }
}
