//! Traffic rows and the region camera's traffic pass. Zone movement runs the pass for each view in
//! its sector. The pass uses simulation transforms, while observe mode leaves placement to the renderer.
//! At a join, the saved networks tell the joining client which traffic objects to switch on.
//! History in docs/native/history/traffic_rows.md.
mod c_api;
mod calls_filter;
mod lanes_log;
mod networks_read;
mod notes_decode;
mod notes_encode;
mod notes_set;
mod queues_log;
mod restarts_apply;
mod state;
mod status_write;
mod targets_settle;
mod transforms_compute;
mod types;
mod views_apply;
mod watch_log;
mod x4_needs;

use x4::Address;

/// Every traffic object of a zone's network, in the network's order.
pub(crate) fn each_object(network: Address, mut see: impl FnMut(Address)) {
    networks_read::walk(network, networks_read::LIMIT as u32, |_, object| see(object));
}
