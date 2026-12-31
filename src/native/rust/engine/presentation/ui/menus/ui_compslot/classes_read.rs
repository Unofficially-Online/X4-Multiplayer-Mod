//! An action's class read out of X4's memory (its vtable's RVA), the verdict rows, a component's parent chain and a
//! connection's name.
use x4::guard::{self, Filter};
use x4::{Address, data, image};

use super::c_api;
use super::parts_apply::{DOOR, TRIGGER, is_part};
use super::state::{STATE, bump};
use super::types::{NAME_MAX, SLOT_ONE, SLOT_OTHERS, VerdictRow};
use super::x4_needs::{LASER_TOWER, MATCH_SPEED, NAV_BEACON, RESOURCE_PROBE, SATELLITE, SWITCHABLE};

/// CycleAirlockAction: slot 1 ejects into a spacesuit (X4's own); slots 2..N their own ship's airlock while they walk.
pub const CLASS_AIRLOCK: u32 = data::cycle_airlock_action::global::VTABLE.rva;
/// ControlPositionAction: slot 1 seats X4's player; its own ship's seat was adopted before, another ship's is now.
pub const CLASS_CONTROL: u32 = data::control_position_action::global::VTABLE.rva;
/// ActivateTransporterRoomAction: its execute opens the transporter menu.
pub const CLASS_TRANSPORTER: u32 = data::activate_transporter_room_action::global::VTABLE.rva;
/// TransportPlayerToTargetAction: the transporter menu's command.
pub const CLASS_TRANSPORT: u32 = data::transport_player_to_target_action::global::VTABLE.rva;
/// The TeleportEvent's class: the event X4's TeleportTo posts ("Go to Ship"); no action has it.
pub const CLASS_TELEPORT: u32 = data::teleport_event::global::VTABLE.rva;
/// HackPanelAction: a station's control panel.
pub const CLASS_HACK: u32 = data::hack_panel_action::global::VTABLE.rva;
/// BasicScanAction: the deep scan's start.
pub const CLASS_SCAN: u32 = data::basic_scan_action::global::VTABLE.rva;
/// FirstPersonAction: a person's one action on foot.
pub const CLASS_PERSON: u32 = data::first_person_action::global::VTABLE.rva;
/// CommAction: what a FirstPersonAction holds to talk.
pub const CLASS_COMM: u32 = data::comm_action::global::VTABLE.rva;
/// TriggerBombAction.
pub const CLASS_BOMB_TRIGGER: u32 = data::trigger_bomb_action::global::VTABLE.rva;
/// TriggerAllBombsAction.
pub const CLASS_BOMB_TRIGGER_ALL: u32 = data::trigger_all_bombs_action::global::VTABLE.rva;
/// DefuseBombAction.
pub const CLASS_BOMB_DEFUSE: u32 = data::defuse_bomb_action::global::VTABLE.rva;
/// DetachBombAction.
pub const CLASS_BOMB_DETACH: u32 = data::detach_bomb_action::global::VTABLE.rva;

