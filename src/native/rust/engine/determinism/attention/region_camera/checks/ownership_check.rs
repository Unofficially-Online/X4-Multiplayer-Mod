//! Verify the installed sites and cameras, with each group's own stop reason where applicable.
use x4::CText;

use super::super::c_api;
use super::super::policy_thunks_write::site_ours;
use super::super::slots_locate::{k_manager_camera, manager_camera, manager2_camera};
use super::super::types::{CALLS, JUMPS, stop};
use super::super::types::{CAMERA_SIZE, CAMERAS, CAMERAS2, SITES, STANDINS, row_group};

/// Verify all completed calls and jumps or just those in a single group.
fn targets_owned(group: Option<u32>) -> bool {
    for i in 0..CALLS {
        if group.is_none_or(|g| c_api::call_group(i) == g)
            && c_api::call_done(i) != 0
            && c_api::call_state(i) != 1
        {
            return false;
        }
    }
    for i in 0..JUMPS {
        if group.is_none_or(|g| c_api::jump_group(i) == g)
            && c_api::jump_done(i) != 0
            && c_api::jump_state(i) != 1
        {
            return false;
        }
    }
    true
}

/// Each extra manager can name either of its camera buffers or neither.
fn extra_owned(k: u32) -> bool {
    let camera = k_manager_camera(k).load_plain::<usize>();
    camera == 0
        || camera == c_api::page().offset(c_api::k_cameras(k) as usize).value()
        || camera == c_api::page().offset(c_api::k_cameras(k) as usize + CAMERA_SIZE).value()
}

/// One of the first two managers, checked after the additional managers.
fn in_pair(camera: usize, offset: usize) -> bool {
    camera == 0
        || camera == c_api::page().offset(offset).value()
        || camera == c_api::page().offset(offset + CAMERA_SIZE).value()
}

/// Each manager holds one of its own cameras or none.
fn cameras_owned() -> bool {
    let first = manager_camera().load_plain();
    let second = manager2_camera().load_plain();
    (2..STANDINS as u32).all(extra_owned) && in_pair(first, CAMERAS) && in_pair(second, CAMERAS2)
}

/// The terms of `owned` that are state, not code: our page's pointers and whose camera each manager holds.
pub fn state_owned() -> bool {
    c_api::patched() == 0 || (c_api::page_slots_ok() != 0 && cameras_owned())
}

/// Check the sites, call and jump targets, pages, scenes and the managers in gate order.
pub fn owned() -> bool {
    if c_api::patched() == 0 {
        return true;
    }
    for i in 0..SITES as u32 {
        if c_api::site_done(i) != 0 && c_api::site_state(i) != site_ours(i) {
            return false;
        }
    }
    if !targets_owned(None)
        || c_api::page_slots_ok() == 0
        || c_api::stubs_owned() == 0
        || c_api::scenes_owned() == 0
    {
        return false;
    }
    cameras_owned()
}

/// Check the calls and jumps for one group even if the global patched flag is clear.
pub fn group_owned(group: u32) -> bool {
    targets_owned(Some(group))
}

/// Map a failed group to its dedicated stop reason or the general camera stop.
pub fn group_stop(group: u32) -> u32 {
    match group {
        row_group::MINING => stop::MINING,
        row_group::XS => stop::XS,
        row_group::PROBE => stop::PROBE,
        row_group::HIGHWAY_ROWS => stop::HIGHWAY_ROWS,
        _ => stop::GENERAL,
    }
}

/// A changed site takes precedence over changed bytes in the pinned blocks.
fn failure(group: Option<u32>) -> Option<CText> {
    if !group.map_or_else(owned, group_owned) {
        return Some(CText::of(c"site_changed"));
    }
    let mask = group.map_or_else(|| c_api::armed_groups(), |g| 1 << g);
    (c_api::pins_ok(mask) == 0).then_some(CText::of(c"block_changed"))
}

/// On a failed check publish the stop before recording the stage and incrementing failures.
pub fn check() -> i32 {
    if c_api::prior_failures() != 0 {
        return 0;
    }
    for group in [row_group::MINING, row_group::XS, row_group::PROBE, row_group::HIGHWAY_ROWS] {
        if c_api::armed_groups() & (1 << group) != 0
            && let Some(reason) = failure(Some(group))
        {
            c_api::set_stop(group_stop(group));
            return c_api::fail(reason);
        }
    }
    if let Some(reason) = failure(None) {
        c_api::set_stop(stop::GENERAL);
        return c_api::fail(reason);
    }
    1
}
