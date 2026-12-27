//! Canonical order and account allocation across world loads.
//! SIMULATION-AFFECTING. Preserve live handles and rebuild empty entries in slot order at the original
//! world reset. The shared C hook owns the native lock, the arming flag and the two result rows.
mod banks_rebuild;
mod c_api;
mod lua_export;
pub(crate) mod x4_needs;
