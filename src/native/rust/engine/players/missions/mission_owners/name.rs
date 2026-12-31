//! What of a player's name the missions hold while a script hears an event (`pilot_death::in_name`).
use x4::{Address, Cell};

use super::state::STATE;
use super::{faction_apply, notices_resolve};

/// The event heard now is told: X4's own player picked something up.
static PICKED_UP: Cell<bool> = Cell::new(false);

/// The slot whose place event is being handed to the script at `cue`; 0: nobody's.
pub(crate) fn place_of(cue: Address) -> u32 {
    if !cue.is_null() && STATE.place_cue.get() == cue { STATE.place_slot.get() } else { 0 }
}

/// The slot whose company is the player's now; 0: X4's own.
pub(crate) fn company() -> u32 {
    STATE.faction_open.get()
}

/// The company of slot `k` becomes the player's; false: it was, or another is.
pub(crate) fn enter_company(k: u32) -> bool {
    faction_apply::faction_enter(k)
}

/// It no longer is.
pub(crate) fn leave_company(k: u32) {
    faction_apply::faction_leave(k);
}

/// X4's own player picked something up, and the event handed over now says so without naming anybody.
pub(crate) fn is_pick_up() -> bool {
    PICKED_UP.get() || notices_resolve::first_player_collection()
}

/// See `PICKED_UP`; what it was before.
pub(crate) fn set_pick_up(is: bool) -> bool {
    let before = PICKED_UP.get();
    PICKED_UP.set(is);
    before
}
