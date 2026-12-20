//! Loadout order: what a station wants to restock does not depend on where its macros sit in the heap. X4's
//! GetWantedSupplyOrders and its helpers order by macro address (who gets an allowance's rest, the wanted list);
//! 'canonical' (the default) puts the maps and lists in macro ID order, 'observe' only rows. A failure stops the
//! session (stop 172). Kept C: c_kept.h + c_kept_arm.h (the stubs and detours as machine code on a near page, their
//! unwind entries, pins, swaps, arming, ownership, restore), c_shared.h (the tests' thread-local).
//! History: docs/native/history/loadout_order.md
pub mod c_api;
mod calls_apply;
mod lua_export;
mod maps_apply;
mod maps_read;
mod names_read;
mod order_compute;
mod rests_apply;
mod rows_write;
mod state;
mod types;
mod upgrade_groups;
mod vectors_apply;
mod window_set;

pub use state::STATE;
