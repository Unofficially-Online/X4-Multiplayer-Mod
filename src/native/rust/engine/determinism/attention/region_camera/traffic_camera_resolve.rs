//! The policy's mass traffic hooks that place things around a camera (C's rc_camera_k, rc_is_camera2,
//! rc_standin_k, rc_zone_test, rc_lane_camera, rc_traffic_rel): for every stand-in camera (view point 1..8) and for
//! the Mass Traffic simulation 0x3dde10 calls (UpdateObject, MemberGetPlace, BuildLanes), the answer comes from the
//! simulation's transforms (and the MoveWorker's latched pose copy for view points), never from published component
//! view caches; for any other camera or when policy is off, X4 answers. X4's traffic pass threads call them through
//! the call stubs.
use core::cmp::Ordering as CmpOrdering;
use x4::data::{camera, class_id, component};
use x4::{Address, Ordering};

use super::ancestors_find::ancestor;
use super::c_api::{
    call_mt_rbtree_rebalance, call_mt_wp_alloc, call_mt_wp_construct, call_native_lane_camera,
    call_native_mt_wp_emplace, call_native_mt_wp_filter, call_native_traffic_rel, call_native_zone_test,
    k_cameras, page, pick_rows_ticks, policy, stub_count, view_sector,
};
use super::object_standin_resolve::k_cluster_of;
use super::pick_rows_log::{Extra, note};
use super::state::STATE;
use super::transform_compute::{forward, relative};
use super::transform_get::{thread_time, transform_in};
use super::types::{CAMERA_SIZE, MtEmplaceResult, STANDINS, call, object};
use super::world_watch::world_gone;

/// The policy row's site of the zone test.
const ZONE_TEST_ROW: u32 = 0x103;
/// The policy row's site of the lane camera.
const LANE_CAMERA_ROW: u32 = 0x104;

/// The stand-in a camera of our page belongs to (either of its pair): 1..7, 0 for view point 1's or any other.
pub fn camera_k(standin: Address) -> i32 {
    let page = page();
    if page.is_null() || standin.is_null() {
        return 0;
    }
    for k in 1..STANDINS as u32 {
        let first = page.offset(k_cameras(k) as usize);
        if standin == first || standin == first.offset(CAMERA_SIZE) {
            let more = STATE.more.load(Ordering::Relaxed);
            return if k == 1 || (k as i32) < 2 + more { k as i32 } else { 0 };
        }
    }
    0
}

/// A stand-in camera other than view point 1's.
pub fn is_camera2(standin: Address) -> bool {
    camera_k(standin) != 0
}

/// The stand-in index 0..7 a camera of our page belongs to (either buffer of its pair); None for any other camera.
pub fn standin_k(standin: Address) -> Option<u32> {
    let mut offsets = [0u32; STANDINS];
    for (k, slot) in offsets.iter_mut().enumerate() {
        *slot = k_cameras(k as u32);
    }
    classify_standin(page(), standin, &offsets, STATE.more.load(Ordering::Relaxed))
}

/// Pure helper selecting the stand-in index 0..7 from a page base, camera offsets, active extra count and pointer.
fn classify_standin(page: Address, standin: Address, offsets: &[u32; STANDINS], more: i32) -> Option<u32> {
    if page.is_null() || standin.is_null() {
        return None;
    }
    for (k, &off) in offsets.iter().enumerate() {
        let first = page.offset(off as usize);
        if standin == first || standin == first.offset(CAMERA_SIZE) {
            return if k <= 1 || (k as i32) < 2 + more { Some(k as u32) } else { None };
        }
    }
    None
}

/// The view point a stand-in camera is anchored at (its anchor word, as rc_write_camera wrote it).
fn anchor_of(standin: Address) -> Address {
    Address::new(standin.offset(camera::ANCHOR).load_plain::<usize>())
}

/// Compose an incoming PosRot in `a`'s frame into `b`'s frame via `a` and `b`'s transforms in their common Cluster.
fn compose_relative(incoming: &[f32; 16], ta: &[f32; 16], tb: &[f32; 16]) -> [f32; 16] {
    let composed = forward(incoming, ta);
    relative(&composed, tb)
}

