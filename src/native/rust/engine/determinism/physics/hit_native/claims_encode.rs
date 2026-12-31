//! The owner queues proposals in observation order. Claims leave the queue only on successful encoding.
use x4::Address;

use super::super::hit_claims::{CLAIMS_MAX, Claim, INCOMING, WINDOW_TICKS, payload_fit};
use super::c_api;
use super::types::QUEUE;

/// Deduplicate before testing the queue limit, including when the queue is full.
pub fn add(kind: u32, bullet: Address, key: u64, target: u64, point: impl FnOnce() -> [i16; 3], tick: u64) {
    let count = c_api::QUEUED.get();
    if (0..count).any(|i| c_api::candidate(i).claim.get().projectile == key) {
        return;
    }
    if count as usize >= QUEUE {
        c_api::count_dropped();
        return;
    }
    c_api::QUEUED.set(count + 1);
    c_api::QUEUED_MAX.set(c_api::QUEUED_MAX.get().max(count + 1));
    c_api::clear_candidate(count);
    let entry = c_api::candidate(count);
    entry.claim.set(Claim {
        kind,
        observe16: tick as u16,
        projectile: key,
        target,
        point: point(),
        ..Claim::default()
    });
    entry.bullet.set(bullet);
    entry.observe.set(tick);
    if kind == INCOMING {
        c_api::count_claims_in();
    } else {
        c_api::count_claims_out();
    }
}

/// Discard observations strictly outside the window, even when no complete claim fits.
fn compact(tick: u64) -> usize {
    let mut kept = 0;
    for index in 0..c_api::QUEUED.get() {
        if c_api::candidate(index).observe.get().wrapping_add(WINDOW_TICKS) < tick {
            c_api::count_expired();
        } else {
            c_api::copy_candidate(kept, index);
            kept += 1;
        }
    }
    c_api::QUEUED.set(kept);
    kept as usize
}

/// Offer at most one blob of whole claims to the multiplexer, keeping failures for the next tick.
pub fn proposal(tick: u64, out: c_api::Output) -> bool {
    out.length(0);
    if c_api::ARMED.get() == 0 {
        return true;
    }
    let count = compact(tick);
    // What this PC tells about its sectors goes behind the hits, in the room they leave.
    let room = out.capacity.saturating_sub(crate::perf::sector_owner::records::room_wanted(tick));
    let most = count.min(CLAIMS_MAX);
    let mut claims = [Claim::default(); CLAIMS_MAX];
    for (i, claim) in claims[..most].iter_mut().enumerate() {
        *claim = c_api::candidate(i as u32).claim.get();
    }
    let n = payload_fit(&claims[..most], room);
    if n == 0 {
        return true;
    }
    let length = out.encode(&claims[..n]);
    out.length(length);
    if length == 0 {
        return false;
    }
    c_api::move_tail(n as u32);
    c_api::QUEUED.set(c_api::QUEUED.get() - n as u32);
    c_api::count_proposals();
    true
}

/// Accept a valid section even if staging refuses some of its individual claims.
pub fn admit(slot: u32, payload: c_api::Input, tick: u64) -> bool {
    let mut claims = [Claim::default(); CLAIMS_MAX];
    let mut count = 0;
    if c_api::ARMED.get() == 0
        || slot == 0
        || slot > c_api::slot_count()
        || !payload.decode(&mut claims, &mut count)
    {
        c_api::count_admit_refused();
        return false;
    }
    c_api::admitted(c_api::stage_claims(slot, &claims[..count as usize], tick));
    true
}
