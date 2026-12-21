//! The pins: X4's camera code the walk camera relies on, and the three link classes' vtable slots, as studied.
use x4::data::{
    camera, camera_movement_controller as link, cockpit_head_camera_movement_controller as head,
    first_person_controller, lib, player, player_controller, shaking_camera_movement_controller as shake,
    ui_anchor_camera_movement_controller, ui_anchor_controller,
};
use x4::facts::{Function, Global, Slot};
use x4::{Address, image};

use super::c_api;
use super::state::{STATE, TRANSLATION_VTABLE};

/// 9.00 RVA of `U::TranslationCameraMovementController` vtable (mapped to `0x2bae990` on 634655).
const TRANSLATION_VTABLE_RVA: u32 = 0x2bae460;
/// 9.00 RVA of `U::TranslationCameraMovementController` slot 49 (`Pose`, mapped to `0x989b30` on 634655).
const TRANSLATION_POSE_RVA: u32 = 0x989a10;
/// 9.00 RVA of `U::TranslationCameraMovementController` slot 54 (`Finished`, mapped to `0x977e00` on 634655).
const TRANSLATION_FINISHED_RVA: u32 = 0x977ce0;

/// The pinned functions in C's order (pwcam_pin_table); fpc_base patches one of them, so the hash sees X4's bytes.
static PINS: [&Function; 14] = [
    &camera::proposed::pin::GET_OFFSET,
    &camera::proposed::pin::ZOOM,
    &camera::proposed::function::UNLINK_CONTROLLER,
    &player_controller::proposed::pin::REMOVE_HEAD_LINK,
    &camera::proposed::function::HAS_ANIMATION_CONTROLLER,
    &player::proposed::function::IS_SEATED,
    &ui_anchor_camera_movement_controller::proposed::pin::IS_OF_CLASS,
    &head::proposed::pin::IS_OF_CLASS,
    &first_person_controller::proposed::pin::COPY_CAMERA_BASE,
    &ui_anchor_controller::proposed::pin::UPDATE,
    &shake::proposed::pin::IS_OF_CLASS,
    &camera::proposed::function::RENDER,
    &shake::proposed::pin::FINISHED,
    &link::proposed::pin::DETACH,
];

/// Whether the image's `vtable` holds `function` in `slot` (C's `vt[slot] != X4P(rva)`, a plain load).
fn slot_holds(vtable: &Global, slot: Slot, function: &Function) -> bool {
    let entry = image::address(vtable.rva).offset(slot.offset()).load_plain::<usize>();
    entry == image::address(function.rva).value()
}

/// Every pin and slot matches; then X4's detach and the three vtables are kept. A miss names its RVA in
/// pin_failed_rva (pwcam_pins, the probe of gate.pilot_present_walk_camera / _seat_camera).
pub fn pins() -> bool {
    STATE.foreign.set(c_api::patched_offset() != 0);
    for function in PINS {
        if !c_api::pin_hash(function) {
            c_api::set_pin_failed_rva(function.rva);
            return false;
        }
    }
    let anchor_vtable = &ui_anchor_camera_movement_controller::global::VTABLE;
    let head_vtable = &head::global::VTABLE;
    let shake_vtable = &shake::global::VTABLE;
    let is_of_class = link::slot::IS_OF_CLASS;
    let pose = link::proposed::slot::POSE;
    if !slot_holds(
        anchor_vtable,
        is_of_class,
        &ui_anchor_camera_movement_controller::proposed::pin::IS_OF_CLASS,
    ) || !slot_holds(head_vtable, is_of_class, &head::proposed::pin::IS_OF_CLASS)
        || !slot_holds(shake_vtable, is_of_class, &shake::proposed::pin::IS_OF_CLASS)
        || !slot_holds(anchor_vtable, pose, &link::proposed::function::POSE)
        || !slot_holds(head_vtable, pose, &link::proposed::function::POSE)
        || !slot_holds(shake_vtable, pose, &link::proposed::function::POSE)
    {
        c_api::set_pin_failed_rva(anchor_vtable.rva);
        return false;
    }
    let finished = link::slot::FINISHED;
    let never = &lib::proposed::pin::RETURN_FALSE;
    if !slot_holds(anchor_vtable, finished, never)
        || !slot_holds(head_vtable, finished, never)
        || !slot_holds(shake_vtable, finished, &shake::proposed::pin::FINISHED)
        || !x4::pin_ok(never)
    {
        c_api::set_pin_failed_rva(shake_vtable.rva);
        return false;
    }
    STATE.detach.set(c_api::image_detach());
    STATE.vtables.set([
        image::address(anchor_vtable.rva),
        image::address(head_vtable.rva),
        image::address(shake_vtable.rva),
    ]);
    // Also recognize U::TranslationCameraMovementController (combat hit camera jolt from 0xd7a63e)
    // when its vtable and Pose/Finished slots match the running image.
    let trans_vt = if image::mapped(TRANSLATION_VTABLE_RVA)
        && image::mapped(TRANSLATION_POSE_RVA)
        && image::mapped(TRANSLATION_FINISHED_RVA)
    {
        let vt = image::address(TRANSLATION_VTABLE_RVA);
        let pose_entry = vt.offset(pose.offset()).read::<usize>();
        let fin_entry = vt.offset(finished.offset()).read::<usize>();
        if pose_entry == Some(image::address(TRANSLATION_POSE_RVA).value())
            && fin_entry == Some(image::address(TRANSLATION_FINISHED_RVA).value())
        {
            vt
        } else {
            Address::NULL
        }
    } else {
        Address::NULL
    };
    TRANSLATION_VTABLE.set(trans_vt);
    true
}