/// The pass's zone test (call 12): for every stand-in camera 0..7 (including view point 1) the component's transform
/// in that stand-in's Cluster, its translation made relative to the view point's (rows as they are); else X4's test.
/// `out` takes 16 floats.
pub fn zone_test(component: Address, out: Address, standin: Address) {
    stub_count(call::ZONE_TEST);
    let k = if policy() != 0 { standin_k(standin) } else { None };
    let two = k.is_some_and(|i| i != 0);
    let cluster = match k {
        Some(0) => Address::new(view_sector().value()),
        Some(i) => k_cluster_of(i),
        None => Address::NULL,
    };
    let view_point = if k.is_some() { anchor_of(standin) } else { Address::NULL };
    if k.is_some() && !view_point.is_null() && !cluster.is_null() && !component.is_null() {
        let now = thread_time();
        let a = transform_in(component, now, cluster);
        let b = transform_in(view_point, now, cluster);
        out.store_plain(a.m);
        out.store_plain([a.m[0] - b.m[0], a.m[1] - b.m[1], a.m[2] - b.m[2], 0.0f32]);
    } else {
        call_native_zone_test(component, out, standin);
    }
    if rows_open_for(standin) {
        note(
            ZONE_TEST_ROW,
            component,
            object::R12,
            i32::from(two),
            Extra::Position(out.load_plain::<[f32; 3]>()),
        );
    }
}

/// The lane builder's camera in the frame zone (call 13): for every stand-in camera 0..7 (including view point 1),
/// its view point's transform in the frame zone into `out` (answered: `out`); else X4's answer.
pub fn lane_camera(standin: Address, out: Address, frame_zone: Address) -> Address {
    stub_count(call::LANE_CAMERA);
    let k = if policy() != 0 { standin_k(standin) } else { None };
    let two = k.is_some_and(|i| i != 0);
    let view_point = if k.is_some() { anchor_of(standin) } else { Address::NULL };
    let answer = if k.is_some() && !view_point.is_null() && !frame_zone.is_null() {
        out.store_plain(transform_in(view_point, thread_time(), frame_zone).m);
        out
    } else {
        call_native_lane_camera(standin, out, frame_zone)
    };
    if rows_open_for(standin) {
        note(
            LANE_CAMERA_ROW,
            frame_zone,
            object::R12,
            i32::from(two),
            Extra::Position(out.load_plain::<[f32; 3]>()),
        );
    }
    answer
}

/// Mass Traffic simulation 0x3dde10(a, out, b, flag) (calls 75..90): compose incoming `out` from `a`'s frame into
/// `b`'s frame using simulation transforms in their common Cluster; falls back to native when policy is off, world
/// is gone, or no common Cluster exists.
pub fn traffic_relative(stub: u32, a: Address, out: Address, b: Address, flag: u8) -> Address {
    stub_count(stub);
    if policy() != 0 && !world_gone() && !out.is_null() {
        if a == b {
            return out;
        }
        if !a.is_null() && !b.is_null() {
            let cluster = ancestor(a, class_id::proposed::CLUSTER);
            if !cluster.is_null() && ancestor(b, class_id::proposed::CLUSTER) == cluster {
                let incoming = out.load_plain::<[f32; 16]>();
                let now = thread_time();
                let ta = transform_in(a, now, cluster);
                let tb = transform_in(b, now, cluster);
                out.store_plain(compose_relative(&incoming, &ta.m, &tb.m));
                return out;
            }
        }
    }
    call_native_traffic_rel(stub, a, out, b, flag)
}

/// Stride of X4's BuildLanes `Waypoint` struct (`Component*`, `WaypointDef*`, `u32 idx`, pad, `PosRot`).
const WP_SIZE: usize = 0x60;

/// Component RuntimeID at +0x8 (0 when NULL).
fn comp_id(comp: Address) -> u64 {
    if comp.is_null() { 0 } else { comp.offset(component::RUNTIME_ID.offset).load_plain::<u64>() }
}

/// Deterministic Component* order by RuntimeID (raw address tie-break only when both IDs are 0).
fn comp_less(a: Address, b: Address) -> bool {
    let a_id = comp_id(a);
    let b_id = comp_id(b);
    if a_id != b_id { a_id < b_id } else { a_id == 0 && a.value() < b.value() }
}

/// Restore the max-heap invariant for a component-pointer slice at `root`.
fn comp_sift(base: Address, mut root: usize, n: usize) {
    loop {
        let mut child = root * 2 + 1;
        if child >= n {
            return;
        }
        if child + 1 < n {
            let left = Address::new(base.offset(child * 8).load_plain::<usize>());
            let right = Address::new(base.offset((child + 1) * 8).load_plain::<usize>());
            if comp_less(left, right) {
                child += 1;
            }
        }
        let r_val = Address::new(base.offset(root * 8).load_plain::<usize>());
        let c_val = Address::new(base.offset(child * 8).load_plain::<usize>());
        if !comp_less(r_val, c_val) {
            return;
        }
        base.offset(root * 8).store_plain(c_val.value());
        base.offset(child * 8).store_plain(r_val.value());
        root = child;
    }
}

