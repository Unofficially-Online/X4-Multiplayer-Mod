//! A SECTOR A PLAYER COMES INTO GOES AT ITS FULL PACE FROM THE NEXT STEP ON. A sector without a player moves in every fourth
//! step only, and its scripts wake up to 16 steps later (`oos_stride`). Which sectors have a player goes there by where each
//! player's own PC says they are (`pilot_places`): with sector loading alone the PCs have that ship at different places, and
//! all of them must leave out the same steps. But that word comes some 21 to 29 steps behind a gate.
//! MEASURED (26 gates in six games of 0523 to 0531, both logs alike): the Move of the player who jumped was left out 16 to 22
//! times behind each gate; where a row of the log lay in the middle of it (eleven times) three out of four steps since the jump
//! were missing, within one. With sharing and loading off (gate24q-apoff) one step. READING: it is the whole sector's Move, so
//! for most of a second everything around that player goes on in every fourth step only: the ships' steering, the turrets,
//! the player's own guns.
//!
//! With the sharing all PCs have a player's ship in the same sector where that is everybody's: it comes there by everybody's own
//! step or by a record, and leaves it by everybody's own step. So X4's own answer (`is_player_sector_rid`) counts there beside
//! the told one. In a sector that one PC works out it is that PC's own business how fast it goes; one that flies on every PC
//! (`flies`) goes by the told place as before.
//!
//! `sown_mv_kept`, Moves of everybody's sectors that go on by this, is the same on every PC and above 0 behind a gate.
//! Not covered: loading without sharing; the sector the player has left keeps its full pace until the word comes.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::events::count;
use super::{Decides, decides, flies, requested};
use crate::determinism::attention::view_points;

/// `sown_mv_kept`
static KEPT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.store(0, Relaxed);
}

/// X4's answer in which sector a player's ship lies is alike on all PCs that work a sector out, which `who` does, and which
/// `flies` or not.
pub(super) fn is_alike(who: Decides, flies: bool) -> bool {
    who == Decides::Everyone || who == Decides::Here && !flies
}

/// A player's ship lies in the sector `key` with the runtime ID `runtime`, as all PCs that work it out have it in this step.
pub(crate) fn has_player(key: u64, runtime: u64) -> bool {
    if key == 0 || !requested() || !view_points::is_player_sector_rid(runtime) {
        return false;
    }
    let who = decides(key);
    is_alike(who, who != Decides::Everyone && flies::is_so(key))
}

/// The Move of that sector would be left out in this step: whether it goes on, for a player has come there.
pub(crate) fn moves(key: u64, runtime: u64) -> bool {
    let goes_on = has_player(key, runtime);
    if goes_on && decides(key) == Decides::Everyone {
        count(&KEPT);
    }
    goes_on
}

/// The part of the newest row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_mv_kept", KEPT.load(Relaxed));
}
