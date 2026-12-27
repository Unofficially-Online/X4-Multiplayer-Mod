//! Where a place or a thing that a script asks about lies in another space (C's rc_place0..32, stubs 104..136 in place of
//! 0x3dde10): the search for a free place, a place reserved, a line of sight, a point on a surface, the flight orders,
//! places to dock and to park, the rest, and the things a drop's place keeps clear of. X4 answered from the picture's
//! copy: it holds a new zone, or a far ship's turn, on the PC that has drawn since and not yet on the other, and one ship
//! was given two goals. Here the same question goes to the simulation's transforms, by way of the nearest parent both
//! share. X4's own answer stays where there is no such parent (counted, and in both sums, so a difference shows) and on
//! every thread but the one that runs the steps: a helper of the walk would read a transform another one is writing.
use x4::data::component;
use x4::{Address, Ordering, gate, os};

use super::c_api::{call_native_traffic_rel, policy, stub_count};
use super::repair_box_resolve::{APART, hash};
use super::state::{PARTS, STATE};
use super::transform_compute::{forward, relative};
use super::transform_get::{PosRot, thread_time, transform_in};
use super::types::call;
use super::world_watch::world_gone;
use crate::presentation::ui::replay::ui_replay::ui_thread;

/// Which kind each call belongs to: free place, reserved, line of sight, surface, flight orders, docking and parking, the
/// rest, a drop's neighbours.
#[rustfmt::skip]
const KINDS: [usize; call::PLACES as usize] = [
    0, 0, 0, 1, 2, 2, 3, 3, 3,
    4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
    5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6, 7, 7,
];
/// Parents looked at before the walk gives up (as ancestors_find.rs).
const DEPTH: usize = 17;

/// The thing that holds `object` (+0x70); None when it cannot be read.
fn parent(object: Address) -> Option<Address> {
    object.offset(component::PARENT.offset).read::<usize>().map(Address::new)
}

/// The nearest of `a` and its parents that is `b` or one of its parents; NULL: none, or a parent cannot be read.
fn common_parent(a: Address, b: Address) -> Address {
    let mut p = a;
    for _ in 0..DEPTH {
        let mut q = b;
        for _ in 0..DEPTH {
            if p.is_null() || q.is_null() {
                break;
            }
            if p == q {
                return p;
            }
            let Some(up) = parent(q) else { return Address::NULL };
            q = up;
        }
        if p.is_null() {
            break;
        }
        let Some(up) = parent(p) else { return Address::NULL };
        p = up;
    }
    Address::NULL
}

/// Latch X4MP_SCRIPT_PLACE (=0 gives the scripts X4's own answers, counted; else the simulation's places) when the policy
/// group arms, before the load (C's rc_place_prepare).
pub fn prepare() {
    let mut value = [0u8; 4];
    let length = x4::net::environment_variable(c"X4MP_SCRIPT_PLACE", &mut value);
    PARTS.place_on.set(x4::c::flag(!(length == 1 && value[0] == b'0')));
}

/// Another thread than X4's MoveWorker, which runs the steps and their scripts, asks. While the walk of the ships is
/// spread over cores nobody bears that name and the world stands still: all of them take the one road then.
fn on_a_helper() -> bool {
    let mover = ui_thread::move_thread();
    gate::on_hud_thread() || mover != 0 && os::thread_id() != mover
}

/// 0x3dde10(thing, out, space, flag) for call `index` of the 33: the place in `out` from `thing`'s frame into
/// `space`'s. Counts, for each kind, how often X4's own answer was elsewhere, and sums X4's and ours in any order.
pub fn script_place(index: u32, thing: Address, out: Address, space: Address, flag: u8) -> Address {
    let stub = call::PLACE + index;
    stub_count(stub);
    if policy() == 0 || world_gone() || out.is_null() || thing == space {
        return call_native_traffic_rel(stub, thing, out, space, flag);
    }
    if on_a_helper() {
        STATE.place_helper.fetch_add(1, Ordering::SeqCst);
        return call_native_traffic_rel(stub, thing, out, space, flag);
    }
    let kind = KINDS[index as usize];
    let common = common_parent(thing, space);
    if common.is_null() {
        let answer = call_native_traffic_rel(stub, thing, out, space, flag);
        let sum = hash(kind as u64, &out.load_plain::<[f32; 16]>()) as i64;
        STATE.place_none.fetch_add(1, Ordering::SeqCst);
        STATE.place_x4.fetch_add(sum, Ordering::SeqCst);
        STATE.place_ours.fetch_add(sum, Ordering::SeqCst);
        return answer;
    }
    let mut x4 = PosRot { m: out.load_plain::<[f32; 16]>() };
    let mut ours = x4.m;
    call_native_traffic_rel(stub, thing, Address::new(x4.m.as_mut_ptr() as usize), space, flag);
    let now = thread_time();
    if thing != common {
        ours = forward(&ours, &transform_in(thing, now, common).m);
    }
    if space != common {
        ours = relative(&ours, &transform_in(space, now, common).m);
    }
    out.store_plain(if PARTS.place_on.get() != 0 { ours } else { x4.m });
    let d = [x4.m[0] - ours[0], x4.m[1] - ours[1], x4.m[2] - ours[2]];
    STATE.place_asked[kind].fetch_add(1, Ordering::SeqCst);
    let near = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= APART;
    if !near {
        STATE.place_apart[kind].fetch_add(1, Ordering::SeqCst);
    }
    STATE.place_x4.fetch_add(hash(kind as u64, &x4.m) as i64, Ordering::SeqCst);
    STATE.place_ours.fetch_add(hash(kind as u64, &ours) as i64, Ordering::SeqCst);
    out
}
