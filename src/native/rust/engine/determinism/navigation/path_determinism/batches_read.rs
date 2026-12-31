//! The walk over the pathing manager's batches: every member, admitted when it is an exact NavigationController
//! (or a player's) with the world_nav link shape, keyed by portable ID (C: path_det_admits, path_det_walk).
use x4::Address;
use x4::data::{
    component, highway_ship_controller, navigation_agent, navigation_controller, pathing_manager,
    player_controller, positional,
};
use x4::guard::{Filter, Scope, catch_scope};

use super::c_api;
use super::hashes_compute::{WALK_SEED, walk_member, walk_step};
use super::keys_resolve::{id_epoch, saved};
use super::state::{STATE, TABLES};
use super::types::{CAPACITY, Member};
use crate::perf::pipe_far::lists;
use x4::data::{pathing_batch, pathing_batch_node};

/// How far ahead of the walk the first prefetch wave (`node`, `agent`, `object+controller`) runs.
const PREFETCH_FAR: u32 = 12;
/// How far ahead of the walk the second prefetch wave (`object+id`, `controller`) runs.
const PREFETCH_NEAR: u32 = 6;

/// The batch vectors RunPass walks, each (begin, end): the first, then the flight-model-kind-3 one.
const VECTORS: [(usize, usize); 2] = [
    (pathing_manager::BATCHES, pathing_manager::BATCHES_END),
    (pathing_manager::BATCHES_SECOND, pathing_manager::proposed::BATCHES_SECOND_END),
];

/// Where a highway's controller keeps the ship's own (U::NestableMovementController: 0x7c9400 sets it, 0x675f50 gives
/// it back to the ship).
const INNER: usize = 0x80;

/// The vtable at 9.00 address `rva` of the image `nav_vtable` is from: a build moves each on its own.
fn beside(nav_vtable: Address, rva: u32) -> usize {
    nav_vtable
        .value()
        .wrapping_sub(x4::image::rva(navigation_controller::global::VTABLE.rva))
        .wrapping_add(x4::image::rva(rva))
}

/// Whether a controller's vtable is the NavigationController's, or a player's controller's (a slot's private
/// copy reads as the PlayerController's).
pub fn admits(vtable: Address, nav_vtable: Address) -> bool {
    if vtable == nav_vtable {
        return true;
    }
    !vtable.is_null()
        && c_api::pslot_canonical_vtable(vtable.value())
            == beside(nav_vtable, player_controller::global::VTABLE.rva)
}

/// The controller that follows the path of a ship whose movement controller is `first`, and whether the ship rides:
/// while it is traffic in a highway's scene X4 puts a HighwayShipController in front of the ship's own, which goes on
/// following the path and is refreshed by whoever asks where the ship is. NULL: none. `read`: a word of X4's.
#[inline]
pub(crate) fn path_of(
    first: Address,
    nav_vtable: Address,
    read: impl Fn(Address) -> Address,
) -> (Address, bool) {
    let highways = || beside(nav_vtable, highway_ship_controller::global::VTABLE_2C3F090.rva);
    path_behind(first, nav_vtable, highways, read)
}

/// See `path_of`; `highways`: the vtable of a highway's controller.
#[inline]
fn path_behind(
    first: Address,
    nav_vtable: Address,
    highways: impl FnOnce() -> usize,
    read: impl Fn(Address) -> Address,
) -> (Address, bool) {
    if first.is_null() {
        return (first, false);
    }
    let vtable = read(first);
    if vtable == nav_vtable || vtable.value() != highways() {
        return (first, false);
    }
    (read(first.offset(INNER)), true)
}

/// What a walk found beyond the members.
#[derive(Default, PartialEq, Eq)]
pub struct Walked {
    /// Members not admitted.
    pub skipped: u64,
    /// Admitted members without a key.
    pub unmapped: u64,
    /// Admitted members with a created key.
    pub created: u64,
    /// Every member, link and key equals the previous walk's.
    pub same: bool,
}