/// The classes a slot may use (uics_verdicts).
const VERDICTS: [VerdictRow; 19] = [
    VerdictRow { class: CLASS_AIRLOCK, slots: SLOT_ONE | SLOT_OTHERS, name: "CycleAirlockAction" },
    // A slot 2..N: a seat in another ship than its own (c_kept_seat.h).
    VerdictRow { class: CLASS_CONTROL, slots: SLOT_ONE | SLOT_OTHERS, name: "ControlPositionAction" },
    // A slot 2..N: a place only (events_apply::run).
    VerdictRow {
        class: CLASS_TRANSPORT,
        slots: SLOT_ONE | SLOT_OTHERS,
        name: "TransportPlayerToTargetAction",
    },
    // The question's Yes only.
    VerdictRow { class: CLASS_HACK, slots: SLOT_ONE | SLOT_OTHERS, name: "HackPanelAction" },
    // On foot, instant, never the seat.
    VerdictRow { class: CLASS_TELEPORT, slots: SLOT_ONE | SLOT_OTHERS, name: "TeleportPlayerTo" },
    // A placed bomb's menu: as the slot's player.
    VerdictRow { class: CLASS_BOMB_TRIGGER, slots: SLOT_ONE | SLOT_OTHERS, name: "TriggerBombAction" },
    VerdictRow {
        class: CLASS_BOMB_TRIGGER_ALL,
        slots: SLOT_ONE | SLOT_OTHERS,
        name: "TriggerAllBombsAction",
    },
    VerdictRow { class: CLASS_BOMB_DEFUSE, slots: SLOT_ONE | SLOT_OTHERS, name: "DefuseBombAction" },
    VerdictRow { class: CLASS_BOMB_DETACH, slots: SLOT_ONE | SLOT_OTHERS, name: "DetachBombAction" },
    VerdictRow { class: TRIGGER, slots: SLOT_ONE | SLOT_OTHERS, name: "TriggerPartAction" },
    VerdictRow { class: super::crate_open::CRATE, slots: SLOT_ONE | SLOT_OTHERS, name: "OpenCrateAction" },
    VerdictRow {
        class: super::crate_open::LOCKBOX,
        slots: SLOT_ONE | SLOT_OTHERS,
        name: "OpenLockboxAction",
    },
    VerdictRow { class: DOOR, slots: SLOT_ONE | SLOT_OTHERS, name: "OpenDoorAction" },
    VerdictRow { class: LASER_TOWER, slots: SLOT_ONE | SLOT_OTHERS, name: "ToggleLaserTowerAction" },
    VerdictRow { class: NAV_BEACON, slots: SLOT_ONE | SLOT_OTHERS, name: "ToggleNavBeaconAction" },
    VerdictRow { class: RESOURCE_PROBE, slots: SLOT_ONE | SLOT_OTHERS, name: "ToggleResourceProbeAction" },
    VerdictRow { class: SATELLITE, slots: SLOT_ONE | SLOT_OTHERS, name: "ToggleSatelliteAction" },
    VerdictRow { class: SWITCHABLE, slots: SLOT_ONE | SLOT_OTHERS, name: "ToggleSwitchableAction" },
    VerdictRow { class: MATCH_SPEED, slots: SLOT_ONE | SLOT_OTHERS, name: "ToggleMatchSpeedAction" },
];

/// Lockboxes and switches use the normal world check and perform in the acting player's scope.
pub fn slot_performs(class: u32) -> bool {
    is_bomb(class) || class == super::crate_open::LOCKBOX || is_switch(class)
}

/// A device's on and off, or match speed (uics_is_switch).
pub fn is_switch(class: u32) -> bool {
    matches!(class, LASER_TOWER | NAV_BEACON | RESOURCE_PROBE | SATELLITE | SWITCHABLE | MATCH_SPEED)
}

/// The class is one of a placed bomb's four actions (uics_is_bomb).
pub fn is_bomb(class: u32) -> bool {
    class == CLASS_BOMB_TRIGGER
        || class == CLASS_BOMB_TRIGGER_ALL
        || class == CLASS_BOMB_DEFUSE
        || class == CLASS_BOMB_DETACH
}

/// The slots that may use this class, 0 none: its verdict row's bit for this slot (uics_verdict).
pub fn verdict(slot: u32, class: u32) -> u32 {
    if class == 0 || (is_part(class) && c_api::parts_on() == 0) {
        return 0;
    }
    for row in &VERDICTS {
        if row.class == class {
            return row.slots & if slot == 1 { SLOT_ONE } else { SLOT_OTHERS };
        }
    }
    0
}

