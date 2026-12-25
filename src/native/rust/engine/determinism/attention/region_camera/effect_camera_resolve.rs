//! The camera position an EffectObject's creation measures against (C's rc_effect_camera, stub 56, with
//! rc_effect_own_ship, rc_effect_sector, rc_effect_nearest): with the policy on, an effect owned by a player's
//! seated ship (players 2..) is placed at its own position; else the latched view point of the owner's Sector
//! nearest to the effect answers (ties to the lower index, so every client picks the same one); else stand-in k's
//! camera offset at the effect's time, seen from its owner, through X4's GetOffset; else X4's answer, which reads
//! stand-in 0. When the player's object that camera hangs on has gone in this very step, nobody sees the effect. The
//! choice decides where effects are created: simulation-critical floats, in C's order and types. On the thread that
//! creates effects.
use x4::c::Opaque;
use x4::data::{camera, component};
use x4::{Address, Ordering};

use super::c_api::{
    PILOT_LAST_SLOT, call_native_effect, call_native_get_offset, class_test, effect_posrot_rows,
    pick_rows_ticks, policy, seated_ship, stub_count, view_count, view_id, view_latched, view_point_object,
};
use super::object_standin_resolve::object_k;
use super::pick_rows_log::{Extra, note};
use super::slots_locate::{k_manager_camera, manager_camera, manager2_camera};
use super::state::STATE;
use super::transform_get::transform_in;
use super::types::{EFFECT_CAMERA_CALL, STANDINS, object};
use super::world_watch::standin;

/// Parents walked from the owner to a seated ship.
const SHIP_DEPTH: u32 = 12;
/// Parents walked from the owner to its Sector.
const SECTOR_DEPTH: u32 = 17;
/// Where nobody is: X4 makes no effect that is farther from the camera than its range.
const UNSEEN: [f32; 4] = [1e18, 1e18, 1e18, 0.0];
/// The effect's position in X4's creating frame: rbp - 0x80 (16 bytes; C's frame - 0x80).
const EFFECT_POSITION_BELOW_FRAME: usize = 0x80;
/// The effect's time in X4's creating frame: rbp + 0x3f0 (C's RC_EFFECT_TIME).
const EFFECT_TIME_IN_FRAME: usize = x4::data::effect_object::proposed::CREATE_FRAME_TIME;
/// The policy row's site of the nearest view point.
const NEAREST_ROW: u32 = 0x10a;
/// The policy row's site of the stand-in camera.
const STANDIN_ROW: u32 = 0x109;

/// A PosRot as GetOffset takes it: translation, then X4's three rows (16-byte aligned, X4's aligned loads).
#[repr(C, align(16))]
struct OffsetPosRot([u8; 0x40]);

/// The owner is (below) a seated ship of players 2.. (C's rc_effect_own_ship: plain parent loads, depth 12).
fn own_ship(owner: Address) -> bool {
    for slot in 2..=PILOT_LAST_SLOT {
        let ship = seated_ship(slot);
        if ship.is_null() {
            continue;
        }
        let mut at = owner;
        let mut depth = 0;
        while !at.is_null() && depth < SHIP_DEPTH {
            if at == ship {
                return true;
            }
            at = Address::new(at.offset(component::PARENT.offset).load_plain::<usize>());
            depth += 1;
        }
    }
    false
}

/// The owner's Sector (itself included), walked as the policy walks its object (C's rc_effect_sector).
pub fn owner_sector(owner: Address) -> Address {
    let mut at = owner;
    let mut depth = 0;
    while !at.is_null() && depth < SECTOR_DEPTH {
        let Some(is_class) = at.component().and_then(|c| c.is_class_fn_live()) else {
            return Address::NULL;
        };
        if class_test(is_class, at, component::CLASS_SECTOR) {
            return at;
        }
        at = Address::new(at.offset(component::PARENT.offset).load_plain::<usize>());
        depth += 1;
    }
    Address::NULL
}

/// The time of the effect that X4 makes in `frame`; 0 without a frame.
fn effect_time(frame: Address) -> f64 {
    if frame.is_null() {
        return 0.0;
    }
    f64::from_bits(frame.offset(EFFECT_TIME_IN_FRAME).load_plain::<u64>())
}