/// The walk's running values; they keep what they held when a fault ends the walk (C's locals after __except).
struct Running {
    /// Reuse mode for this walk.
    collect: u32,
    /// Hoisted `STATE.keys.generation` for this walk.
    generation: u32,
    /// Hoisted `world_identity_sealed() != 0` for this walk (sealed `KEY_SAVED` entries never change).
    sealed: bool,
    /// Sequence records eligible for reuse.
    retained: u64,
    /// Members walked.
    k: u32,
    /// Players' controllers admitted.
    players: u32,
    /// Ships admitted while they ride as a highway's traffic.
    riders: u32,
    /// Members skipped.
    skip: u64,
    /// Admitted members without a key.
    missing: u64,
    /// Admitted members with a created key.
    made: u64,
    /// The walk went through.
    ok: bool,
    /// Nothing differs from the previous walk so far.
    unchanged: bool,
    /// The walk hash.
    walk: u64,
}

/// Staggered two-wave prefetch of the previous walk's addresses directly from `seq` (zero 64-byte copies,
/// 3 cache lines per wave so L1/L2 line-fill buffers do not overflow).
#[inline]
fn prefetch_ahead(seq: &[Member], k: u32, previous: u32) {
    let far = k + PREFETCH_FAR;
    if far < previous {
        let ahead = &seq[far as usize];
        x4::mem::prefetch(ahead.node);
        if !ahead.agent.is_null() {
            x4::mem::prefetch(ahead.agent.offset(navigation_agent::COMPONENT));
        }
        if !ahead.object.is_null() {
            x4::mem::prefetch(ahead.object.offset(positional::MOVEMENT_CONTROLLER));
        }
    }
    let near = k + PREFETCH_NEAR;
    if near < previous {
        let ahead = &seq[near as usize];
        if !ahead.object.is_null() {
            x4::mem::prefetch(ahead.object);
        }
        if !ahead.controller.is_null() {
            x4::mem::prefetch(ahead.controller);
            x4::mem::prefetch(ahead.controller.offset(navigation_controller::AGENT));
        }
    }
}

/// One member: admit it, key it, compare it with the previous walk's and record it (C's loop body).
#[inline]
fn member_record(
    scope: &Scope,
    seq: &mut [Member],
    r: &mut Running,
    node: Address,
    cursor: Address,
    nav_vtable: Address,
    previous: u32,
) {
    let agent = scope.read::<Address>(node.offset(pathing_batch_node::proposed::AGENT.offset));
    let mut object = Address::NULL;
    let mut controller = Address::NULL;
    let vtable;
    let mut rides = false;
    let mut id = 0u64;
    let mut admitted = 0u32;
    if !agent.is_null()
        && {
            object = scope.read::<Address>(agent.offset(navigation_agent::COMPONENT));
            !object.is_null()
        }
        && {
            let first = scope.read::<Address>(object.offset(positional::MOVEMENT_CONTROLLER));
            (controller, rides) = path_of(first, nav_vtable, |at| scope.read::<Address>(at));
            !controller.is_null()
        }
        && {
            vtable = scope.read::<Address>(controller);
            admits(vtable, nav_vtable)
        }
        && scope.read::<Address>(controller.offset(navigation_controller::OWNER)) == object
        && scope.read::<Address>(controller.offset(navigation_controller::AGENT)) == agent
        && scope.read::<Address>(controller.offset(navigation_controller::STATE_SLOTS))
            == agent.offset(navigation_agent::STATE_BANKS)
        && {
            id = scope.read::<u64>(object.offset(component::RUNTIME_ID.offset));
            id != 0
        }
    {
        admitted = 1;
        if vtable != nav_vtable {
            r.players += 1;
        }
        r.riders += u32::from(rides);
    }
    let idx = r.k as usize;
    let e = &seq[idx];
    // The link checks above still run for every controller. Take the exact hit branches of saved()
    // (same generation, or immutable sealed KEY_SAVED entry) when the full previous record still matches.
    let key_current =
        e.generation == r.generation || (r.sealed && u32::from(e.klass) == c_api::KEY_SAVED && e.saved != 0);
    let retain = r.collect != 0
        && admitted != 0
        && r.k < previous
        && e.admitted == 1
        && key_current
        && e.node == node
        && e.agent == agent
        && e.object == object
        && e.controller == controller
        && e.runtime == id;
    if retain {
        r.retained += 1;
        if r.collect == 1 {
            let saved_id = e.saved;
            r.missing += u64::from(saved_id == 0);
            r.made += u64::from(saved_id != 0 && u32::from(e.klass) == c_api::KEY_CREATED);
            r.walk = walk_member(r.walk, saved_id ^ u64::from(node == cursor));
            r.k += 1;
            return;
        }
    }
    let prev_e = *e;
    let mut key = 0u64;
    let mut klass = c_api::KEY_NONE;
    let mut sealed_miss = 0u8;
    if admitted != 0 {
        key = saved(
            &prev_e,
            r.generation,
            agent,
            object,
            id,
            &mut klass,
            &STATE.keys.lookups,
            &STATE.keys.hits,
            &mut sealed_miss,
        );
        if key == 0 {
            r.missing += 1;
        } else if klass == c_api::KEY_CREATED {
            r.made += 1;
        }
    } else {
        r.skip += 1;
    }
    // The same member with the same key as in the previous walk (a generation change alone keeps the list).
    if r.unchanged
        && (r.k >= previous
            || prev_e.node != node
            || prev_e.agent != agent
            || prev_e.object != object
            || prev_e.controller != controller
            || prev_e.runtime != id
            || u32::from(prev_e.admitted) != admitted
            || prev_e.saved != key
            || u32::from(prev_e.klass) != klass)
    {
        r.unchanged = false;
    }
    let next_member = Member {
        node,
        agent,
        object,
        controller,
        runtime: id,
        saved: key,
        admitted: admitted as u16,
        klass: klass as u16,
        generation: r.generation,
        sealed_miss,
        pad: [0; 7],
    };
    seq[idx] = next_member;
    if retain && next_member != prev_e {
        STATE.walk.mismatches.bump();
    }
    r.walk = walk_member(r.walk, key ^ u64::from(node == cursor));
    r.k += 1;
}