/// In-place heapsort of `std::vector<RefPtr<Component>>` by `Component->RuntimeID` (zero allocation).
pub fn sort_components(vector: Address) {
    let begin = vector.load_plain::<usize>();
    let end = vector.offset(8).load_plain::<usize>();
    if begin == 0 || end <= begin || ((end - begin) & 7) != 0 {
        return;
    }
    let n = (end - begin) / 8;
    if n <= 1 {
        return;
    }
    let base = Address::new(begin);
    for i in (1..=n / 2).rev() {
        comp_sift(base, i - 1, n);
    }
    for m in (2..=n).rev() {
        let first = base.load_plain::<usize>();
        let last = base.offset((m - 1) * 8).load_plain::<usize>();
        base.store_plain(last);
        base.offset((m - 1) * 8).store_plain(first);
        comp_sift(base, 0, m - 1);
    }
}

/// Deterministic Waypoint comparator: `(Component->RuntimeID, WaypointDef*, idx)`.
fn wp_cmp(a: Address, b: Address) -> CmpOrdering {
    let a_comp = Address::new(a.load_plain::<usize>());
    let b_comp = Address::new(b.load_plain::<usize>());
    let a_id = comp_id(a_comp);
    let b_id = comp_id(b_comp);
    if a_id != b_id {
        return a_id.cmp(&b_id);
    }
    if a_id == 0 && a_comp != b_comp {
        return a_comp.value().cmp(&b_comp.value());
    }
    let a_def = a.offset(0x08).load_plain::<usize>();
    let b_def = b.offset(0x08).load_plain::<usize>();
    if a_def != b_def {
        return a_def.cmp(&b_def);
    }
    let a_idx = a.offset(0x10).load_plain::<u32>();
    let b_idx = b.offset(0x10).load_plain::<u32>();
    a_idx.cmp(&b_idx)
}

/// Swap two `0x60`-byte waypoint entries in place.
fn wp_swap(a: Address, b: Address) {
    let va = a.load_plain::<[u8; WP_SIZE]>();
    let vb = b.load_plain::<[u8; WP_SIZE]>();
    a.store_plain(vb);
    b.store_plain(va);
}

/// Restore the max-heap invariant for a `0x60`-byte waypoint slice at `root`.
fn wp_sift(base: Address, mut root: usize, n: usize) {
    loop {
        let mut child = root * 2 + 1;
        if child >= n {
            return;
        }
        if child + 1 < n
            && wp_cmp(base.offset(child * WP_SIZE), base.offset((child + 1) * WP_SIZE)) == CmpOrdering::Less
        {
            child += 1;
        }
        if wp_cmp(base.offset(root * WP_SIZE), base.offset(child * WP_SIZE)) != CmpOrdering::Less {
            return;
        }
        wp_swap(base.offset(root * WP_SIZE), base.offset(child * WP_SIZE));
        root = child;
    }
}

/// In-place heapsort of `std::vector<Waypoint>` (stride `0x60`) by `(Component->RuntimeID, WaypointDef*, idx)`.
pub fn sort_waypoints(wp_vec: Address) {
    let begin = wp_vec.load_plain::<usize>();
    let end = wp_vec.offset(8).load_plain::<usize>();
    if begin == 0 || end <= begin || !(end - begin).is_multiple_of(WP_SIZE) {
        return;
    }
    let n = (end - begin) / WP_SIZE;
    if n <= 1 {
        return;
    }
    let base = Address::new(begin);
    for i in (1..=n / 2).rev() {
        wp_sift(base, i - 1, n);
    }
    for m in (2..=n).rev() {
        wp_swap(base, base.offset((m - 1) * WP_SIZE));
        wp_sift(base, 0, m - 1);
    }
}

/// BuildLanes 0x8b04f0 waypoint filter calls (calls 91..95): run native filter then sort deterministically.
pub fn mt_wp_filter(stub: u32, traffic: Address, wp_vec: Address) {
    stub_count(stub);
    call_native_mt_wp_filter(stub, traffic, wp_vec);
    if policy() != 0 && !world_gone() && !wp_vec.is_null() {
        sort_waypoints(wp_vec);
    }
}

