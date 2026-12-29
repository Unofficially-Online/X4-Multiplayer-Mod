//! Our sites in X4's code, arming, the per-tick check and the restore. Arming checks every pin and every site,
//! takes our page, then writes the sites (x4::patch, over the C patch library: the same bytes and checks). The gate
//! checks them every tick and stops with reason 97 when one changed; the stop puts X4's bytes back by
//! compare-and-swap.
use x4::data::{
    Universe, attention, component, cutscene_anchor, positional, room, sector, ship, walkable_module, zone,
};
use x4::data::{cluster, controllable, object};
use x4::patch::{OwnPage, Set, SiteState, Stub};
use x4::{CText, Needs, Ordering};

use super::attention_compute::{address_of_universe, universe_word};
use super::c_api;
use super::kept_end;
use super::neighbours;
use super::state::STATE;
use super::types::*;

/// Our name in the patch registry.
const OWNER: &core::ffi::CStr = c"view_points";

/// Every function that holds one of our sites (ConnectTo apart: its site is installed in 'players' mode only).
pub static NEEDS: Needs<NEEDED_FUNCTIONS> = Needs([
    &positional::function::COMPUTE_ATTENTION,
    &object::function::COMPUTE_ATTENTION,
    &ship::function::COMPUTE_ATTENTION,
    &controllable::function::COMPUTE_ATTENTION,
    &room::function::COMPUTE_ATTENTION,
    &zone::function::COMPUTE_ATTENTION,
    &sector::function::COMPUTE_ATTENTION,
    &cluster::function::COMPUTE_ATTENTION,
    &component::function::HAS_CAMERA_ANCHOR,
    &walkable_module::function::COMPUTE_ATTENTION,
    &cutscene_anchor::function::COMPUTE_ATTENTION,
    &component::function::SET_ATTENTION,
]);
/// ConnectTo, needed on its own while the re-parent rule is on.
static CONNECT_NEEDS: Needs<1> = Needs([&component::function::CONNECT_TO]);

/// The fixed-tick experiment's DLL: view points refuse to share the process with it.
const FOREIGN_MODULE: &core::ffi::CStr = c"x4lan_fixedtick_64.dll";

/// gate.view_points(mode): during the boot, before the first step, on the frame thread.
pub fn module_arm(mode: Mode) -> bool {
    if STATE.installed.is_set() {
        // An identical rerun after a loading-UI reload.
        return x4::gate::active() && mode == STATE.mode.get();
    }
    if (mode != Mode::PLAYERS && mode != Mode::OBSERVE)
        || !x4::gate::active()
        || x4::gate::boot_mode() == 0
        || x4::gate::boot_phase() != 0
        || x4::gate::tick() != 0
        || !x4::gate::on_frame_thread()
    {
        return false;
    }
    if let Some(why) = arm_refusal(mode) {
        STATE.arming.stage.set(CText::of(why));
        return false;
    }
    if !STATE.lock_ready.is_set() {
        STATE.lock.init();
        STATE.lock_ready.set(true);
    }
    if STATE.page.get().is_none() {
        STATE.page.set(page_find());
    }
    let Some(page) = STATE.page.get() else {
        STATE.arming.stage.set(CText::of(c"page"));
        return false;
    };
    page.zero::<0, { PAGE_SHADOW + SHADOW_SIZE }>();
    page.word::<PAGE_HOOK>().store_code(c_api::attention_hook_code());
    page.word::<PAGE_ACTIVE>().store_code(c_api::active_hook_code());
    universe_word().store_address(address_of_universe(Universe::live()));
    counts_reset();
    STATE.mode.set(mode);
    STATE.active.swap(1, Ordering::SeqCst);
    if !patches_write() {
        STATE.active.swap(0, Ordering::SeqCst);
        patches_take_back();
        STATE.arming.stage.set(CText::of(c"cas"));
        return false;
    }
    STATE.arming.patched.set(true);
    STATE.installed.set(true);
    STATE.arming.stage.set(CText::of(c"armed"));
    true
}

