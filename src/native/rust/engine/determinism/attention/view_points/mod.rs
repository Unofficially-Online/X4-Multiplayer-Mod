//! View points: X4's attention levels computed from every player's ship, the same on every PC. X4 simulates an
//! object in more detail the nearer it is to the local player, so each PC would simulate a different world; here an
//! object's level is the highest X4 gives it from any view point (each player's ship, latched every step).
//! On in every session: native_gate_view_points = 'players' ('observe' computes both, keeps X4's own).
//! Start reading at attention_compute.rs. Limits: 8 view points, 16 phantom players.
//! History: docs/native/history/view_points.md
mod attention_compute;
pub mod c_api;
mod chains_refresh;
mod changes_log;
mod kept_end;
mod lua_export;
mod neighbours;
mod objects_filter;
mod patches_install;
mod phantoms_arm;
mod state;
mod status_write;
mod types;
mod viewpoints_latch;

pub(crate) use chains_refresh::{level_recompute, level_worked_out, sector_find, zone_find};
pub(crate) use types::POINTS_MAX as PLAYERS_MAX;
pub(crate) use viewpoints_latch::{
    is_player_sector_key, is_player_sector_rid, left_out, local_slot_now, other_player_in, player_sectors,
    player_ship, player_ship_addr, player_ship_addr_by_rid, player_slot_by_rid, slot_index_find, slots_in,
};
