//! What a talk may do that not every PC has. With dynamic sector loading a person walking on a station near one player
//! can exist on that player's PC alone. The talk with them runs there alone, so nothing in it may change what all PCs
//! share: money, crew, ships, orders, standing, inventory, missions. Hiring would be paid on one PC.
//! Not a list of what is forbidden: of X4's 1,400 choices only those named here pass, and the way out of the talk.
use super::types::{
    C_ANSWER, C_BACK, C_CANCEL, C_OFFER, C_RETURN, C_SELECT, C_SKIPLINE, C_START, C_UNSUSPEND, CODEC_NUMBER,
    CODEC_ONE, SECTION_MAX,
};

/// CancelConversation as an event: what goes out in place of a choice that may not be.
pub const CANCEL: [u8; 2] = [C_CANCEL, 0];

/// The sections that pass, each READ in X4's scripts: a goodbye, the two ends of a menu, the wheel's second page, and a
/// ship's or station's details on the map. Not asking for the way: it sets the player's guidance, a mission.
const HARMLESS: [&[u8]; 5] = [b"g_goodbye", b"g_cancel", b"g_finish", b"g_mainmore", b"gMain_mapObject"];

/// Whether this conversation event may go out in such a talk. `section` reads where the choice at a place leads.
pub fn verify_choice(
    data: &[u8],
    section: impl FnOnce(i32, &mut [u8; SECTION_MAX]) -> Option<usize>,
) -> bool {
    match data {
        // The next talk asks for itself; leaving, and passing over a spoken line.
        [C_START | C_ANSWER | C_OFFER | C_CANCEL | C_UNSUSPEND | C_BACK | C_RETURN | C_SKIPLINE, ..] => true,
        [C_SELECT, CODEC_ONE, CODEC_NUMBER, place @ ..] => {
            let Ok(place) = <[u8; 8]>::try_from(place) else {
                return false;
            };
            let mut name = [0; SECTION_MAX];
            section(x4::float::to_i32_c(f64::from_le_bytes(place)), &mut name)
                .and_then(|length| name.get(..length))
                .is_some_and(|name| HARMLESS.contains(&name))
        }
        // A menu's result, a talk begun from a menu, the fee.
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::super::types::{C_HIRE_MONEY, C_PROCEED, C_SUB};
    use super::*;

    /// The choice at place 3 of a wheel whose choice there leads to `name`.
    fn choose(name: Option<&[u8]>) -> bool {
        let mut data = [C_SELECT, CODEC_ONE, CODEC_NUMBER, 0, 0, 0, 0, 0, 0, 0, 0];
        data[3..].copy_from_slice(&3f64.to_le_bytes());
        verify_choice(&data, |place, out| {
            assert_eq!(place, 3);
            let name = name?;
            out.get_mut(..name.len())?.copy_from_slice(name);
            Some(name.len())
        })
    }

    /// Hiring, money, orders, missions and everything we do not know are refused, and what cannot be read.
    #[test]
    fn a_choice_that_changes_the_world_is_refused() {
        for name in [
            &b"g_worksomewhere"[..],
            b"g_hire",
            b"g_askforway_finish",
            b"g_inventorytransfer",
            b"g_fire",
            b"",
        ] {
            assert!(!choose(Some(name)), "{name:?}");
        }
        assert!(!choose(Some(b"g_goodbye2")) && !choose(None));
        for kind in [C_SUB, C_PROCEED, C_HIRE_MONEY, 200] {
            assert!(!verify_choice(&[kind, 0], |_, _| None));
        }
        assert!(!verify_choice(&[C_SELECT, 0], |_, _| None) && !verify_choice(&[], |_, _| None));
    }

    /// The talk can be left in every way, and looked around in.
    #[test]
    fn the_way_out_stays() {
        for name in HARMLESS {
            assert!(choose(Some(name)));
        }
        for kind in [C_START, C_CANCEL, C_UNSUSPEND, C_BACK, C_RETURN, C_SKIPLINE] {
            assert!(verify_choice(&[kind, 0], |_, _| None));
        }
        assert!(verify_choice(&CANCEL, |_, _| None));
    }
}
