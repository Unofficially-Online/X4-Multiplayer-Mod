//! A ship's navigation snapshot read once (C: world_nav_take) and read twice until both agree (world_nav_capture).
use x4::c::Reader;
use x4::data::navigation_controller;
use x4::{Address, CText, Cell};

use super::links_read::{links_read, read_field};
use super::references_resolve::references_resolve;
use super::types::{Links, NAV_REFRESH_BYTES, PendingState, Resolver, Snapshot};
use crate::perf::v3_register;

/// Where the refreshed bank (the cursor) sits in `nav`: its distance from the refresh time.
pub const NAV_CURSOR_AT: usize =
    navigation_controller::REFRESHED_BANK - navigation_controller::proposed::REFRESH_TIME;

/// The refreshed bank the controller last refreshed from (0, 1, or the "none yet" value).
pub fn cursor(snapshot: &Snapshot) -> u32 {
    let mut bytes = [0; 4];
    bytes.copy_from_slice(&snapshot.nav[NAV_CURSOR_AT..NAV_CURSOR_AT + 4]);
    u32::from_le_bytes(bytes)
}

/// Read the ship's links, the controller's blocks, the agent's banks and pending entries, then the links again;
/// true when everything read and the links did not change. `why` names the first check that failed.
pub fn snapshot_take(
    reader: Reader,
    image_base: Address,
    object: Address,
    controller: Address,
    runtime: u64,
    snapshot: &mut Snapshot,
    why: &Cell<CText>,
) -> bool {
    *snapshot = Snapshot::ZERO;
    if !links_read(reader, image_base, object, controller, runtime, &mut snapshot.links, why) {
        return false;
    }
    why.set(CText::of(c"nav_tuple_incomplete"));
    let (refresh, params) = snapshot.nav.split_at_mut(NAV_REFRESH_BYTES);
    if !reader.read_into(controller.offset(navigation_controller::proposed::REFRESH_TIME), refresh)
        || !reader.read_into(controller.offset(navigation_controller::PARAMS_DUE), params)
        || !reader.read_into(snapshot.links.slots, snapshot.banks.as_flattened_mut())
        || !read_field(reader, snapshot.links.pending, &mut snapshot.pending)
    {
        return false;
    }
    let mut end = Links::ZERO;
    if !links_read(reader, image_base, object, controller, runtime, &mut end, why) {
        return false;
    }
    why.set(CText::of(c"nav_links_changed"));
    if snapshot.links != end {
        return false;
    }
    stamp_current(snapshot);
    true
}

/// A far ship that nobody visited in the last step (X4MP_V3_REGISTER) carries the stamp of an earlier one, or that of
/// a look from one PC's own view. The snapshot has the stamp its visit would have left: the same on every PC.
fn stamp_current(snapshot: &mut Snapshot) {
    let (time, bank) = snapshot.nav[..NAV_REFRESH_BYTES].split_at_mut(NAV_CURSOR_AT);
    let mut stamped = [0; NAV_CURSOR_AT];
    stamped.copy_from_slice(time);
    if let Some((now, read)) = v3_register::stamp_of(snapshot.links.agent, f64::from_le_bytes(stamped)) {
        time.copy_from_slice(&now.to_le_bytes());
        bank.copy_from_slice(&read.to_le_bytes());
    }
}

/// Take the snapshot twice, resolving its references each time; true when both agree, the cursor is valid and
/// no pending entry is unknown. `why` names the first check that failed.
#[allow(clippy::too_many_arguments)]
pub fn snapshot_capture(
    reader: Reader,
    resolver: Resolver,
    image_base: Address,
    object: Address,
    controller: Address,
    runtime: u64,
    snapshot: &mut Snapshot,
    why: &Cell<CText>,
) -> bool {
    let mut end = Snapshot::ZERO;
    if !snapshot_take(reader, image_base, object, controller, runtime, snapshot, why) {
        return false;
    }
    references_resolve(snapshot, resolver);
    if !snapshot_take(reader, image_base, object, controller, runtime, &mut end, why) {
        return false;
    }
    references_resolve(&mut end, resolver);
    why.set(CText::of(c"nav_tuple_changed"));
    if *snapshot != end {
        return false;
    }
    let cursor = cursor(snapshot);
    why.set(CText::of(c"nav_cursor_invalid"));
    if cursor > navigation_controller::proposed::REFRESHED_BANK_NONE {
        return false;
    }
    why.set(CText::of(c"nav_pending_reference_unknown"));
    let unknown = PendingState::UNKNOWN.value() as u8;
    if snapshot.states[0] == unknown || snapshot.states[1] == unknown {
        return false;
    }
    why.set(CText::of(c"nav_complete"));
    true
}
