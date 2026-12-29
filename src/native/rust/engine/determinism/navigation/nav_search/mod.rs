//! Nav search: X4's nav graph search stops after a count of its own steps, not after wall-clock time, so whether
//! a search finds a path no longer depends on how fast the PC runs it. The loop's two clock reads come to us
//! (budget = limit x rate steps); 'observe' keeps X4's clock and counts; a watch writes one NAV_SEARCH row per
//! search. The page, the sites, the original-byte view, the pins and the switches are a kept C part (c_kept*.h).
//! C: determinism/navigation/nav_search.h; card RESHAPE/inventory/port/cards/determinism-nav_search.md.
mod c_api;
mod lua_export;
mod rows_write;
mod search_arm;
mod search_count;
mod state;
mod status_write;
mod types;
mod watch_run;

pub(crate) use search_count::counts;
