//! A CHANGE OF ONE PLAYER'S VIEW IS THAT PLAYER'S ALONE (row 610). When a view point comes, goes or changes its zone, the latch works
//! out anew how near all players are to what they are in and beside (`view_points/viewpoints_latch`): at once, ahead of X4's own
//! look, and round every player, not only the one it was about. That was right while every PC had the same views. By the rule
//! `near` a view may count on its player's PC alone (`near::views`): when it ceases to count, or begins to, the others see a
//! view go or come, and that player's own PC sees none; when such a player flies into another zone, only their own PC sees it. So
//! some PCs worked out the surroundings of a THIRD player anew and others did not, and what was about to change its level there,
//! in a sector all PCs work out, did so one step earlier on them: a zone above level 5 asks by itself in every step, so one step it is.
//! MEASURED (the public server, three places, build 0.29.9.3, 3,122): the server's view ceased to count on the two players' PCs in
//! 3,121. A zone with 138 small ships in it beside one of them fell from level 7 to 6 there by this refresh in 3,121, and on the
//! server by X4's own look in 3,122. X4's script of the people in them heard it, and took 414 shared numbers one step earlier on two
//! PCs. It takes a third player and a level that is due to change in that very step: a game of two cannot have it, and none of
//! ours with three was seen to.
//!
//! So by the rule `near` a view point is known again by its player's slot, no longer by its place in the list, which the others
//! move up in when one goes; and only the views that came, went or changed their zone are worked out anew, each on the PCs where
//! it counts. What changes near a view that counts everywhere, all PCs see in the same step. Behind the hold at a session's
//! begin (`refresh_hold`) all are, as before.
//! NOT COVERED: the zones beside one that somebody comes into are asked for their level as well, and behind a gate that may be a
//! zone all PCs work out. Where the player's own sector has an owner the others see them come there some steps later.
//! `sown_va_kept`, in `PERF_NEXT`, each PC's own: so many times the surroundings of a player were left alone as another one's view
//! changed; above 0 says that this stands and was needed. `X4MP_VIEWS_APART=0`, the same on every PC: as before, for the red twin.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, net};

/// The switch: on, if it does not say 0.
const SWITCH: &CStr = c"X4MP_VIEWS_APART";

/// See `SWITCH`.
static ON: AtomicBool = AtomicBool::new(true);
/// Views left alone.
static KEPT: AtomicU64 = AtomicU64::new(0);

/// A session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    ON.store(text.get(..length) != Some(b"0"), Relaxed);
    KEPT.store(0, Relaxed);
}

/// Each view is worked out for itself: the PCs share the sectors out by the rule `near`.
pub(crate) fn is_so() -> bool {
    ON.load(Relaxed) && super::is_near()
}

/// The views at the places `all` were left alone, bit place.
pub(crate) fn kept(all: u32) {
    KEPT.fetch_add(all.count_ones().into(), Relaxed);
}

/// Where the view of the player in `slot` stands among the `count` first of `slots`, the views of the last latch.
pub(crate) fn place_of(slots: &[u8], count: usize, slot: u8) -> Option<usize> {
    slots.iter().take(count).position(|&own| own == slot)
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_va_kept", KEPT.load(Relaxed));
}
