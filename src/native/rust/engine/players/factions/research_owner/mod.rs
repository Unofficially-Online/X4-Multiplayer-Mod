//! Research owner: research and blueprints belong to a faction (shared in coop, own in factions mode). X4 keeps one
//! library in its one player object; every slot has a player object with its own. A scope exchanges the right
//! library into X4's player; ten sites in a production module's update credit a slot's own module to that slot.
//! SIMULATION-AFFECTING: the libraries' exchange, the owner answers, the credited research and its events (saves).
//! History: docs/native/history/research_owner.md
mod c_api;
mod cancel_trace;
mod kinds_resolve;
mod libraries_apply;
mod lists_kept;
mod lists_read;
mod lua_export;
mod owner_resolve;
mod receipt_write;
mod research_arm;
mod sites_install;
mod sites_verify;
mod state;
mod status_write;
mod types;
mod uses_apply;

pub(crate) use libraries_apply::{Library, NO_LIBRARY, exchange_libraries, exchange_library_with, holder};
