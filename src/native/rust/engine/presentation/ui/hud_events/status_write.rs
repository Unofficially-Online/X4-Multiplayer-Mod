//! The HUD_MISSION row: the events raised, the missions posted, the refusals.
use x4::Row;

use super::state::STATE;
use super::types::{RADAR, SHIP, WEAPONS};

/// weapons= ship= radar= mission=<posts>:<id hex> refused= why= (C: hudev_status).
pub fn status(row: &mut Row) {
    row.u64("weapons", STATE.raised.at(WEAPONS as usize));
    row.u64("ship", STATE.raised.at(SHIP as usize));
    row.u64("radar", STATE.raised.at(RADAR as usize));
    row.key("mission");
    row.append_u64(STATE.missions.get());
    row.append_text(":");
    row.append_hex_u64(STATE.mission_shown.get());
    row.u64("refused", STATE.refused.get());
    row.ctext("why", STATE.why.get());
}
