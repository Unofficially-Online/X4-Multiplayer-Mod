//! The policy's stand-in for an object (C's rc_object_k, rc_object_two, rc_k_cluster_of): the stand-in whose view
//! point is in the object's Sector; when two or more active stand-ins share that Sector, the nearest one to the
//! object using deterministic simulation / latched transforms (ties broken by lowest stand-in index k). Asked on
//! X4's pass threads by the policy thunks and the traffic hooks for every object they place: the hot path. The
//! object is live in X4's caller, which walks the same fields itself, so its parents are read by plain loads as C
//! reads them. One deviation: IsClass's vtable pointer is read guarded (the core's is_class_fn_live), so an
//! unreadable object answers 0 where C's plain load would fault.
use x4::data::{camera, component, traffic_object};
use x4::{Address, Ordering};

use super::c_api::{class_test, policy, view_sector58, vp2_cluster, vp2_sector};
use super::slots_locate::{k_manager_camera, manager_camera, manager2_camera};
use super::state::STATE;
use super::transform_get::{thread_time, transform_in};
use super::types::{STANDINS, object};
use super::world_watch::standin;

/// Parents walked up to the Sector before the walk gives up.
const SECTOR_DEPTH: u32 = 17;

/// Where the walk starts: the object, or for a mass traffic object its zone/owner (+0x108, else +0x100).
pub fn walk_start(object: Address, kind: u32) -> Address {
    if kind != object::R12_TRAFFIC {
        return object;
    }
    let zone = object.offset(traffic_object::proposed::ZONE).load_plain::<usize>();
    if zone != 0 {
        Address::new(zone)
    } else {
        Address::new(object.offset(traffic_object::proposed::ZONE_FALLBACK).load_plain::<usize>())
    }
}

/// Stand-in k's Sector value (class 0x58): view point 1 for 0, view point 2 for 1, extra stand-in k for 2..7.
fn standin_sector(k: usize) -> usize {
    match k {
        0 => view_sector58().value(),
        1 => vp2_sector().value(),
        _ => STATE.k_sector.at(k).value(),
    }
}

/// The stand-in for the object's Sector: 0..7. Fast-paths with zero transform calls when 0 or 1 active stand-in
/// matches the object's Sector (or all matching stand-ins share the same anchor); when 2+ distinct stand-ins share
/// the Sector, selects the nearest one at the thread's game time with exact tie-breaking by lowest index k.
pub fn object_k(object: Address, kind: u32) -> i32 {
    if object.is_null() || policy() == 0 {
        return 0;
    }
    let cam0 = standin(manager_camera());
    let cam1 = standin(manager2_camera());
    if cam0.is_null() || cam1.is_null() {
        return 0;
    }
    let more = STATE.more.load(Ordering::Relaxed);
    if vp2_sector().is_null() && more <= 0 {
        return 0;
    }
    let start = walk_start(object, kind);
    if start.is_null() {
        return 0;
    }
    let Some(sector) = find_sector(start) else {
        return 0;
    };
    let count = 2usize.saturating_add(more.max(0) as usize).min(STANDINS);
    let mut matches = [0i32; STANDINS];
    let mut anchors = [Address::NULL; STANDINS];
    let mut n = 0usize;
    let sector_val = sector.value();
    for k in 0..count {
        if standin_sector(k) != sector_val {
            continue;
        }
        let cam = match k {
            0 => cam0,
            1 => cam1,
            _ => standin(k_manager_camera(k as u32)),
        };
        if cam.is_null() {
            continue;
        }
        matches[n] = k as i32;
        anchors[n] = Address::new(cam.offset(camera::ANCHOR).load_plain::<usize>());
        n += 1;
    }
    if n == 0 {
        return 0;
    }
    if n == 1 {
        return matches[0];
    }
    if !anchors[1..n].iter().any(|&a| !a.is_null() && a != anchors[0]) {
        return matches[0];
    }
    let now = thread_time();
    let obj_pos = if start == sector {
        [0.0f32; 3]
    } else {
        let m = transform_in(start, now, sector).m;
        [m[0], m[1], m[2]]
    };
    if !obj_pos[0].is_finite() || !obj_pos[1].is_finite() || !obj_pos[2].is_finite() {
        return matches[0];
    }
    let mut positions = [(0i32, [0.0f32; 3]); STANDINS];
    let mut pos_count = 0usize;
    for i in 0..n {
        if anchors[i].is_null() {
            continue;
        }
        let m = transform_in(anchors[i], now, sector).m;
        positions[pos_count] = (matches[i], [m[0], m[1], m[2]]);
        pos_count += 1;
    }
    nearest_standin(matches[0], obj_pos, &positions[..pos_count])
}