/// Why arming must not go on (the stage it names), checked before anything is written; None: go on.
fn arm_refusal(mode: Mode) -> Option<&'static core::ffi::CStr> {
    if x4::os::module_loaded_c(FOREIGN_MODULE) {
        return Some(c"foreign_module");
    }
    if !pins_verify() {
        return Some(c"pins");
    }
    if hook_site_state() != SiteState::X4 || active_site_state() != SiteState::X4 {
        return Some(c"site");
    }
    if mode == Mode::PLAYERS && STATE.sites.connect_on.is_set() && connect_site_state() != SiteState::X4 {
        return Some(c"site");
    }
    if (0..LOAD_SITES).any(|index| load_site_state(index) != SiteState::X4) {
        return Some(c"site");
    }
    None
}

/// Every count and the latched set start from zero at arming.
fn counts_reset() {
    let counts = &STATE.counts;
    STATE.tick.set(u64::MAX);
    for counter in [&counts.calls, &counts.evaluations, &counts.differ, &counts.first_differ] {
        counter.set(0);
    }
    for counter in [&counts.refreshes, &counts.latches, &counts.unreadable] {
        counter.set(0);
    }
    STATE.latched.set(0);
    STATE.count.set(0);
    STATE.before.count.set(0);
    STATE.before.source.set(LatchSource::NONE);
    STATE.before.suits.set(0);
    STATE.arming.restored.set(false);
    STATE.arming.foreign.store(0, Ordering::SeqCst);
    STATE.depth.set(0);
    STATE.points.fill(None);
    STATE.before.points.fill(None);
    STATE.before.zones.fill(None);
    STATE.before.zone_ids.fill(0);
    STATE.refresh.sector_moves.set(0);
    STATE.point_floors.set(0);
    STATE.sites.connect_calls.store(0, Ordering::SeqCst);
    STATE.sites.connect_raises.store(0, Ordering::SeqCst);
    STATE.refresh.owed.set(0);
    STATE.refresh_holds.set(0);
    kept_end::counts_reset();
    neighbours::counts_reset();
}

/// Every site holds our bytes and the page still holds our hooks.
pub fn sites_owned() -> bool {
    if !STATE.arming.patched.is_set() {
        return true;
    }
    if hook_site_state() != SiteState::Ours || active_site_state() != SiteState::Ours {
        return false;
    }
    if STATE.connect_call.installed() && connect_site_state() != SiteState::Ours {
        return false;
    }
    if (0..LOAD_SITES).any(|index| load_site_state(index) != SiteState::Ours) {
        return false;
    }
    STATE.page.get().is_some_and(|page| {
        page.word::<PAGE_HOOK>().holds_code(c_api::attention_hook_code())
            && page.word::<PAGE_ACTIVE>().holds_code(c_api::active_hook_code())
    })
}

/// The gate's check every tick (main thread): any failure stops the gate with reason 97.
pub fn patches_verify() -> bool {
    if STATE.failures.load(Ordering::SeqCst) != 0 {
        return false;
    }
    let why = if x4::os::module_loaded_c(FOREIGN_MODULE) {
        Some(c"foreign_module")
    } else if !sites_owned() {
        Some(c"site_changed")
    } else if !pins_verify() {
        Some(c"block_changed")
    } else {
        None
    };
    let Some(why) = why else { return true };
    STATE.arming.stage.set(CText::of(why));
    STATE.failures.fetch_add(1, Ordering::SeqCst);
    false
}

/// At the stop: X4's bytes back; a site someone else changed is left alone and the module stays installed.
pub fn patches_restore() {
    STATE.active.swap(0, Ordering::SeqCst);
    c_api::cutscene_cameras_stop();
    if !STATE.installed.is_set() {
        return;
    }
    if STATE.arming.patched.is_set() {
        if !patches_take_back() {
            return;
        }
        STATE.arming.patched.set(false);
    }
    STATE.arming.restored.set(true);
    STATE.installed.set(false);
}