/// BuildLanes 0x8b38b0 waypoint RB-tree emplace (calls 96..98 -> 0x966d90) using native helpers,
/// ordered by `(Component->RuntimeID, WaypointDef*, idx)` instead of raw `Component*` heap address.
pub fn mt_wp_emplace(
    stub: u32,
    tree: Address,
    out: *mut MtEmplaceResult,
    hint: Address,
    wp: Address,
) -> *mut MtEmplaceResult {
    stub_count(stub);
    if policy() == 0 || world_gone() || tree.is_null() || out.is_null() || wp.is_null() {
        return call_native_mt_wp_emplace(stub, tree, out, hint, wp);
    }
    let out_addr = Address::new(out as usize);
    let mut cur = Address::new(tree.offset(0x08).load_plain::<usize>());
    if cur.is_null() {
        let n = call_mt_wp_alloc(tree);
        tree.offset(0x08).store_plain(n.value());
        tree.offset(0x20).store_plain(n.value());
        n.offset(0x00).store_plain(tree.value());
        call_mt_wp_construct(n.offset(0x20), wp);
        tree.offset(0x28).store_plain(1u64);
        n.offset(0x18).store_plain(1u32);
        out_addr.store_plain(n.value());
        out_addr.offset(8).store_plain(1u8);
        return out;
    }
    let n = loop {
        match wp_cmp(wp, cur.offset(0x20)) {
            CmpOrdering::Less => {
                let left = Address::new(cur.offset(0x08).load_plain::<usize>());
                if !left.is_null() {
                    cur = left;
                    continue;
                }
                let node = call_mt_wp_alloc(tree);
                cur.offset(0x08).store_plain(node.value());
                node.offset(0x00).store_plain(cur.value());
                if Address::new(tree.offset(0x20).load_plain::<usize>()) == cur {
                    tree.offset(0x20).store_plain(node.value());
                }
                break node;
            }
            CmpOrdering::Greater => {
                let right = Address::new(cur.offset(0x10).load_plain::<usize>());
                if !right.is_null() {
                    cur = right;
                    continue;
                }
                let node = call_mt_wp_alloc(tree);
                cur.offset(0x10).store_plain(node.value());
                node.offset(0x00).store_plain(cur.value());
                break node;
            }
            CmpOrdering::Equal => {
                out_addr.store_plain(cur.value());
                out_addr.offset(8).store_plain(0u8);
                return out;
            }
        }
    };
    out_addr.store_plain(n.value());
    out_addr.offset(8).store_plain(1u8);
    call_mt_wp_construct(n.offset(0x20), wp);
    let count = tree.offset(0x28).load_plain::<u64>();
    tree.offset(0x28).store_plain(count + 1);
    call_mt_rbtree_rebalance(n);
    out
}

/// C's `rc_pick_rows_ticks && camera`: rows are kept and a camera was asked about.
fn rows_open_for(standin: Address) -> bool {
    pick_rows_ticks() != 0 && !standin.is_null()
}

#[cfg(test)]
mod tests {
    use x4::Address;

    use super::{classify_standin, compose_relative};
    use crate::determinism::attention::region_camera::standins_locate::PAIRS;
    use crate::determinism::attention::region_camera::transform_get::IDENTITY;
    use crate::determinism::attention::region_camera::types::CAMERA_SIZE;

    /// View point 1 (k = 0) and view points 2..8 both resolve across double buffers; inactive/foreign cameras return None.
    #[test]
    fn standin_classification_covers_view_point_one_and_extras() {
        let offsets = PAIRS.get();
        let page = Address::new(0x1000_0000);
        // View point 1 (k = 0), both buffers.
        assert_eq!(classify_standin(page, page.offset(offsets[0] as usize), &offsets, 0), Some(0));
        assert_eq!(
            classify_standin(page, page.offset(offsets[0] as usize + CAMERA_SIZE), &offsets, 0),
            Some(0)
        );
        // View point 2 (k = 1), both buffers.
        assert_eq!(classify_standin(page, page.offset(offsets[1] as usize), &offsets, 0), Some(1));
        assert_eq!(
            classify_standin(page, page.offset(offsets[1] as usize + CAMERA_SIZE), &offsets, 0),
            Some(1)
        );
        // Extra stand-in k = 2 only active when more >= 1.
        assert_eq!(classify_standin(page, page.offset(offsets[2] as usize), &offsets, 0), None);
        assert_eq!(classify_standin(page, page.offset(offsets[2] as usize), &offsets, 1), Some(2));
        // Foreign / null cameras fall through.
        assert_eq!(classify_standin(page, Address::new(0x2000_0000), &offsets, 6), None);
        assert_eq!(classify_standin(page, Address::NULL, &offsets, 6), None);
        assert_eq!(classify_standin(Address::NULL, page.offset(offsets[0] as usize), &offsets, 6), None);
    }

