//! Arm one camera group on the UI thread before the first admitted frame.
use x4::patch::{PAGE_EXECUTE_READ, PAGE_READWRITE};
use x4::{Address, CText, Ordering, os};

use super::super::c_api;
use super::super::install::{pages_allocate, stubs_write};
use super::super::state::{SHAPE_KEY_TABLE, STATE};
use super::super::types::{CALLS, JUMPS, PAGE_SIZE, SITES, STANDINS, STUB_SIZE, VIEW_MODE, group};
use super::session_reset;

/// Whether this session already has the prerequisite group.
fn armed(g: u32) -> bool {
    c_api::armed_groups() & (1 << g) != 0
}

/// Region simulation can only be selected on top of a region armed in simulation mode.
fn simulation() -> bool {
    armed(group::REGION) && STATE.rsim.get() != 0
}

/// Check the shared pass requirements first and then the group's prerequisites.
fn ready(g: u32) -> bool {
    if c_api::views_installed() == 0 || c_api::traffic_installed() == 0 {
        return false;
    }
    match g {
        group::REGION => c_api::region_sync() != 0,
        group::TRAFFIC => c_api::traffic_sync() != 0,
        group::POLICY => c_api::armed_groups() & ((1 << group::TRAFFIC) | (1 << group::HIGHWAY)) != 0,
        group::VIEW_SCENES => armed(group::SCENES),
        group::FIELD_FILL => armed(group::FIELDS),
        group::FIELD_STORES => simulation() && armed(group::FIELD_FILL) && STATE.fill_views.get() != 0,
        group::REGION_SIM | group::EFFECT_VIEWS => simulation(),
        group::TRAFFIC_PASS => armed(group::TRAFFIC_ROWS),
        _ => true,
    }
}

/// Refuse the first changed load, call or jump that belongs to this group.
fn native_sites(g: u32) -> bool {
    (0..SITES as u32).all(|i| c_api::site_group(i) != g || c_api::site_state(i) == 0)
        && (0..CALLS).all(|i| c_api::call_group(i) != g || c_api::call_state(i) == 0)
        && (0..JUMPS).all(|i| c_api::jump_group(i) != g || c_api::jump_state(i) == 0)
}

/// Preserve both allocation attempts and reuse either successful page on the next call.
fn pages() -> Result<(), CText> {
    if c_api::page().is_null() {
        c_api::set_page(pages_allocate::near(PAGE_SIZE as u32, PAGE_READWRITE));
    }
    if c_api::stubs().is_null() {
        c_api::set_stubs(pages_allocate::near(STUB_SIZE as u32, PAGE_EXECUTE_READ));
    }
    if c_api::page().is_null() || c_api::stubs().is_null() {
        return Err(CText::of(c"page"));
    }
    if c_api::armed_groups() == 0 {
        c_api::clear_page();
        c_api::set_policy(0);
        c_api::page_slots();
        if !stubs_write::write() {
            return Err(CText::of(c"stubs"));
        }
        if c_api::unwind() == 0 {
            return Err(CText::of(c"unwind"));
        }
        session_reset::session();
    }
    Ok(())
}

/// The stage identifies the first failed check and stays visible after an unsuccessful arm.
fn prepare(g: u32) -> Result<(), CText> {
    if !ready(g) {
        return Err(CText::of(c"needs"));
    }
    if os::module_loaded(&b"x4lan_fixedtick_64.dll\0".map(u16::from)) {
        return Err(CText::of(c"foreign_module"));
    }
    if !native_sites(g) {
        return Err(CText::of(c"site"));
    }
    if c_api::pins_ok(1 << g) == 0 {
        return Err(CText::of(c"pins"));
    }
    if g == group::VIEW_SCENES && c_api::scene_slots_native() == 0 {
        return Err(CText::of(c"site"));
    }
    pages()
}

/// Set up the selected policy and start a new world only on the first install.
fn configure(g: u32) -> Result<(), CText> {
    match g {
        group::SHAPE_REFRESH => {
            for key in &SHAPE_KEY_TABLE {
                key.store(0, Ordering::Relaxed);
            }
        }
        group::POLICY => {
            c_api::set_policy(1);
            super::super::load_traffic::prepare();
            super::super::script_place_resolve::prepare();
        }
        group::FIELD_STORES => STATE.field_stores.set(1),
        group::EFFECT_VIEWS => STATE.effect_views.set(1),
        group::VIEW_SCENES => {
            c_api::arm_scenes();
            c_api::set_before_refresh();
            c_api::set_refresh_hold();
        }
        _ => {}
    }
    if c_api::installed() == 0 {
        STATE.gone.swap(0, Ordering::SeqCst);
        STATE.universe.set(Address::NULL);
    }
    if g == group::EFFECTS && c_api::effect_hold() == 0 {
        return Err(CText::of(c"settings"));
    }
    Ok(())
}

/// An already armed group only requires an active gate on a loading UI reload.
pub fn arm(group: i32) -> bool {
    let Ok(g) = u32::try_from(group) else {
        return false;
    };
    if g >= group::COUNT {
        return false;
    }
    if armed(g) {
        return c_api::active() != 0;
    }
    if c_api::active() == 0
        || c_api::boot_mode() == 0
        || c_api::boot_phase() != 0
        || c_api::issued_tick() != 0
        || os::thread_id() != c_api::ui_thread()
    {
        return false;
    }
    if let Err(stage) = prepare(g).and_then(|()| configure(g)) {
        c_api::set_stage(stage);
        return false;
    }
    c_api::set_armed_groups(c_api::armed_groups() | (1 << g));
    c_api::set_mode(VIEW_MODE);
    c_api::set_installed(1);
    c_api::set_stage(CText::of(c"armed"));
    true
}

/// Select the number of sectors served by the policy, accepting an identical rearm after a reload.
pub fn standins(n: u32) -> bool {
    if STATE.standins_armed.get() != 0 {
        return STATE.standins_max.get() == n;
    }
    if !(2..=STANDINS as u32).contains(&n)
        || c_api::policy() == 0
        || c_api::installed() == 0
        || c_api::issued_tick() != 0
        || os::thread_id() != c_api::ui_thread()
    {
        return false;
    }
    STATE.standins_max.set(n);
    STATE.standins_armed.set(1);
    true
}