/// Walk `start` up +0x70 to its Sector (class 0x58), bounded by `SECTOR_DEPTH`.
fn find_sector(start: Address) -> Option<Address> {
    let mut at = start;
    let mut depth = 0;
    while !at.is_null() && depth < SECTOR_DEPTH {
        let is_class = at.component().and_then(|c| c.is_class_fn_live())?;
        if class_test(is_class, at, component::CLASS_SECTOR) {
            return Some(at);
        }
        at = Address::new(at.offset(component::PARENT.offset).load_plain::<usize>());
        depth += 1;
    }
    None
}

/// Pure nearest-standin selector in a shared Sector: picks the candidate with smallest finite squared distance to
/// `object_pos`, breaking exact ties in favor of the earlier candidate (lowest `k`), falling back to `default_k`.
fn nearest_standin(default_k: i32, object_pos: [f32; 3], candidates: &[(i32, [f32; 3])]) -> i32 {
    if !object_pos[0].is_finite() || !object_pos[1].is_finite() || !object_pos[2].is_finite() {
        return default_k;
    }
    let mut best_k = default_k;
    let mut best_d2 = 0.0f32;
    let mut have_best = false;
    for &(k, vp_pos) in candidates {
        let dx = vp_pos[0] - object_pos[0];
        let dy = vp_pos[1] - object_pos[1];
        let dz = vp_pos[2] - object_pos[2];
        let d2 = dx * dx + dy * dy + dz * dz;
        if !d2.is_finite() {
            continue;
        }
        if !have_best || d2 < best_d2 {
            best_d2 = d2;
            best_k = k;
            have_best = true;
        }
    }
    best_k
}

/// The object is served by a stand-in other than view point 1's.
pub fn object_two(object: Address, kind: u32) -> bool {
    object_k(object, kind) != 0
}

/// Stand-in k's Cluster: view point 2's for 1, stand-in k's below STANDINS, NULL beyond.
pub fn k_cluster_of(k: u32) -> Address {
    if k == 1 {
        return Address::new(vp2_cluster().value());
    }
    if (k as usize) < STANDINS { Address::new(STATE.k_cluster.at(k as usize).value()) } else { Address::NULL }
}

#[cfg(test)]
mod tests {
    use super::nearest_standin;

    /// Two players 38.3 km apart in the same Sector (live report R-UKJT): objects near P1 pick 0, objects near P2 pick 1.
    #[test]
    fn same_sector_nearest_picks_closer_player_at_38km() {
        let p1 = [79178.0f32, 2222.0, 39055.0];
        let p2 = [116853.0f32, 1387.0, 32078.0];
        let candidates = [(0, p1), (1, p2)];

        // Station near Player 1 -> stand-in 0.
        assert_eq!(nearest_standin(0, [80000.0, 2200.0, 39100.0], &candidates), 0);
        // ARG Gewuerzplantage I near Player 2 (38.3 km from P1) -> stand-in 1.
        assert_eq!(nearest_standin(0, [116500.0, 1400.0, 32000.0], &candidates), 1);
    }

    /// Three players sharing a Sector (or P1 + P2 in Sector A with P3 in Sector B -> stand-ins 0 and 2 in Sector A).
    #[test]
    fn same_sector_three_players_and_sparse_indices() {
        let candidates = [(0, [0.0, 0.0, 0.0]), (2, [40000.0, 0.0, 0.0]), (5, [80000.0, 0.0, 0.0])];
        assert_eq!(nearest_standin(0, [5000.0, 0.0, 0.0], &candidates), 0);
        assert_eq!(nearest_standin(0, [39000.0, 100.0, 0.0], &candidates), 2);
        assert_eq!(nearest_standin(0, [79000.0, -50.0, 200.0], &candidates), 5);
    }

    /// Equal squared distance deterministically picks the lower stand-in index k.
    #[test]
    fn tie_breaking_is_deterministic_by_lowest_k() {
        let candidates = [(0, [0.0, 0.0, 0.0]), (1, [1000.0, 0.0, 0.0]), (2, [2000.0, 0.0, 0.0])];
        assert_eq!(nearest_standin(0, [500.0, 0.0, 0.0], &candidates), 0);
        assert_eq!(nearest_standin(0, [1500.0, 0.0, 0.0], &candidates), 1);
    }

    /// Non-finite object or candidate coordinates fall back cleanly without poisoning the choice.
    #[test]
    fn non_finite_coordinates_fall_back_safely() {
        let candidates = [(0, [f32::NAN, 0.0, 0.0]), (1, [100.0, 0.0, 0.0])];
        assert_eq!(nearest_standin(0, [100.0, 0.0, 0.0], &candidates), 1);
        assert_eq!(nearest_standin(0, [f32::NAN, 0.0, 0.0], &[(0, [0.0; 3]), (1, [1.0, 0.0, 0.0])]), 0);
        assert_eq!(nearest_standin(0, [0.0; 3], &[(0, [f32::INFINITY, 0.0, 0.0])]), 0);
    }
}
