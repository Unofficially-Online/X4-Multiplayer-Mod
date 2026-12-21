//! The views and the four stubs X4 calls through the trampolines (C: pview_count, pview_pack, pview_of_slot,
//! pview_now, pview_fov_stub .. pview_floating_stub). A stub runs with X4's register and stack state (Win64 ABI) on
//! whatever thread makes the read.
use x4::{Address, data, gate, os};

use super::c_api;
use super::types::{ENGINE, FOV, PILOT_SLOTS, SHIP, TICK_MASK, WEAPON};

/// A slot's view of one tick.
#[derive(Clone, Copy)]
pub struct View {
    /// The camera is in the cockpit (C's unsigned char, 0 or 1).
    pub cockpit: u8,
    /// The floating (external) view (C's unsigned char, 0 or 1).
    pub floating: u8,
    /// The camera's FOV factor.
    pub fov: f32,
}

/// The view without a replayed record of this tick: cockpit, not floating, factor 1.
const NEUTRAL: View = View { cockpit: 1, floating: 0, fov: 1.0 };

/// One read of `site` counted, in total and in the reading thread's phase: 0 the frame thread simulating, 1 the
/// main thread, 2 any other thread, 3 the frame thread rendering.
fn count(site: usize) {
    let thread = os::thread_id();
    let phase = if thread == gate::frame_thread() {
        if c_api::rendering_in_slot() { 3 } else { 0 }
    } else if thread == c_api::main_thread() {
        1
    } else {
        2
    };
    c_api::count_call(site, phase);
}

/// A view packed for every thread: bit 63 valid, 34..62 the tick's low 29 bits, 33 floating, 32 cockpit, 0..31
/// the FOV factor's bits.
pub fn pack(tick: u64, cockpit: bool, floating: bool, fov: f32) -> u64 {
    1 << 63
        | (tick & TICK_MASK) << 34
        | u64::from(floating) << 33
        | u64::from(cockpit) << 32
        | u64::from(fov.to_bits())
}

/// Slot `slot`'s view this tick (neutral, counted, without a replayed record of this tick).
pub fn of_slot(slot: u32) -> View {
    let packed = if (1..=PILOT_SLOTS as u32).contains(&slot) { c_api::view_state(slot - 1) } else { 0 };
    if packed >> 63 != 0 && (packed >> 34) & TICK_MASK == c_api::issued() & TICK_MASK {
        return View {
            cockpit: ((packed >> 32) & 1) as u8,
            floating: ((packed >> 33) & 1) as u8,
            fov: f32::from_bits(packed as u32),
        };
    }
    c_api::count_neutral();
    NEUTRAL
}

/// The view the current reader sees: the slot scope's on the frame thread inside one, else slot 1's.
fn now() -> View {
    let scope = c_api::scope_slot();
    let slot = if scope != 0 && gate::on_frame_thread() { scope } else { 1 };
    of_slot(slot)
}

/// The FOV factor the coefficients are scaled by: the view's in the cockpit, else 1.
pub fn fov_stub() -> f32 {
    count(FOV);
    let view = now();
    if view.cockpit != 0 { view.fov } else { 1.0 }
}

/// The engine's cockpit test: the view is in the cockpit.
pub fn cockpit_stub() -> u8 {
    count(ENGINE);
    now().cockpit
}

/// Local camera's external-view bit during presentation on the UI thread outside any slot scope:
/// `*(Universe + 0x3d0) + 0x868 != 0`. Unreadable or null camera counts as cockpit (0).
fn local_external() -> u8 {
    let mut universe = Address::NULL;
    let mut camera = Address::NULL;
    let mut mode: i32 = 0;
    if c_api::read_local(c_api::universe_slot(), &mut universe)
        && !universe.is_null()
        && c_api::read_local(universe.offset(data::universe::proposed::PLAYER_CAMERA), &mut camera)
        && !camera.is_null()
        && c_api::read_local(camera.offset(data::camera::MODE), &mut mode)
    {
        u8::from(mode != 0)
    } else {
        0
    }
}

/// The ship's external-view test: the view is not in the cockpit.
/// Inside presentation on the UI thread (`pres_open != 0` and `pstk_scope_slot == 0`), read this
/// client's local camera mode so Client k's own view controls cockpit rendering instead of Slot 1's.
pub fn external_stub() -> u8 {
    count(SHIP);
    if gate::on_frame_thread() && c_api::scope_slot() == 0 && c_api::present_open() != 0 {
        return local_external();
    }
    u8::from(now().cockpit == 0)
}

/// X4's floating-view test for the weapon's and the missile launcher's manual control: the view's.
pub fn floating_stub() -> u8 {
    count(WEAPON);
    now().floating
}
