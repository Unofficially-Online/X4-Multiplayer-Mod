//! Stop using stand-ins at teardown, then give back the installed camera sites when the passes permit.
use x4::data::universe;
use x4::{Address, CText, Ordering, Row, image, os, thread};

use super::super::c_api;
use super::super::passes_check::passes_idle;
use super::super::poses_latch;
use super::super::slots_locate::{
    k_manager_camera, manager_camera, manager2_camera, shadow_camera, shadow_player,
};
use super::super::state::STATE;
use super::super::stores::store_passes_apply;
use super::super::types::{CAMERA_IN_UNIVERSE, PLAYER_IN_UNIVERSE, SHADOW2, STANDINS};

/// How long a stop waits for X4's passes to end; X4 itself waits for both there when it takes a world down.
const PASSES_NS: u64 = 500_000_000;

/// A shadow slot inherits even a partial read of the game's pointer into a zeroed word.
fn original(address: Address) -> Address {
    let mut bytes = [0; 8];
    address.read_into(&mut bytes);
    Address::new(usize::from_ne_bytes(bytes))
}

/// Read the current native player and camera in order for a missing view or a world teardown. No camera once the world
/// goes: X4 deletes it before the galaxy and clears its own pointer, never this copy, and every ship taken from its
/// parent then asks for the camera's anchor (a crash in freed memory while X4 closed, 28 Dec).
pub fn original_pair() -> (Address, Address) {
    let universe = image::load_global(&universe::global::INSTANCE);
    if universe.is_null() {
        return (Address::NULL, Address::NULL);
    }
    let gone = STATE.gone.load(Ordering::SeqCst) != 0;
    let camera = if gone { Address::NULL } else { original(universe.offset(CAMERA_IN_UNIVERSE)) };
    (original(universe.offset(PLAYER_IN_UNIVERSE)), camera)
}

/// Withdraw each manager's camera and put the current universe's own pointers into its shadow.
pub fn standins_off() {
    STATE.pose_side.swap(-1, Ordering::SeqCst);
    if c_api::page().is_null() {
        return;
    }
    let (player, camera) = original_pair();
    withdraw(player, camera);
}

/// No manager holds a camera, every shadow holds these two.
fn withdraw(player: Address, camera: Address) {
    manager_camera().exchange_address(Address::NULL);
    manager2_camera().exchange_address(Address::NULL);
    shadow_player().exchange_address(player);
    shadow_camera().exchange_address(camera);
    c_api::page().offset(SHADOW2 + PLAYER_IN_UNIVERSE).exchange_address(player);
    c_api::page().offset(SHADOW2 + CAMERA_IN_UNIVERSE).exchange_address(camera);
    STATE.more.swap(0, Ordering::SeqCst);
    for k in 2..STANDINS as u32 {
        k_manager_camera(k).exchange_address(Address::NULL);
        c_api::page().offset(c_api::k_shadow(k) as usize + PLAYER_IN_UNIVERSE).exchange_address(player);
        c_api::page().offset(c_api::k_shadow(k) as usize + CAMERA_IN_UNIVERSE).exchange_address(camera);
    }
}

/// Both passes rest, now or soon: the mass traffic's stop has just given them back to X4, so one may be running. A stop
/// that had to wait says so in the crash note.
fn passes_end() -> bool {
    if passes_idle() {
        return true;
    }
    let start = os::now_ns();
    let (mut ended, mut waited) = (false, 0);
    while !ended && waited < PASSES_NS {
        thread::sleep(1);
        ended = passes_idle();
        waited = os::now_ns().saturating_sub(start);
    }
    note(ended, waited);
    ended
}

/// `CAMERA_STOP`: X4's pass ran at the stop, and whether it ended in time (`out=0`: our code stays in X4's).
fn note(out: bool, waited: u64) {
    let mut line = [0u8; 96];
    let mut row = Row::begin(&mut line);
    row.append_text("[X4LAN] NATIVE_GATE CAMERA_STOP out=").append_uint(u32::from(out));
    row.append_text(" waited_us=").append_u64(waited / 1000).append_text("\r\n");
    let n = row.length();
    if n > 0 && (n as usize) < line.len() {
        c_api::crash_note(line.as_ptr().cast(), n);
    }
}

/// Keep installation state on busy passes or incomplete patch removal so a later stop can retry. What stays in X4's
/// code then has no player and no camera to give, as X4's own pointers have none behind their end: nobody renews the
/// copies behind the stop.
pub fn restore() {
    if c_api::installed() == 0 {
        return;
    }
    poses_latch::reset();
    c_api::give_back_effects();
    c_api::stop_scenes();
    STATE.shape_count.swap(-1, Ordering::SeqCst);
    standins_off();
    if c_api::patched() != 0 {
        if !passes_end() {
            withdraw(Address::NULL, Address::NULL);
            c_api::set_stage(CText::of(c"restore_busy"));
            return;
        }
        if STATE.field_stores.get() != 0 {
            store_passes_apply::stop();
        }
        if c_api::remove_patches() == 0 {
            withdraw(Address::NULL, Address::NULL);
            return;
        }
        c_api::set_patched(0);
    }
    c_api::set_restored(1);
    c_api::set_installed(0);
    c_api::set_armed_groups(0);
    c_api::disarm_scenes();
    c_api::clear_before_refresh();
    c_api::clear_refresh_hold();
}
