//! Where a docked ship stands for its trade's traffic (C's rc_trade_place, stubs 103..105 in place of 0x7d3030). The
//! drones of a trade fly between two places X4 works out once, when the trade starts, and keeps. For a docked ship X4
//! asks where it will be when its ride into the bay is over, and takes the ride's length and the platform's movement
//! from the platform as it stands at this moment, which two PCs need not have alike. Here: the bay's place with the platform at rest, the very end X4 gives the ride itself, from the parents'
//! places alone, so equal on every PC.
use x4::data::{component, docking_bay};
use x4::{Address, Ordering};

use super::c_api::{
    call_bay_place, call_native_trade_place, class_test, pick_rows_ticks, policy, stub_count, world_key,
};
use super::pick_rows_log::{Extra, note};
use super::state::STATE;
use super::transform_compute::forward;
use super::transform_get::{PosRot, thread_time, transform_in};
use super::types::{call, object};
use super::world_watch::world_gone;

/// The policy row's sites: X4's place, ours, and how far the platform is from its rest (in the bay's own frame).
const X4_ROW: u32 = 0x120;
/// The row of our place.
const REST_ROW: u32 = 0x121;
/// The row of the platform's movement.
const MOVED_ROW: u32 = 0x122;
/// X4's answer counts as another place from here on, squared metres (1 cm).
const APART: f32 = 1.0e-4;

/// The ship's portable key and the twelve floats of a place (no fourth column) as one word (C's rc_place_hash).
fn hash(key: u64, place: &[f32; 16]) -> u64 {
    let mut h = key ^ 0xcbf2_9ce4_8422_2325;
    for (i, value) in place.iter().enumerate() {
        if i & 3 != 3 {
            h = (h ^ u64::from(value.to_bits())).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

/// The bay `ship` stands in (its parent, when X4 calls that a docking bay), else NULL.
fn bay_of(ship: Address) -> Address {
    let bay = Address::new(ship.offset(component::PARENT.offset).load_plain::<usize>());
    match bay.component().and_then(|c| c.is_class_fn()) {
        Some(is_class) if class_test(is_class, bay, docking_bay::proposed::CLASS_DOCKING_BAY) => bay,
        _ => Address::NULL,
    }
}

/// The first three floats of `a` minus those of `b`.
fn minus(a: &[f32; 16], b: &[f32; 16]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// X4's 0x7d3030(ship, out, space): X4's answer, then for a ship in a bay the bay's place at rest over it. Counts how
/// often X4's was elsewhere and sums both (any order of the calls): X4's sum may differ between two PCs, ours must not.
pub fn trade_place(stub: u32, ship: Address, out: Address, space: Address) {
    stub_count(stub);
    call_native_trade_place(stub, ship, out, space);
    if policy() == 0 || world_gone() || ship.is_null() || out.is_null() || space.is_null() {
        return;
    }
    let bay = bay_of(ship);
    if bay.is_null() {
        return;
    }
    let now = thread_time();
    let mut rest = PosRot::default();
    call_bay_place(bay, &mut rest.m, ship, false, now);
    let place = forward(&rest.m, &transform_in(bay, now, space).m);
    let x4 = out.load_plain::<[f32; 16]>();
    let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let mut class = 0;
    let key = if runtime != 0 { world_key(runtime, &mut class) } else { 0 };
    let d = minus(&x4, &place);
    STATE.trade_bays.fetch_add(1, Ordering::SeqCst);
    let near = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= APART;
    if !near {
        STATE.trade_apart.fetch_add(1, Ordering::SeqCst);
    }
    STATE.trade_x4.fetch_add(hash(key, &x4) as i64, Ordering::SeqCst);
    STATE.trade_rest.fetch_add(hash(key, &place) as i64, Ordering::SeqCst);
    if pick_rows_ticks() != 0 {
        let mut moved = PosRot::default();
        call_bay_place(bay, &mut moved.m, ship, true, now);
        let which = (stub - call::TRADE_PLACE) as i32;
        note(X4_ROW, ship, object::R12, which, Extra::Position([x4[0], x4[1], x4[2]]));
        note(REST_ROW, ship, object::R12, which, Extra::Position([place[0], place[1], place[2]]));
        note(MOVED_ROW, bay, object::R12, which, Extra::Position(minus(&moved.m, &rest.m)));
    }
    out.store_plain(place);
}