/// The nearest latched view point of the owner's Sector: its translation in the owner's frame into `out` (16
/// bytes); false when there is none.
fn nearest(out: Address, frame: Address, owner: Address) -> bool {
    if frame.is_null() || view_latched() == 0 || view_count() == 0 {
        return false;
    }
    let sector = owner_sector(owner);
    if sector.is_null() {
        return false;
    }
    let time = effect_time(frame);
    let effect =
        Address::new(frame.value().wrapping_sub(EFFECT_POSITION_BELOW_FRAME)).load_plain::<[f32; 4]>();
    if !time.is_finite() || !effect[0].is_finite() || !effect[1].is_finite() || !effect[2].is_finite() {
        return false;
    }
    let mut best = [0.0f32; 16];
    let mut best_d2 = 0.0f32;
    let mut found: i32 = -1;
    let count = view_count();
    let mut i = 0;
    while i < count && (i as usize) < STANDINS {
        let point = view_point_object(i);
        if point.is_null()
            || STATE.vp_sector.at(i as usize).value() != sector.value()
            || point.offset(component::RUNTIME_ID.offset).read::<u64>() != Some(view_id(i))
        {
            i += 1;
            continue;
        }
        let m = transform_in(point, time, owner).m;
        let (dx, dy, dz) = (m[0] - effect[0], m[1] - effect[1], m[2] - effect[2]);
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2.is_finite() && (found < 0 || d2 < best_d2) {
            best_d2 = d2;
            best = m;
            found = i as i32;
        }
        i += 1;
    }
    if found < 0 {
        return false;
    }
    out.store_plain([best[0], best[1], best[2], best[3]]);
    let counter = if found != 0 { &STATE.effect_policy_near } else { &STATE.effect_policy_first };
    counter.fetch_add(1, Ordering::SeqCst);
    if pick_rows_ticks() != 0 {
        note(NEAREST_ROW, owner, object::R12, found, Extra::None);
    }
    true
}

/// The player's object that the stand-in `camera` hangs on has gone since the players were latched for this step:
/// X4 must not be asked for its place.
fn anchor_gone(camera: Address) -> bool {
    let anchor = Address::new(camera.offset(camera::ANCHOR).load_plain::<usize>());
    !anchor.is_null()
        && (0..view_count()).take(STANDINS).any(|i| {
            view_point_object(i) == anchor
                && anchor.offset(component::RUNTIME_ID.offset).read::<u64>() != Some(view_id(i))
        })
}

/// EffectObject creation's camera position (stub 56; frame = X4's rbp, owner = r12): see the file's head.
pub fn effect_camera(unused: Opaque, out: Address, frame: Address, owner: Address) -> Address {
    stub_count(EFFECT_CAMERA_CALL);
    if policy() != 0 && !owner.is_null() && !out.is_null() {
        if !frame.is_null() && own_ship(owner) {
            let position = Address::new(frame.value().wrapping_sub(EFFECT_POSITION_BELOW_FRAME));
            out.store_plain(position.load_plain::<[u8; 16]>());
            STATE.effect_policy_own.fetch_add(1, Ordering::SeqCst);
            return out;
        }
        if nearest(out, frame, owner) {
            return out;
        }
        let k = object_k(owner, object::R12);
        let camera = match k {
            1 => standin(manager2_camera()),
            k if k > 1 => standin(k_manager_camera(k as u32)),
            _ => Address::NULL,
        };
        let asked = if camera.is_null() { standin(manager_camera()) } else { camera };
        if !asked.is_null() && anchor_gone(asked) {
            out.store_plain(UNSEEN); // as if everybody were too far to see it, on every PC
            STATE.effect_policy_gone.fetch_add(1, Ordering::SeqCst);
            return out;
        }
        if !camera.is_null() {
            let mut posrot = OffsetPosRot([0; 0x40]);
            posrot.0[0x10..].copy_from_slice(&effect_posrot_rows().load_plain::<[u8; 0x30]>());
            call_native_get_offset(camera, &mut posrot.0, effect_time(frame), owner);
            let mut translation = [0u8; 16];
            translation.copy_from_slice(&posrot.0[..16]);
            out.store_plain(translation);
            STATE.effect_policy_standin.fetch_add(1, Ordering::SeqCst);
            if pick_rows_ticks() != 0 {
                note(STANDIN_ROW, owner, object::R12, k, Extra::None);
            }
            return out;
        }
    }
    call_native_effect(unused, out, effect_time(frame), owner)
}
