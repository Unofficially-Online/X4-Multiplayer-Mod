//! The first pass armed acquires both shared calls. Stop returns held passes before removing the hooks.
use x4::{CText, gate};

use super::c_api::{self, PassRef};
use super::sites_patch::State;
use super::types::{OBSERVE, OFF, SYNC};
use super::x4_needs::Site;
use super::{join_apply, passes_hold, sites_patch};

/// Preserve an installation failure stage without counting a simulation failure.
fn refused(reason: &'static core::ffi::CStr) -> bool {
    c_api::set_stage(CText::of(reason));
    false
}

/// Acquire both shared calls before attempting the two optional hooks.
fn install() -> bool {
    if c_api::INSTALLED.get() != 0 {
        return true;
    }
    if !sites_patch::pins() {
        return refused(c"pins");
    }
    if Site::REQUIRED.into_iter().any(|site| site.state() != State::Original) {
        return refused(c"site");
    }
    if c_api::PAGE.get().is_null() {
        c_api::PAGE.set(sites_patch::allocate());
    }
    let page = c_api::PAGE.get();
    if page.is_null() {
        return refused(c"page");
    }
    page.store_plain(Site::REQUIRED.map(c_api::hook));
    c_api::FRAME.set(u64::MAX);
    c_api::FIRST_SKIP.set(0);
    c_api::RESTORED.set(0);
    c_api::reset_failures();
    join_apply::nowait_prepare(); // X4MP_TRAFFIC_NOWAIT, once with the shared patches
    c_api::reset_counters();
    if !sites_patch::install_required() {
        sites_patch::remove_required();
        return refused(c"cas");
    }
    Site::Quit.optional();
    Site::Pose.optional();
    c_api::publish(1);
    c_api::PATCHED.set(1);
    c_api::INSTALLED.set(1);
    c_api::set_stage(CText::of(c"armed"));
    true
}

/// A loading UI reload can request the same mode without resetting pass counters.
pub fn arm(pass: PassRef, mode: i32) -> bool {
    if pass.fields().mode.get() != OFF {
        return gate::active() && mode == pass.fields().mode.get();
    }
    if !matches!(mode, SYNC | OBSERVE)
        || !gate::active()
        || gate::boot_mode() == 0
        || gate::boot_phase() != 0
        || gate::tick() != 0
        || !gate::on_frame_thread()
        || !install()
    {
        return false;
    }
    let slot = pass.fields().slot.get();
    pass.fields().reset();
    pass.fields().slot.set(slot);
    pass.fields().mode.set(mode);
    true
}

/// Both the call displacements and the two entries in the private page must match.
pub fn owned() -> bool {
    if c_api::PATCHED.get() == 0 {
        return true;
    }
    if Site::REQUIRED.into_iter().any(|site| site.state() != State::Ours) {
        return false;
    }
    let entries = c_api::PAGE.get().load_plain::<[x4::Address; 2]>();
    entries[0] == c_api::hook(Site::Traffic) && entries[1] == c_api::hook(Site::Start)
}

/// The optional pose call participates in the tick check, while the shutdown wait does not.
pub fn check() -> bool {
    if c_api::read_failures() != 0 {
        return false;
    }
    if !owned() {
        return c_api::fail(c"site_changed");
    }
    if c_api::done(Site::Pose) && Site::Pose.state() != State::Ours {
        return c_api::fail(c"pose_site_changed");
    }
    sites_patch::pins() || c_api::fail(c"block_changed")
}

/// A failed restore leaves the installation flags in place for another attempt.
pub fn restore() {
    join_apply::late_finish(true); // a nowait pass still pending: collected before the bytes go back
    join_apply::drain_solo_async(); // drain any solo-async region/traffic passes and disarm autoid_lane
    c_api::publish(0);
    passes_hold::give_back();
    Site::Quit.remove();
    Site::Pose.remove();
    if c_api::INSTALLED.get() == 0 {
        return;
    }
    if c_api::PATCHED.get() != 0 {
        if !sites_patch::remove_required() {
            return;
        }
        c_api::PATCHED.set(0);
    }
    c_api::RESTORED.set(1);
    c_api::INSTALLED.set(0);
}
