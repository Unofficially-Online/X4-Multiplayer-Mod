//! What a STEER record carries of a steering model and its behaviours: the steering model's step state and
//! each behaviour's constructor fields (x4 facts; C's tables join_steer_ranges and join_steer_classes), and
//! the counts the shape check derives from them (C's join_steer_bytes, join_steer_class_of).
use x4::data::{
    attack_run_steering_behaviour, big_fight_behaviour, boarding_pod_behaviour,
    broadside_capital_combat_steering_behaviour, chase_behaviour, close_to_object_steering_behaviour,
    crazy_ivan_behaviour, development_steering_behaviour, dock_behaviour, dogfight_behaviour1,
    dogfight_behaviour2, drone_attach_behaviour, drone_launch_behaviour, evasive_loop_behaviour,
    evasive_random_steering_behaviour, evasive_roll_steering_behaviour, evasive_simple_steering_behaviour,
    evasive_spiral_steering_behaviour, follow_behaviour, frontal_capital_combat_steering_behaviour,
    full_loop_behaviour, gain_distance_behaviour, generic_steering_behaviour,
    guided_missile_steering_behaviour, half_loop_behaviour, hard_braking_behaviour, highspeed_dock_behaviour,
    keep_in_range_capital_combat_steering_behaviour, khaak_behaviour, laser_tower_behaviour,
    left_broadside_capital_combat_steering_behaviour, mine_steering_behaviour, mining_behaviour,
    observe_behaviour, parallel_path_steering_behaviour, pickup_behaviour, player_auto_pilot_behaviour,
    player_auto_pilot_behaviour2, racing_steering_behaviour,
    right_broadside_capital_combat_steering_behaviour, roll_clockwise_behaviour,
    roll_counter_clockwise_behaviour, run_away_behaviour, spiral_behaviour, steer_clear_behaviour,
    steering_flight_control_model, swarm_drone_behaviour, undock_behaviour,
};
use x4::facts::Global;

use super::records::{SteerClass, SteerRange};

/// STEERPT's points: ROUTE point records with list 2 (C's JOIN_STEER_LIST).
pub const STEER_LIST: u16 = 2;
/// The model's carried ranges (C's JOIN_STEER_NRANGES).
pub const STEER_NRANGES: usize = 14;
/// The behaviour classes this build knows (C's JOIN_STEER_NCLASSES).
pub const STEER_NCLASSES: usize = 47;

/// join_steer_bytes: the carried bytes of these ranges (a vector range carries 12 of each 16).
pub fn steer_bytes(ranges: &[SteerRange]) -> u32 {
    ranges
        .iter()
        .map(|r| if r.vectors != 0 { u32::from(r.len) / 16 * 12 } else { u32::from(r.len) })
        .fold(0u32, u32::wrapping_add)
}

/// An object byte's place among the carried bytes of these ranges; -1 not carried (C's join_steer_place).
pub fn place(ranges: &[SteerRange], at: u32) -> i32 {
    let mut o = 0u32;
    for r in ranges {
        let (from, len) = (u32::from(r.at), u32::from(r.len));
        if at >= from && at < from + len {
            let k = at - from;
            return match (r.vectors != 0, k % 16 < 12) {
                (false, _) => (o + k) as i32,
                (true, true) => (o + k / 16 * 12 + k % 16) as i32,
                (true, false) => -1,
            };
        }
        o += if r.vectors != 0 { len / 16 * 12 } else { len };
    }
    -1
}

/// The most ranges a behaviour carries (C's join_steer_class.r).
const CLASS_RANGES: usize = 6;
/// No range.
const NO_RANGE: SteerRange = SteerRange { at: 0, len: 0, vectors: 0 };

/// A facts row {offset, size, vectors} as a carried range.
const fn range(row: (u32, u32, u8)) -> SteerRange {
    SteerRange { at: row.0 as u16, len: row.1 as u16, vectors: row.2 }
}

/// A behaviour class: its vtable and the fields its constructor writes.
const fn class(vtable: Global, rows: &[(u32, u32, u8)]) -> SteerClass {
    let mut r = [NO_RANGE; CLASS_RANGES];
    let mut i = 0;
    while i < rows.len() {
        r[i] = range(rows[i]);
        i += 1;
    }
    SteerClass { vtable: vtable.rva, n: rows.len() as u32, r }
}

/// The model's carried ranges (C's join_steer_ranges): the steering step's state.
const RANGES: [SteerRange; STEER_NRANGES] = {
    let rows = steering_flight_control_model::proposed::STEP_STATE;
    let mut out = [NO_RANGE; STEER_NRANGES];
    let mut i = 0;
    while i < STEER_NRANGES {
        out[i] = range(rows[i]);
        i += 1;
    }
    out
};

