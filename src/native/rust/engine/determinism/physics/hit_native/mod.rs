//! Player ship hit claims. Clients suppress the native result for keyed slot hits, then the local owner
//! recasts against its display pose. Resolution uses only the shared simulation state.
//! See docs/native/history/hit_native.md.
pub(crate) mod access_read;
mod c_api;
mod cast_apply;
mod claims_apply;
mod claims_encode;
mod geometry_compute;
mod identities_find;
mod lua_export;
mod owner_read;
mod sites_install;
mod status_write;
mod types;
mod world_read;
mod x4_needs;
