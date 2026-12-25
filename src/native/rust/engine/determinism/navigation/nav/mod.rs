//! Navigation upkeep: X4's per-frame navigation update of a ship, keyed so it draws the same on every PC.
//! X4 spreads the refresh of a ship's flight parameters over random deadlines that depend on distance. A fixture
//! ship draws from a stream keyed by tick, ship and call; the thread's own word is put back after. Other ships are
//! keyed by actor_all. Each fixture ship's first refresh is due at once, the same on every PC.
//! On in every session: native_gate_nav_rng, native_gate_nav_initial_refresh (NAV rows: native_gate_nav_diag).
//! History: docs/native/history/nav.md
mod actor_find;
pub mod c_api;
mod entry_install;
mod entry_restore;
mod lua_export;
mod state;
mod types;
mod update_apply;

pub use state::STATE;
pub(crate) use update_apply::move_apply as upkeep_now;

/// X4's Move of every ship goes through `move_apply`.
pub(crate) fn wraps() -> bool {
    STATE.installed.get() != 0
}