/// The behaviour classes and the fields each one's constructor writes (C's join_steer_classes, in its order): every
/// kind X4's factory makes, but the two of a docking path (UNDK carries them).
const CLASSES: [SteerClass; STEER_NCLASSES] = [
    class(
        generic_steering_behaviour::global::VTABLE,
        &generic_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(dogfight_behaviour1::global::VTABLE, &dogfight_behaviour1::proposed::CONSTRUCTOR_FIELDS),
    class(chase_behaviour::global::VTABLE, &chase_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(gain_distance_behaviour::global::VTABLE, &gain_distance_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(
        evasive_simple_steering_behaviour::global::VTABLE,
        &evasive_simple_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(spiral_behaviour::global::VTABLE, &spiral_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(dogfight_behaviour2::global::VTABLE, &dogfight_behaviour2::proposed::CONSTRUCTOR_FIELDS),
    class(crazy_ivan_behaviour::global::VTABLE, &crazy_ivan_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(
        evasive_random_steering_behaviour::global::VTABLE,
        &evasive_random_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(
        evasive_spiral_steering_behaviour::global::VTABLE,
        &evasive_spiral_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(
        parallel_path_steering_behaviour::global::VTABLE,
        &parallel_path_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(
        frontal_capital_combat_steering_behaviour::global::VTABLE,
        &frontal_capital_combat_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(mining_behaviour::global::VTABLE, &mining_behaviour::proposed::CONSTRUCTOR_FIELDS),
    // The big ships' attacks: the distance is the constructor's until X4 answers with the turrets' range.
    class(
        keep_in_range_capital_combat_steering_behaviour::global::VTABLE,
        &keep_in_range_capital_combat_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(
        broadside_capital_combat_steering_behaviour::global::VTABLE,
        &broadside_capital_combat_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(
        left_broadside_capital_combat_steering_behaviour::global::VTABLE,
        &left_broadside_capital_combat_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(
        right_broadside_capital_combat_steering_behaviour::global::VTABLE,
        &right_broadside_capital_combat_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(big_fight_behaviour::global::VTABLE, &big_fight_behaviour::proposed::CONSTRUCTOR_FIELDS),
    // The rest of the factory's kinds.
    class(evasive_loop_behaviour::global::VTABLE, &evasive_loop_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(
        evasive_roll_steering_behaviour::global::VTABLE,
        &evasive_roll_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(
        attack_run_steering_behaviour::global::VTABLE,
        &attack_run_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(
        close_to_object_steering_behaviour::global::VTABLE,
        &close_to_object_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(
        development_steering_behaviour::global::VTABLE,
        &development_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(dock_behaviour::global::VTABLE, &dock_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(highspeed_dock_behaviour::global::VTABLE, &highspeed_dock_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(drone_attach_behaviour::global::VTABLE, &drone_attach_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(drone_launch_behaviour::global::VTABLE, &drone_launch_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(follow_behaviour::global::VTABLE, &follow_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(
        guided_missile_steering_behaviour::global::VTABLE,
        &guided_missile_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(half_loop_behaviour::global::VTABLE, &half_loop_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(hard_braking_behaviour::global::VTABLE, &hard_braking_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(khaak_behaviour::global::VTABLE, &khaak_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(laser_tower_behaviour::global::VTABLE, &laser_tower_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(full_loop_behaviour::global::VTABLE, &full_loop_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(mine_steering_behaviour::global::VTABLE, &mine_steering_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(observe_behaviour::global::VTABLE, &observe_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(pickup_behaviour::global::VTABLE, &pickup_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(
        player_auto_pilot_behaviour::global::VTABLE,
        &player_auto_pilot_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(
        player_auto_pilot_behaviour2::global::VTABLE,
        &player_auto_pilot_behaviour2::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(
        racing_steering_behaviour::global::VTABLE,
        &racing_steering_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(roll_clockwise_behaviour::global::VTABLE, &roll_clockwise_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(
        roll_counter_clockwise_behaviour::global::VTABLE,
        &roll_counter_clockwise_behaviour::proposed::CONSTRUCTOR_FIELDS,
    ),
    class(boarding_pod_behaviour::global::VTABLE, &boarding_pod_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(run_away_behaviour::global::VTABLE, &run_away_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(steer_clear_behaviour::global::VTABLE, &steer_clear_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(swarm_drone_behaviour::global::VTABLE, &swarm_drone_behaviour::proposed::CONSTRUCTOR_FIELDS),
    class(undock_behaviour::global::VTABLE, &undock_behaviour::proposed::CONSTRUCTOR_FIELDS),
];

/// The model's carried ranges (C's join_steer_ranges).
pub fn steer_ranges() -> &'static [SteerRange] {
    &RANGES
}

/// The model's carried bytes: join_steer_bytes(join_steer_ranges, JOIN_STEER_NRANGES).
pub fn steer_model_bytes() -> u32 {
    steer_bytes(steer_ranges())
}

/// Find the first matching vtable in the build's behaviour class table.
pub fn class_index(vtable: u32) -> Option<usize> {
    CLASSES.iter().position(|c| c.vtable == vtable)
}

/// Return the class description used to capture, validate and restore this behaviour.
pub fn steer_class_of(vtable: u32) -> Option<SteerClass> {
    let i = class_index(vtable)?;
    Some(CLASSES[i])
}
