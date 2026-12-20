//! The actions' table's size and the rows the rules name.

/// The wrapped actions (C: MDP_ACTIONS).
pub const ACTIONS: usize = 13;
/// show_notification's row (C: MDP_SHOW_NOTIFICATION).
pub const SHOW_NOTIFICATION: usize = 5;
/// open_menu's row (C: MDP_OPEN_MENU).
pub const OPEN_MENU: usize = 6;
/// The last help row: rows 0..=4 are help (C: MDP_HELP_LAST).
pub const HELP_LAST: usize = 4;
/// The screen fade preceding a full-screen story scene.
pub const FADE: usize = 9;
/// script_rng's SCRIPT_RNG_MD: an MD frame's kind.
pub const FRAME_KIND_MD: u32 = 2;
/// The player slots (pilot_slots' PILOT_SLOTS).
pub const PLAYER_SLOTS: u32 = 8;
