//! Validation and resolution of the claims of one tick, in rank order; the reset at arming.
use super::c_api::{self as state, Resolution, lockstep_seed};
use super::claims_stage::{consume, place_for, waited, was_consumed};
use super::hits_measure::{norm1, within, world_point};
use super::types::{
    DEFER_TICKS, DOMAIN, INCOMING, OUTGOING, Outcome, POINT_MARGIN_MM, POINT_UNIT_MM, Policy, Projectile,
    RING, STAGED_DEFERRED, STAGED_MAX, Staged, TOLERANCE_MM, Target, Verdict, World,
};

/// The slot (1..=slots) whose ship is `id`, else 0.
fn side(world: &World, id: u64, slots: u32) -> u32 {
    for slot in 1..=slots {
        if slot_ship(world, slot) == id {
            return slot;
        }
    }
    0
}

/// The ship of `slot` from the world callback; a missing callback ends the process, as C's null call does.
fn slot_ship(world: &World, slot: u32) -> u64 {
    (world.slot_ship.expect("slot_ship callback"))(world.context, slot)
}
/// Whether the projectile exists, filling `out` (the world callback).
fn projectile_of(world: &World, key: u64, out: &mut Projectile) -> bool {
    (world.projectile.expect("projectile callback"))(world.context, key, out) != 0
}
/// Whether the target exists, filling `out` (the world callback).
fn target_of(world: &World, id: u64, out: &mut Target) -> bool {
    (world.target.expect("target callback"))(world.context, id, out) != 0
}

/// The staged claim at ring place `place`: a copy taken now, as each of C's reads through its pointer is.
fn staged(place: (usize, usize)) -> Staged {
    state::stage_ring().at2(place.0, place.1)
}

/// Check ownership, policy and geometry, returning the impact point after the local point check.
fn validate(
    world: &World,
    place: (usize, usize),
    slots: u32,
    delay: u32,
    policy: Policy,
    world_mm: &mut [i64; 3],
) -> Verdict {
    let mut p = Projectile::default();
    let mut t = Target::default();
    let own = slot_ship(world, staged(place).slot);
    if own == 0 {
        return Verdict::REFUSED_OWNER;
    }
    if was_consumed(staged(place).claim.projectile) {
        return Verdict::REFUSED_CONSUMED;
    }
    if !projectile_of(world, staged(place).claim.projectile, &mut p) {
        return Verdict::REFUSED_PROJECTILE;
    }
    if !target_of(world, staged(place).claim.target, &mut t) {
        return Verdict::REFUSED_TARGET;
    }
    if if staged(place).claim.kind == INCOMING { staged(place).claim.target != own } else { p.shooter != own }
    {
        return Verdict::REFUSED_OWNER;
    }
    if p.shooter == staged(place).claim.target {
        return Verdict::REFUSED_SELF;
    }
    // Player versus player: both owners may claim the same projectile.
    let pvp = side(world, p.shooter, slots) != 0 && side(world, staged(place).claim.target, slots) != 0;
    let deferred = staged(place).claim.flags & STAGED_DEFERRED != 0;
    if pvp && policy == Policy::SHOOTER && staged(place).claim.kind == INCOMING {
        return Verdict::REFUSED_PVP;
    }
    let point = staged(place).claim.point;
    let local = [
        i64::from(point[0]) * POINT_UNIT_MM,
        i64::from(point[1]) * POINT_UNIT_MM,
        i64::from(point[2]) * POINT_UNIT_MM,
    ];
    if !within(&local, &[0, 0, 0], t.radius + POINT_MARGIN_MM) {
        return Verdict::REFUSED_POINT;
    }
    *world_mm = world_point(&t, &staged(place).claim.point);
    if deferred {
        return Verdict::ACCEPTED; // the victim's policy: its distance was checked when it was deferred
    }
    // The simulated projectile versus the claimed impact: both sides may have moved up to delay+2 ticks since
    // what the claimant saw.
    let bound = (norm1(&p.velocity) + norm1(&t.velocity)) * i64::from(delay.wrapping_add(2)) + TOLERANCE_MM;
    if !within(&p.position, world_mm, bound) {
        return Verdict::REFUSED_DISTANCE;
    }
    if pvp && policy == Policy::VICTIM && staged(place).claim.kind == OUTGOING {
        return Verdict::DEFERRED; // the victim's policy: wait for the victim's own claim
    }
    Verdict::ACCEPTED
}

