//! Which input ids of the stock record are slot 1's walking input, and which handlers their replay may reach.
use x4::Address;
use x4::data::input;

use super::c_api;
use super::state::STATE;
use super::types::{ReplayId, kind};

/// Which of this module's ids `id` of record kind `kind_of` is (pfoot_id).
pub fn id(kind_of: u32, id: i32) -> ReplayId {
    if kind_of == kind::STATE {
        let walk = (id >= input::proposed::STATE_FP_MOVE_FORWARD as i32
            && id <= input::proposed::STATE_FP_JUMP as i32)
            || id == input::proposed::STATE_FP_RUN_FORWARD as i32;
        if walk {
            return ReplayId::WALK;
        }
        if id == input::proposed::STATE_FP_INTERACTION_MENU_MOUSECLICK as i32 {
            return if c_api::uics_hooks_wanted() != 0 { ReplayId::NONE } else { ReplayId::REFUSE };
        }
    }
    if kind_of == kind::RANGE {
        if id >= input::proposed::RANGE_FP_YAW as i32 && id <= input::proposed::RANGE_FP_STRAFE as i32 {
            return ReplayId::WALK;
        }
        if id == input::proposed::RANGE_MOUSELOOK_YAW as i32
            || id == input::proposed::RANGE_MOUSELOOK_PITCH as i32
        {
            return ReplayId::SPLIT;
        }
    }
    if kind_of == kind::ACTION
        && (id == input::proposed::ACTION_FP_RUN as i32 || id == input::proposed::ACTION_GET_UP as i32)
    {
        return ReplayId::WALK;
    }
    ReplayId::NONE
}

/// Mouse look is slot 1's walking input while this client's FIRST_PERSON context is on or slot 1 walks
/// (pfoot_split_now).
pub fn split_now() -> bool {
    STATE.on.is_set() || STATE.local_fp.get() == 1
}

/// A handler a replayed walking id may reach, beside pilot_stock's own (pfoot_handler_ok).
pub fn handler_ok(kind_of: u32, id_of: i32, handler: Address) -> bool {
    if !STATE.armed.is_set() || handler.is_null() || id(kind_of, id_of) == ReplayId::NONE {
        return false;
    }
    c_api::HANDLERS.iter().any(|&i| handler == c_api::handler(i))
}

/// The replay of a mouse look range runs the walking range handler only; the camera's is presentation
/// (pfoot_replay_skips).
pub fn replay_skips(kind_of: u32, id_of: i32, handler: Address) -> bool {
    STATE.armed.is_set()
        && id(kind_of, id_of) == ReplayId::SPLIT
        && handler != c_api::handler(c_api::RANGE_HANDLER)
}

#[cfg(test)]
mod tests {
    use x4::data::input;

    use super::{id, split_now};
    use crate::players::on_foot::pilot_foot::state::STATE;
    use crate::players::on_foot::pilot_foot::types::{ReplayId, kind};

    /// Regression for a live report: mouselook ranges always classify as SPLIT (so pstk_dispatch_split
    /// strips the walking bank handler locally even when split_now() is false while a menu is open).
    #[test]
    fn mouselook_ranges_split_even_with_first_person_off() {
        let was_on = STATE.on.is_set();
        let was_local = STATE.local_fp.get();
        STATE.on.set(false);
        STATE.local_fp.set(0);

        assert_eq!(id(kind::RANGE, input::proposed::RANGE_MOUSELOOK_YAW as i32), ReplayId::SPLIT);
        assert_eq!(id(kind::RANGE, input::proposed::RANGE_MOUSELOOK_PITCH as i32), ReplayId::SPLIT);
        assert!(!split_now());

        STATE.on.set(was_on);
        STATE.local_fp.set(was_local);
    }
}