/// Aims every site from its fact at our current page and stub (asked again on every use: tests and the arm take
/// the page anew); their installed state is kept.
pub fn sites_aim() {
    let page = STATE.page.get();
    for (site, fact) in STATE.loads.iter().zip(&attention::site::UNIVERSE_LOAD_SITES) {
        site.aim_load(fact, OWNER, page.map(OwnPage::word::<PAGE_UNIVERSE>));
    }
    let hook_word = page.map(OwnPage::word::<PAGE_HOOK>);
    STATE.hook_call.aim_call_through(&component::site::SET_ATTENTION_SLOT_CALL, OWNER, hook_word);
    let active_word = page.map(OwnPage::word::<PAGE_ACTIVE>);
    STATE.active_call.aim_call_through(&component::site::SET_ATTENTION_ACTIVE_CALL, OWNER, active_word);
    let stub = STATE.sites.stub.get().map(Stub::code);
    STATE.connect_call.aim_call(&component::site::CONNECT_TO_SET_ATTENTION_CALL, OWNER, stub);
}

/// One universe load site's state.
pub fn load_site_state(index: usize) -> SiteState {
    sites_aim();
    STATE.loads[index].state()
}

/// The compute_attention call site's state.
pub fn hook_site_state() -> SiteState {
    sites_aim();
    STATE.hook_call.state()
}

/// The slot 688 call site's state.
pub fn active_site_state() -> SiteState {
    sites_aim();
    STATE.active_call.state()
}

/// ConnectTo's SetAttention call site's state.
pub fn connect_site_state() -> SiteState {
    sites_aim();
    STATE.connect_call.state()
}

/// Writes every site; false at the first that does not hold X4's bytes. ConnectTo's in 'players' mode only.
pub fn patches_write() -> bool {
    sites_aim();
    if !Set::in_order(&STATE.loads).install() || !STATE.hook_call.install() || !STATE.active_call.install() {
        return false;
    }
    if STATE.mode.get() != Mode::PLAYERS || !STATE.sites.connect_on.is_set() {
        return true;
    }
    if STATE.sites.stub.get().is_none() {
        STATE.sites.stub.set(stub_find());
    }
    if STATE.sites.stub.get().is_none() {
        return false;
    }
    sites_aim();
    STATE.connect_call.install()
}

/// Puts back every site still holding our bytes, ConnectTo's first; true when none is left patched.
pub fn patches_take_back() -> bool {
    let mut all = true;
    sites_aim();
    if STATE.connect_call.installed() && !STATE.connect_call.restore() {
        all = false;
    }
    if STATE.active_call.installed() && !STATE.active_call.restore() {
        all = false;
    }
    if STATE.hook_call.installed() && !STATE.hook_call.restore() {
        all = false;
    }
    Set::in_order(&STATE.loads).restore() && all
}

/// The needed functions hold the bytes studied (our installed sites read as X4's); ConnectTo too while the rule is on.
pub fn pins_verify() -> bool {
    sites_aim();
    if !x4::require(&NEEDS, &STATE.sites.pin_copy) {
        return false;
    }
    !STATE.sites.connect_on.is_set() || x4::require(&CONNECT_NEEDS, &STATE.sites.pin_copy)
}

/// The nearest free 64 KiB around SetAttention from which every site reaches its word.
pub fn page_find() -> Option<OwnPage<PAGE_SIZE>> {
    sites_aim();
    OwnPage::near(&component::function::SET_ATTENTION, |page| {
        STATE.hook_call.reaches(page.word::<PAGE_HOOK>())
            && STATE.active_call.reaches(page.word::<PAGE_ACTIVE>())
            && STATE.loads.iter().all(|site| site.reaches(page.word::<PAGE_UNIVERSE>()))
    })
}

/// The ConnectTo stub: within reach of its site, one jump to the connect hook.
fn stub_find() -> Option<Stub<STUB_SIZE>> {
    let anchor = &component::site::CONNECT_TO_SET_ATTENTION_CALL;
    Stub::near(anchor, c_api::connect_hook_code(), |code| STATE.connect_call.reaches(code))
}