/// The two batch vectors, every batch's ring of members (C's __try body).
fn batches_walk(scope: &Scope, r: &mut Running, manager: Address, nav_vtable: Address, previous: u32) {
    TABLES.seq.with_mut(|seq| {
        for (begin_at, end_at) in VECTORS {
            if !r.ok {
                break;
            }
            let begin = scope.read::<Address>(manager.offset(begin_at));
            let end = scope.read::<Address>(manager.offset(end_at));
            if end < begin
                || !end
                    .value()
                    .wrapping_sub(begin.value())
                    .is_multiple_of(pathing_batch::proposed::SIZE as usize)
            {
                r.ok = false;
                break;
            }
            let mut batch = begin;
            while batch < end && r.ok {
                let members = scope.read::<u64>(batch.offset(pathing_batch::proposed::MEMBER_COUNT));
                let sentinel = scope.read::<Address>(batch.offset(pathing_batch::proposed::SENTINEL));
                let mut cursor = scope.read::<Address>(batch.offset(pathing_batch::RESUME_NODE));
                let after = match STATE.walk.cursor_after.get() {
                    Some(cursor_after) => c_api::cursor_after(cursor_after, batch),
                    None => Address::NULL,
                };
                if !after.is_null() {
                    cursor = after;
                }
                if sentinel.is_null() || members > CAPACITY as u64 {
                    r.ok = false;
                    break;
                }
                let mut node =
                    scope.read::<Address>(sentinel.offset(pathing_batch_node::proposed::NEXT.offset));
                r.walk = walk_step(r.walk, members);
                let mut i = 0u64;
                while i < members {
                    if node == sentinel || r.k as usize >= CAPACITY {
                        r.ok = false;
                        break;
                    }
                    prefetch_ahead(seq, r.k, previous);
                    let next_node =
                        scope.read::<Address>(node.offset(pathing_batch_node::proposed::NEXT.offset));
                    member_record(scope, seq, r, node, cursor, nav_vtable, previous);
                    i += 1;
                    node = next_node;
                }
                if r.ok && node != sentinel {
                    r.ok = false; // The member count must close the ring.
                }
                batch = batch.offset(pathing_batch::proposed::SIZE as usize);
            }
        }
    });
}

