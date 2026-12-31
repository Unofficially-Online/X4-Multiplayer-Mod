//! What the scripts of an owned sector do that reaches beyond it and that nobody tells the other PCs: how often each
//! such action came, in which step first, and which script did it then (`firsts`). For the row of a test.
//! An action of an interrupt handler is counted before X4 throws its dice for it (`chance`): that number is a bound.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::{exec_state, script_node};
use x4::{Address, Row, gate};

use super::firsts::Firsts;
use super::{takers, trade};
use crate::determinism::scripts::md::script_rng;

/// X4's numbers of the actions that are counted, in rising order.
const ACTIONS: [u16; 77] = [
    0x65a, // activate_job_ship_orders
    0x660, // activate_waiting_job_ship
    0x661, // set_job_ship_mainsector
    0x669, // add_build_to_construct_ship
    0x67e, // add_faction_relation
    0x680, // add_inventory
    0x6a2, // add_tradeware
    0x6a3, // add_units
    0x6ae, // apply_loadout
    0x6b0, // assign_control_entity
    0x6b1, // assign_construction_vessel
    0x6b7, // deploy_construction_vessel
    0x6b8, // disengage_construction_vessel
    0x6ba, // attach_object_to_target
    0x6d5, // clear_buildanchor
    0x6e4, // collect_unit
    0x6ef, // create_control_entity
    0x6ff, // create_npc_from_template
    0x700, // create_npc_template
    0x70b, // create_replacement_subordinates
    0x710, // create_ship
    0x715, // create_trade_offer
    0x731, // drop_cargo
    0x732, // drop_illegal_cargo
    0x733, // drop_illegal_inventory
    0x741, // execute_custom_trade
    0x742, // execute_recyclable_trade
    0x7cb, // launch_lasertower
    0x7cc, // launch_mine
    0x7cd, // launch_navbeacon
    0x7ce, // launch_resourceprobe
    0x7cf, // launch_satellite
    0x7f3, // organise_job_ship_subordinates
    0x7f9, // pickup_target
    0x805, // reinstate_fleet_ship
    0x80a, // release_detached_subordinate_group
    0x80f, // remove_npc_template
    0x810, // remove_ammo
    0x81f, // remove_docking_request
    0x82c, // remove_object_account
    0x838, // remove_trade_offer
    0x83a, // remove_tradeware
    0x83b, // remove_undocking_request
    0x843, // report_illegal_activity
    0x846, // request_docking
    0x847, // request_docking_at_dock
    0x848, // request_gate
    0x849, // request_job_ship
    0x84d, // request_store_ship
    0x84e, // request_undocking
    0x855, // reset_relation_boost
    0x85f, // restore_object
    0x862, // reward_player
    0x878, // set_buildanchor
    0x8dc, // set_loadout_level
    0x8e7, // set_object_active
    0x8f2, // set_object_radar_visible
    0x8f6, // set_subordinate_group_assignment
    0x8f7, // set_subordinate_group_protected_position
    0x8f8, // set_subordinate_group_protected_sector
    0x8fa, // set_object_hacked
    0x8fc, // set_object_hull
    0x910, // set_ship_expiration_time
    0x916, // set_room_locked
    0x91b, // set_requested_job_ship_timeout
    0x91c, // set_owner
    0x923, // set_region_object_persistence
    0x924, // set_relation_boost
    0x93f, // set_tradeoffers_enabled
    0x95a, // speak
    0x973, // store_trade_offer_snapshot
    0x979, // teleport_player
    0x97d, // transfer_money
    0x97e, // transfer_people
    0x98e, // update_trade
    0x9c9, // add_mad_score
    0x9ca, // reduce_mad_score
];

/// Bit n: X4's action n is one of `ACTIONS`. Asked for every action of every script.
const IS_COUNTED: [u64; 64] = {
    let mut bits = [0; 64];
    let mut i = 0;
    while i < ACTIONS.len() {
        assert!(i == 0 || ACTIONS[i - 1] < ACTIONS[i]);
        bits[ACTIONS[i] as usize / 64] |= 1 << (ACTIONS[i] % 64);
        i += 1;
    }
    bits
};

/// This session's.
static DEEDS: Firsts<{ ACTIONS.len() }> = Firsts::new();

/// The number of the action a script began last.
static LAST: AtomicU32 = AtomicU32::new(0);

/// Another session begins.
pub(super) fn forget() {
    DEEDS.forget();
    LAST.store(0, Relaxed);
}

/// The number of X4's action a script began last: whose work X4 is at now. For a test's lines alone (`looks::flight_seen`).
pub(super) fn last() -> u32 {
    LAST.load(Relaxed)
}

/// X4's action `number` is one of `ACTIONS`.
pub(super) fn is_counted(number: u32) -> bool {
    let word = IS_COUNTED.get(number as usize / 64);
    word.is_some_and(|word| word >> (number % 64) & 1 == 1)
}

/// A script is about to do the action `node`.
pub(crate) fn begins(node: Opaque) {
    if super::requested() {
        count(Address::new(node.value()));
    }
}

/// An interrupt handler is about to do the next action of `exec`, if its dice say so.
pub(crate) fn step_begins(exec: Opaque) {
    if !super::requested() {
        return;
    }
    let exec = Address::new(exec.value());
    let program = exec.offset(exec_state::PROGRAM).load_plain::<Address>();
    let nodes = program.load_plain::<Address>();
    let next = exec.offset(exec_state::PROGRAM_COUNTER).load_plain::<usize>();
    count(nodes.offset(next * size_of::<Address>()).load_plain::<Address>());
}

/// Count the action at `node`, when it is one of those and a script of an owned sector does it. `takers` looks at each, too.
fn count(node: Address) {
    let number = node.offset(script_node::proposed::TYPE).load_plain::<u32>();
    LAST.store(number, Relaxed);
    takers::begins(number);
    if is_counted(number) && !trade::muted() && trade::script().is_some() {
        DEEDS.add(number, gate::tick(), script_rng::running_name);
    }
}

/// Its part of the row.
pub(crate) fn fields(row: &mut Row<'_>) {
    DEEDS.show(row, ["sown_dd_n", "sown_dd"]);
}
