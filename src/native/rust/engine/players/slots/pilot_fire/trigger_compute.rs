//! The trigger a slot wants this tick: its record's (the record mode), a schedule (the script mode), or the stock
//! path's captured trigger; with both triggers the secondary one too, and which weapons they fire.
use x4::Address;

use super::c_api;
use super::state::STATE;
use super::types::{
    PRIMARY, SCANNING, SCRIPT_CYCLE_TICKS, SCRIPT_FIRING_TICKS, SCRIPT_SLOT_STAGGER_TICKS, SECONDARY, mode,
};

/// Both triggers fire as in X4: a weapon in the active primary group by the primary one, in the active secondary
/// group by the secondary one. The session's switch, and the UI replay's families that carry the secondary trigger
/// and the groups (pfire_both).
pub fn both() -> bool {
    STATE.both_on.get() != 0 && c_api::replay_weapons() && c_api::replay_missiles()
}

/// Whether a step's triggers fire a weapon of these groups. As X4's player (0x7e8bc0): in the long-range scan mode a
/// weapon of the secondary group is silent, whatever the primary trigger does (pfire_group_wants).
pub fn group_wants(groups: u8, triggers: u8) -> u8 {
    if !both() {
        return triggers & PRIMARY;
    }
    if triggers & SCANNING != 0 && groups & SECONDARY != 0 {
        return 0;
    }
    u8::from(triggers & groups & (PRIMARY | SECONDARY) != 0)
}

/// Slot `slot`'s triggers at `tick`: the primary one as `wanted` has it, and with both triggers the record's
/// secondary one and the scan mode (pfire_triggers).
pub fn triggers(slot_record: Address, slot: u32, tick: u64) -> u8 {
    let mut held = if wanted(slot_record, slot, tick) != 0 { PRIMARY } else { 0 };
    if !both() || STATE.mode.get() != mode::RECORD || c_api::slot_silent(slot, tick) {
        return held;
    }
    if c_api::stock_fire_tick(slot - 1) == tick && c_api::stock_fire2_on(slot - 1) {
        held |= SECONDARY;
    }
    if c_api::scan_long_on(slot) { held | SCANNING } else { held }
}

/// The trigger slot `slot` (1-based; `slot_record` its pilot_slot) wants at `tick`: 1 or 0 (pfire_wanted).
pub fn wanted(slot_record: Address, slot: u32, tick: u64) -> u8 {
    if c_api::slot_silent(slot, tick) {
        return 0; // absent (hot join): no trigger before its first record
    }
    if STATE.mode.get() == mode::SCRIPT {
        let mask = STATE.script_mask.get();
        let fires = mask == 0 || (mask >> (slot - 1)) & 1 != 0;
        return u8::from(
            fires && tick >= c_api::pilot_start() && {
                // C's unsigned slot * 7 (32 bits), then the 64-bit sum
                let stagger = u64::from(slot.wrapping_mul(SCRIPT_SLOT_STAGGER_TICKS));
                tick.wrapping_sub(c_api::pilot_start()).wrapping_add(stagger) % SCRIPT_CYCLE_TICKS
                    < SCRIPT_FIRING_TICKS
            },
        );
    }
    if c_api::stock_slot(slot) {
        return u8::from(c_api::stock_fire_tick(slot - 1) == tick && c_api::stock_fire_on(slot - 1));
    }
    u8::from(
        c_api::slot_driving(slot_record)
            && c_api::slot_fire_button(slot_record)
            && !c_api::slot_travel(slot_record),
    )
}