/// The victim's policy: the wait in ticks (never half the ring or more).
pub fn defer_ticks(lookahead: u32) -> u32 {
    let d = DEFER_TICKS.wrapping_add(lookahead);
    if (d as usize) < RING / 2 { d } else { (RING / 2 - 1) as u32 }
}

/// Restage a claim with the deferred flag if its new tick has room.
fn defer(from: (usize, usize), apply: u64) -> bool {
    let Some(place) = place_for(apply) else {
        return false;
    };
    let mut again = staged(from);
    again.claim.flags |= STAGED_DEFERRED;
    again.apply = apply;
    state::stage_ring().set_at2(place.0, place.1, again);
    true
}

/// 0 for the claims that go first, 1 for the others (a player-versus-player claim by the other side).
fn rank(world: &World, place: (usize, usize), slots: u32, policy: Policy) -> u32 {
    let mut p = Projectile::default();
    if policy == Policy::FIRST || !projectile_of(world, staged(place).claim.projectile, &mut p) {
        return 0;
    }
    if side(world, p.shooter, slots) == 0 || side(world, staged(place).claim.target, slots) == 0 {
        return 0;
    }
    if (policy == Policy::SHOOTER) == (staged(place).claim.kind == OUTGOING) { 0 } else { 1 }
}

/// Resolve in rank, observe tick, slot and index order, folding each receipt before writing its outcome.
pub fn claims_resolve(
    world: Option<&World>,
    t: u64,
    slots: u32,
    delay: u32,
    lookahead: u32,
    policy: Policy,
    output: Resolution<'_>,
) -> u32 {
    let at = (t % RING as u64) as usize;
    let n = if state::stage_tick().at(at) == t { state::stage_count().at(at) as usize } else { 0 };
    output.receipt.set(0);
    if n == 0 {
        state::stage_count().set_at(at, 0);
        return 0;
    }
    let world = world.expect("hit_resolve world");
    let mut order = [0u32; STAGED_MAX];
    let mut ranks = [0u32; STAGED_MAX];
    let place_of = |i: u32| (at, i as usize);
    for i in 0..n {
        order[i] = i as u32;
        ranks[i] = rank(world, place_of(i as u32), slots, policy);
    }
    for i in 1..n {
        let v = order[i];
        let mut j = i;
        while j > 0 {
            let (a, b) = (staged(place_of(v)), staged(place_of(order[j - 1])));
            let (ra, rb) = (ranks[v as usize], ranks[order[j - 1] as usize]);
            let before = if ra != rb {
                ra < rb
            } else if a.observe != b.observe {
                a.observe < b.observe
            } else if a.slot != b.slot {
                a.slot < b.slot
            } else {
                a.index < b.index
            };
            if !before {
                break;
            }
            order[j] = order[j - 1];
            j -= 1;
        }
        order[j] = v;
    }
    let mut written = 0u32;
    for &index in order.iter().take(n) {
        let place = place_of(index);
        let mut world_mm = [0i64; 3];
        let slack = delay.wrapping_add(lookahead).wrapping_add(waited(&staged(place), lookahead));
        let mut result = validate(world, place, slots, slack, policy, &mut world_mm);
        if result == Verdict::DEFERRED && !defer(place, t.wrapping_add(u64::from(defer_ticks(lookahead)))) {
            result = Verdict::REFUSED_PVP;
        }
        if result == Verdict::ACCEPTED {
            if state::apply(world, place, &world_mm) {
                consume(staged(place).claim.projectile);
            } else {
                result = Verdict::REFUSED_APPLY;
            }
        }
        let mix = lockstep_seed(
            DOMAIN,
            t,
            staged(place).claim.projectile,
            staged(place).claim.target,
            u64::from(staged(place).slot),
            u64::from(result.0),
        );
        output.receipt.set(output.receipt.get().wrapping_add(mix));
        let total = state::receipt_total();
        total.set(total.get().wrapping_add(mix));
        state::counts().bump_at(result.0 as usize);
        if written < output.capacity {
            let outcome = Outcome {
                projectile: staged(place).claim.projectile,
                target: staged(place).claim.target,
                receipt: mix,
                slot: staged(place).slot,
                index: staged(place).index,
                result: result.0,
                pad_after_result: [0; 4],
            };
            output.write(written, outcome);
            written += 1;
        }
    }
    state::stage_count().set_at(at, 0);
    written
}

/// Arming: forget every consumed key, staged claim and count.
pub fn reset() {
    state::consumed().fill(0);
    state::consumed_count().set(0);
    state::stage_tick().fill(0);
    state::stage_count().fill(0);
    state::counts().fill(0);
    state::receipt_total().set(0);
    state::stage_overflow().set(0);
}
