//! `X4MP_SCAN_FAR` (unset: on; 0: as before, for a test): a long range scan is not heard in another sector.
//!
//! X4 plays the wave of a scan without a place (`is3d="0"`), at the same loudness everywhere, and gives the pings of what
//! it found a loudness that does not fall off within 60 km. In X4 there is one player, who scans himself. Here every PC
//! runs every player's scan, so each player heard the scans of all, wherever they were (seen in games of 30 Dec, both ways
//! round). Now a PC plays them only while its own player is in the sector of the sound; beside the one who scans he hears
//! them as before. The rings stay. Only this PC's sound: no byte of the simulation and no random number is asked.
//! In the `LOCAL_AUDIO` row `scan_far=<the switch>/<answers that kept such a voice silent>`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

use x4::data::{msvc_string, sound_definition, sound_instance};
use x4::{Address, Row};

use crate::perf::switches;

/// The switch: 0 off.
const SWITCH: &CStr = c"X4MP_SCAN_FAR";
/// `SETTING`: not read yet.
const UNREAD: u8 = 0;
/// `SETTING`: on.
const ON: u8 = 1;
/// `SETTING`: off.
const OFF: u8 = 2;
/// How the names of a scan's sounds begin in X4's library: the wave and every kind of find.
const PREFIX: [u8; 12] = *b"scfx_result_";
/// A name of up to this length is kept inside the string object, a longer one behind a pointer. Every name with the prefix
/// is longer.
const INLINE: u64 = 15;
/// No name in X4's library is longer: a length above it is no string.
const LONGEST: u64 = 255;
/// The name's string object in a sound definition.
const NAME: usize = sound_definition::proposed::NAME_SIZE - msvc_string::proposed::LENGTH as usize;

/// The switch as it was when first asked.
static SETTING: AtomicU8 = AtomicU8::new(UNREAD);
/// Answers that kept a voice of a scan silent, because the player is in another sector.
static SILENT: AtomicU64 = AtomicU64::new(0);

/// The setting in the switch's value; on, unless it is 0.
fn parse(length: u32, first: u8) -> u8 {
    if (length, first) == (1, b'0') { OFF } else { ON }
}

/// Whether it is on.
pub(super) fn on() -> bool {
    let mut value = SETTING.load(Relaxed);
    if value == UNREAD {
        let mut text = [0u8; 4];
        value = parse(switches::setting(SWITCH, &mut text), text[0]);
        SETTING.store(value, Relaxed);
    }
    value == ON
}

/// Whether `definition` is a sound of a long range scan, by its name.
fn is_scan(definition: Address) -> bool {
    if definition.is_null() {
        return false;
    }
    let long = definition.offset(sound_definition::proposed::NAME_SIZE).read::<u64>();
    if !long.is_some_and(|size| size > INLINE && size <= LONGEST) {
        return false;
    }
    let text = definition.offset(NAME).read::<Address>().filter(|text| !text.is_null());
    text.and_then(|text| text.read::<[u8; PREFIX.len()]>()) == Some(PREFIX)
}

/// Whether `voice` plays a sound of a long range scan.
pub(super) fn plays_scan(voice: Address) -> bool {
    voice.offset(sound_instance::DEFINITION).read::<Address>().is_some_and(is_scan)
}

/// One such voice was kept silent.
pub(super) fn kept_silent() {
    SILENT.fetch_add(1, Relaxed);
}

/// A new session counts from 0.
pub(super) fn reset() {
    SILENT.store(0, Relaxed);
}

/// The row's part.
pub(super) fn status(row: &mut Row<'_>) {
    row.key("scan_far");
    row.append_uint(u32::from(on()));
    row.append_text("/");
    row.append_u64(SILENT.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sound definition whose name is `name`, as X4 keeps a long one: a pointer to the text and its length.
    fn is_scan_named(name: &'static [u8]) -> bool {
        let mut definition = [0u64; 0x40];
        definition[NAME / 8] = name.as_ptr() as u64;
        definition[sound_definition::proposed::NAME_SIZE / 8] = name.len() as u64;
        is_scan(Address::new(definition.as_ptr() as usize))
    }

    #[test]
    fn it_is_on_unless_the_switch_is_0() {
        assert_eq!(parse(0, 0), ON);
        assert_eq!(parse(1, b'1'), ON);
        assert_eq!(parse(1, b'0'), OFF);
    }

    #[test]
    fn a_scan_is_known_by_the_name_of_its_sound() {
        assert!(is_scan_named(b"scfx_result_wave_01"));
        assert!(is_scan_named(b"scfx_result_bad_01"));
        assert!(is_scan_named(b"scfx_result_special_01"));
        assert!(!is_scan_named(b"longrangescan_charge"));
        assert!(!is_scan_named(b"ui_hud_soft_scan_pos_core"));
        assert!(!is_scan_named(b"scfx_result"));
        assert!(!is_scan(Address::NULL));
    }
}