/// Walk the batches into the member table; false when the layout did not hold or a read faulted.
pub fn walk(manager: Address, nav_vtable: Address, out: &mut Walked) -> bool {
    let previous = if STATE.walk.valid.is_set() { STATE.walk.members.get() } else { 0 };
    if !STATE.walk.valid.is_set() {
        super::phase(crate::determinism::step_checks::mode(c"X4MP_PATH_COLLECT"));
    }
    let _timer = (STATE.walk.collect.get() != 0).then(|| crate::determinism::cut_rows::OWN3.time());
    id_epoch(&STATE.keys.id_table, &STATE.keys.id_count, &STATE.keys.id_created, &STATE.keys.generation);
    let generation = STATE.keys.generation.get();
    let walked =
        lists::answer(manager, nav_vtable, generation, || members_walk(manager, nav_vtable, previous));
    match walked {
        Some(walked) => {
            *out = walked;
            true
        }
        None => false,
    }
}

/// The walk itself over every batch and member; None: it did not go through.
fn members_walk(manager: Address, nav_vtable: Address, previous: u32) -> Option<Walked> {
    let mut r = Running {
        collect: STATE.walk.collect.get(),
        generation: STATE.keys.generation.get(),
        sealed: c_api::world_identity_sealed() != 0,
        retained: 0,
        k: 0,
        players: 0,
        riders: 0,
        skip: 0,
        missing: 0,
        made: 0,
        ok: true,
        unchanged: STATE.walk.valid.is_set() && manager == STATE.walk.manager.get(),
        walk: WALK_SEED,
    };
    if catch_scope(Filter::Any, |scope| batches_walk(scope, &mut r, manager, nav_vtable, previous)).is_err() {
        r.ok = false;
    }
    if r.retained != 0 {
        STATE.walk.retained.set(STATE.walk.retained.get().wrapping_add(r.retained));
        if r.collect == 1 {
            STATE.keys.hits.set(STATE.keys.hits.get().wrapping_add(r.retained));
        }
    }
    if r.k != previous {
        r.unchanged = false;
    }
    STATE.walk.members.set(if r.ok { r.k } else { 0 });
    STATE.walk.valid.set(r.ok);
    STATE.walk.manager.set(manager);
    STATE.walk.hash.set(r.walk);
    STATE.walk.players.set(if r.ok { r.players } else { 0 });
    STATE.walk.riders.set(if r.ok { r.riders } else { 0 });
    r.ok.then_some(Walked { skipped: r.skip, unmapped: r.missing, created: r.made, same: r.unchanged })
}

#[cfg(test)]
mod tests {
    use x4::Address;

    use super::{INNER, path_behind};

    /// A ship's own controller is taken as it is, one behind a highway's controller from behind it, and another class
    /// that may keep one, too, is not looked into.
    #[test]
    fn a_riding_ships_own_controller_is_behind_the_highways() {
        // Three vtables: a path's own controller, a highway's and a player's.
        const NAV: usize = 0x10_0000;
        const HIGHWAYS: usize = 0x20_0000;
        const PLAYERS: usize = 0x30_0000;
        let read = |at: Address| at.load_plain::<Address>();
        let path = |first: Address| path_behind(first, Address::new(NAV), || HIGHWAYS, read);
        let own = [NAV; 1];
        let own = Address::new(own.as_ptr().expose_provenance());
        assert!(path(own) == (own, false));
        assert!(path(Address::NULL) == (Address::NULL, false));
        let front = |vtable: usize, inner: usize| {
            let mut words = [0usize; INNER / 8 + 1];
            (words[0], words[INNER / 8]) = (vtable, inner);
            words
        };
        for (vtable, rides) in [(HIGHWAYS, true), (PLAYERS, false)] {
            let words = front(vtable, own.value());
            let at = Address::new(words.as_ptr().expose_provenance());
            assert!(path(at) == if rides { (own, true) } else { (at, false) });
        }
        let empty = front(HIGHWAYS, 0);
        assert!(path(Address::new(empty.as_ptr().expose_provenance())) == (Address::NULL, true));
    }
}