    /// Composing an identity or non-identity incoming PosRot from `a`'s frame into `b`'s frame matches X4's 0x3dde10.
    #[test]
    fn compose_relative_preserves_incoming_pose_and_handles_rotation() {
        // `a` at (10, 0, 0) identity in cluster; `b` at (4, 0, 0) rotated 90 deg around Z in cluster.
        let ta = [10.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let tb = [4.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        // Identity incoming -> same as tp_relative (a in b).
        let id_out = compose_relative(&IDENTITY, &ta, &tb);
        assert_eq!(
            id_out,
            [0.0, -6.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]
        );

        // Non-identity incoming: local point (5, 0, 0) in moving owner `a` rotated 90 deg around Z in cluster
        // (`b` is zone rotated 90 deg around Z at (1000, 0, 0), `a` is at (1000, 10, 0) with same rotation).
        let owner_ta = [1000.0, 10.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let zone_tb = [1000.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let member_in = [5.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let out = compose_relative(&member_in, &owner_ta, &zone_tb);
        // Member in cluster: (1000, 15, 0) with owner rotation; in zone: (15, 0, 0) with identity rotation.
        assert_eq!(out, [15.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    }

    /// Sorting components and waypoints orders by Component->RuntimeID regardless of heap address order.
    #[test]
    fn sort_components_and_waypoints_ignore_heap_address_order() {
        use super::{WP_SIZE, sort_components, sort_waypoints, wp_cmp};
        use core::cmp::Ordering;

        // Allocate three fake components in ascending address order, but assign descending RuntimeIDs.
        #[repr(align(16))]
        struct FakeComp {
            _pad: u64,
            _id: u64,
        }
        let c_hi = FakeComp { _pad: 0, _id: 300 };
        let c_lo = FakeComp { _pad: 0, _id: 100 };
        let c_mid = FakeComp { _pad: 0, _id: 200 };
        let p_hi = (&c_hi as *const FakeComp) as usize;
        let p_lo = (&c_lo as *const FakeComp) as usize;
        let p_mid = (&c_mid as *const FakeComp) as usize;

        // Component vector sort orders by RuntimeID (100, 200, 300).
        let mut ptrs = [p_hi, p_mid, p_lo];
        let ptrs_start = ptrs.as_mut_ptr() as usize;
        let mut vec = [ptrs_start, ptrs_start + 3 * core::mem::size_of::<usize>()];
        sort_components(Address::new(vec.as_mut_ptr() as usize));
        assert_eq!(ptrs, [p_lo, p_mid, p_hi]);

        // Waypoint vector sort orders by (RuntimeID, def, idx) and preserves payload bytes.
        let mut wps = [[0u8; WP_SIZE]; 4];
        let fill = |slot: &mut [u8; WP_SIZE], comp: usize, def: usize, idx: u32, tag: u8| {
            slot[0..8].copy_from_slice(&comp.to_ne_bytes());
            slot[8..16].copy_from_slice(&def.to_ne_bytes());
            slot[16..20].copy_from_slice(&idx.to_ne_bytes());
            slot[0x20] = tag;
        };
        fill(&mut wps[0], p_hi, 0x1000, 0, 4);
        fill(&mut wps[1], p_lo, 0x2000, 2, 2);
        fill(&mut wps[2], p_mid, 0x1000, 0, 3);
        fill(&mut wps[3], p_lo, 0x2000, 1, 1);

        let wps_start = wps.as_mut_ptr() as usize;
        let mut wp_vec = [wps_start, wps_start + 4 * WP_SIZE];
        sort_waypoints(Address::new(wp_vec.as_mut_ptr() as usize));
        assert_eq!([wps[0][0x20], wps[1][0x20], wps[2][0x20], wps[3][0x20]], [1, 2, 3, 4]);
        assert_eq!(
            wp_cmp(Address::new(wps[0].as_ptr() as usize), Address::new(wps[0].as_ptr() as usize)),
            Ordering::Equal
        );
    }
}
