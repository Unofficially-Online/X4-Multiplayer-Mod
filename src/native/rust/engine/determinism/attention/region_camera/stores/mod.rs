//! Region camera's field_stores part (C's region_camera/stores.h and store_passes.h): which store (X4's own, one
//! per further view point), the region pass's one registration as a reader of the component view caches and its
//! yield to writers, the table of cells with content the passes consult (the first store in slot order owns a
//! cell), and the stores' passes: X4's pass then each view point's, the stubs of X4's generation, exclusion,
//! record return and removed fields, the time the new records turn since, the relist into X4's active list and the stop. The levels' walk
//! is in field_stores_find. Mixed builds still expose RC_FS_LEVELS to the C quiet_cells pass.
pub mod active_lists_write;
pub mod cell_generations_filter;
pub mod field_stores_find;
pub mod record_returns_resolve;
pub mod record_times_apply;
pub mod region_readers_apply;
pub mod store_calls_apply;
pub mod store_cells_count;
pub mod store_passes_apply;
