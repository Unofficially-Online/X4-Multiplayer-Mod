//! Admission: each claim is staged for its apply tick; a resolved projectile is consumed.
use super::c_api as state;
use super::types::{CONSUMED_CAP, Claim, INCOMING, RING, SLOTS, STAGED_MAX, Staged, Verdict, WINDOW_TICKS};

/// Check the admission window before reading any claim from the caller.
pub fn sealed_tick(slot: u32, r: u64, delay: u32, lookahead: u32) -> Option<u64> {
    if slot == 0
        || slot > SLOTS
        || r < 2 + u64::from(lookahead)
        || delay == 0
        || delay as usize >= RING / 2
        || lookahead as usize >= RING / 2
    {
        return None;
    }
    Some(r - 1 - u64::from(lookahead))
}

/// Stage the claims sealed at the report tick and return the number admitted.
pub fn stage(slot: u32, claims: &[Claim], r: u64, delay: u32, sealed: u64) -> u32 {
    let mut staged = 0;
    for (i, claim) in claims.iter().enumerate() {
        let back = u64::from((sealed as u16).wrapping_sub(claim.observe16));
        if back > WINDOW_TICKS || back > sealed {
            state::counts().bump_at(Verdict::REFUSED_FAR.0 as usize);
            continue;
        }
        let observe = sealed - back;
        let apply = if claim.kind == INCOMING { r } else { observe.wrapping_add(u64::from(delay)) };
        if apply < r {
            state::counts().bump_at(Verdict::REFUSED_LATE.0 as usize);
            continue;
        }
        let Some(place) = place_for(apply) else {
            continue;
        };
        state::stage_ring().set_at2(
            place.0,
            place.1,
            Staged { claim: *claim, observe, apply, slot, index: i as u32 },
        );
        staged += 1;
    }
    staged
}

/// Ticks an incoming claim waited for room in its owner's input before it was sealed.
pub fn waited(staged: &Staged, lookahead: u32) -> u32 {
    let behind = staged.apply.saturating_sub(staged.observe);
    let sent = 1 + u64::from(lookahead);
    if staged.claim.kind == INCOMING { behind.saturating_sub(sent) as u32 } else { 0 }
}

/// Reserve a ring entry for `apply`, counting an overflow if the row is full.
pub fn place_for(apply: u64) -> Option<(usize, usize)> {
    let at = (apply % RING as u64) as usize;
    let ticks = state::stage_tick();
    let counts = state::stage_count();
    if ticks.at(at) != apply {
        ticks.set_at(at, apply);
        counts.set_at(at, 0);
    }
    let used = counts.at(at) as usize;
    if used >= STAGED_MAX {
        state::stage_overflow().bump();
        return None;
    }
    counts.set_at(at, used as u32 + 1);
    Some((at, used))
}

/// Whether a projectile key was consumed already.
pub fn was_consumed(key: u64) -> bool {
    let keys = state::consumed();
    for i in 0..state::consumed_count().get() as usize {
        if keys.at(i) == key {
            return true;
        }
    }
    false
}

/// Remember a consumed key, dropping the oldest half of the keys when the table fills.
pub fn consume(key: u64) {
    let keys = state::consumed();
    let count = state::consumed_count();
    if count.get() as usize >= CONSUMED_CAP {
        let half = CONSUMED_CAP / 2;
        for i in 0..half {
            keys.set_at(i, keys.at(half + i));
        }
        count.set(half as u32);
    }
    let n = count.get() as usize;
    keys.set_at(n, key);
    count.set(n as u32 + 1);
}
