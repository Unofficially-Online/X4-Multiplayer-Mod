//! Map specs: a client's map and radar ask the simulation for no view-cache refresh of their own. X4 republishes
//! the poses a map shows and the simulation reads them, so the map's cache requests from a client-local scope are
//! refused (map_fresh refreshes on every client). The entry's install stays C (presentation/ui/map_specs/
//! c_kept.h). History: docs/native/history/map_specs.md.
mod c_api;
mod hook_restore;
pub mod lives;
mod lua_export;
mod spec_filter;
mod state;
mod status_write;
mod types;