/// `component` is `ship` or inside it by the parent chain, at most 8 steps (uics_under).
pub fn under(component: Address, ship: Address) -> bool {
    let mut component = component;
    let mut depth = 0;
    while !component.is_null() && !ship.is_null() && depth < 8 {
        if component == ship {
            return true;
        }
        let Some(parent) = component.offset(data::component::PARENT.offset).read::<Address>() else {
            return false;
        };
        component = parent;
        depth += 1;
    }
    false
}

/// The action a container would perform for `index`; NULL unreadable or none (uics_action).
pub fn action(container: Address, index: u32, multi: bool) -> Address {
    if container.is_null() {
        return Address::NULL;
    }
    if multi {
        let Some(begin) =
            container.offset(data::multi_action_container::proposed::ACTIONS_BEGIN.offset).read::<Address>()
        else {
            return Address::NULL;
        };
        let Some(end) =
            container.offset(data::multi_action_container::proposed::ACTIONS_END.offset).read::<Address>()
        else {
            return Address::NULL;
        };
        if begin.is_null() || end < begin || index as usize >= (end.value() - begin.value()) / 8 {
            return Address::NULL;
        }
        return begin.offset(index as usize * 8).read::<Address>().unwrap_or(Address::NULL);
    }
    if index != 0 {
        return Address::NULL;
    }
    container
        .offset(data::single_action_container::proposed::ACTION.offset)
        .read::<Address>()
        .unwrap_or(Address::NULL)
}

/// The class of an action: its vtable's RVA; 0 unreadable or none (uics_action_class).
pub fn action_class(action: Address) -> u32 {
    if action.is_null() {
        return 0;
    }
    let Some(vtable) = action.read::<Address>() else { return 0 };
    let base = c_api::image_base();
    if base.is_null() || vtable < base {
        return 0;
    }
    let rva = image::rva900(vtable.value() - base.value());
    if rva > 0xffff_ffff {
        return 0;
    }
    rva as u32
}

/// The class for a container and index (uics_class).
pub fn class(container: Address, index: u32, multi: i32) -> u32 {
    action_class(action(container, index, multi != 0))
}

/// Single 0, multi 1 by the container's own perform; -1 another kind of container (uics_container_kind).
pub fn container_kind(container: Address) -> i32 {
    if container.is_null() {
        return -1;
    }
    let base = c_api::image_base();
    if base.is_null() {
        return -1;
    }
    let Some(vtable) = container.read::<Address>() else { return -1 };
    if vtable.is_null() {
        return -1;
    }
    let Some(perform) =
        vtable.offset(data::action_container::proposed::slot::PERFORM.offset()).read::<Address>()
    else {
        return -1;
    };
    if perform == image::address_in(base, data::single_action_container::proposed::function::PERFORM.rva) {
        0
    } else if perform
        == image::address_in(base, data::multi_action_container::proposed::function::PERFORM.rva)
    {
        1
    } else {
        -1
    }
}

/// The component is a zone: the transporter menu's spacesuit target (uics_is_zone).
pub fn is_zone(component: Address) -> bool {
    if component.is_null() {
        return false;
    }
    if let Some(test) = STATE.seams.zone.get() {
        return c_api::zone_test(test, component) != 0;
    }
    match guard::catch(Filter::AccessViolation, || {
        c_api::is_class(
            component,
            data::zone::CLASS_ZONE as i32,
            data::component::slot::IS_CLASS.offset() as u32,
        )
    }) {
        Ok(zone) => zone != 0,
        Err(_) => {
            bump(&STATE.counts.faults);
            false
        }
    }
}

/// A connection's name read into `name`: its length; 0 unreadable, empty or longer than an event carries.
pub fn name(from: Address, name: &mut [u8; NAME_MAX + 1]) -> usize {
    let mut length = 0;
    while !from.is_null() && length <= NAME_MAX {
        let Some(c) = from.offset(length).read::<u8>() else { return 0 };
        name[length] = c;
        if c == 0 {
            return length;
        }
        length += 1;
    }
    0
}
