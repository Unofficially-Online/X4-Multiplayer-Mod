//! The REGION_CAMERA row, including the two optional tails that only run while the row still fits.
mod details_write;
mod fields_write;
mod snapshot_read;

use x4::Row;

use super::c_api;
use super::types::VIEW_MODE;
use snapshot_read::Snapshot;

pub use snapshot_read::read;

/// Write the captured subrows and the live counters in the same order as rc_status.
pub fn write(row: &mut Row<'_>, snapshot: &Snapshot) -> i32 {
    row.text("mode", if c_api::mode() == VIEW_MODE { "view" } else { "off" });
    row.int("installed", c_api::installed());
    fields_write::frame(row);
    super::sites::pins_check::fail_status(row);
    row.chars("groups", &snapshot.groups);
    row.chars("patched", &snapshot.patched);
    fields_write::calls(row, snapshot.attempts, snapshot.culls);
    row.chars("site_picks", &snapshot.picks);
    fields_write::shape(row);
    fields_write::probes(row, snapshot.walk);
    fields_write::highways(row);
    row.chars("view_scenes", &snapshot.scenes);
    row.chars("field_fill", &snapshot.fill);
    row.chars("traffic_rows", &snapshot.traffic);
    row.chars("traffic_pass", &snapshot.pass);
    row.uint("stop", c_api::stop_reason());
    if row.fits() {
        details_write::effects(row);
    }
    if row.fits() {
        super::load_traffic::status(row);
    }
    if row.fits() {
        details_write::simulation(row);
    }
    row.end()
}
