//! Save the slot state at T, then the replay and hit entries due after T in ring order.
use super::c_api::{self, Output};
use super::state::STATE;
use super::types::{
    CONSUMED_CAP, FireSlot, HIT_BYTES, HIT_HEADER, HIT_RING_SIZE, Lease, SEATED, SLOTS, STAGED_MAX,
    UI_RING_SIZE, VERSION,
};

/// Slots two and up may be walking or aboard another ship. Either prevents a resume.
fn walking_mask() -> u32 {
    let mut mask = 0;
    let mut k = 2;
    while c_api::foot_slots_armed() != 0 && k <= SLOTS {
        if c_api::walking(k) != 0 {
            mask |= 1 << (k - 1);
        }
        k += 1;
    }
    for k in 2..=SLOTS {
        if c_api::aboard(k) != 0 {
            mask |= 1 << (k - 1);
        }
    }
    mask
}

/// Preserve a pending post verbatim. A seated player instead contributes the current post's name.
fn posts_pack() {
    for k in 2..=SLOTS {
        if c_api::seated(k) == 0 {
            c_api::pending_post_copy(k);
        } else if c_api::at_post(k) != 0 && c_api::post_name(k) == 0 {
            c_api::post_clear(k);
        }
    }
    for k in 2..=SLOTS {
        // Keep the zero padding on either side of the pending start's fields.
        c_api::start_kind_copy(k);
        c_api::start_id_copy(k);
        c_api::start_place_copy(k);
        c_api::start_post_copy(k);
    }
}

/// Transmit the original count even when it exceeds the array. The receiver refuses such a lease.
fn lease(slot: &FireSlot) -> Lease {
    let mut wire = Lease {
        leased: slot.leased,
        count: slot.count,
        empty: slot.empty,
        group: slot.group,
        ..Lease::default()
    };
    for (g, gun) in slot.guns.iter().take(slot.count as usize).enumerate() {
        wire.runtime[g] = gun.runtime;
        wire.flag[g] = gun.flag;
        wire.foreign[g] = gun.foreign;
    }
    wire
}

/// Fill the cleared C record. Only the death and queue records carry their source padding.
fn pack() {
    c_api::saved_clear();
    c_api::tx_version(VERSION);
    c_api::tx_armed(super::armed());
    c_api::tx_delay(c_api::death_delay());
    c_api::tx_suit(c_api::death_suit() as u32);
    c_api::tx_dead(c_api::death_dead());
    c_api::tx_released(c_api::death_released());
    c_api::tx_retired(c_api::death_retired());
    c_api::tx_suited(u32::from(c_api::suited() != 0));
    c_api::tx_vehicle(c_api::vehicle_until());
    c_api::tx_aboard(c_api::aboard_until());
    c_api::tx_foot(if c_api::foot_armed() != 0 { c_api::foot_state() } else { SEATED });
    c_api::tx_walking(walking_mask());
    c_api::tx_dropped();
    posts_pack();
    for i in 0..SLOTS {
        c_api::tx_drop_from(i);
        c_api::save_runtime(i, c_api::slot_runtime(i));
        c_api::death_copy(i);
        if c_api::shooting(i) != 0 {
            c_api::mark_missile(1 << i);
        }
        c_api::save_lease(i, &lease(c_api::local_fire(i)));
    }
    c_api::save_alias_count();
    c_api::save_applied();
    c_api::save_aliases();
}

/// Write the tick, count and claims with a cleared gap between count and payload.
fn hits_put(out: &mut Output, t: u64) -> Option<()> {
    for i in 0..HIT_RING_SIZE {
        let count = c_api::hit_count(i);
        if c_api::hit_tick(i) <= t || count == 0 || count as usize > STAGED_MAX {
            continue;
        }
        let hit = STATE.outgoing.bytes_mut();
        hit.fill(0);
        hit[..8].copy_from_slice(&c_api::hit_tick(i).to_le_bytes());
        hit[8..12].copy_from_slice(&count.to_le_bytes());
        let end = HIT_HEADER + count as usize * HIT_BYTES;
        hit[HIT_HEADER..end].copy_from_slice(c_api::local_hits(i, count));
        out.label(c"|hr%u=", i, 0)?;
        out.raw(&hit[..end])?;
    }
    if c_api::consumed_count() != 0 && c_api::consumed_count() as usize <= CONSUMED_CAP {
        out.label(c"|hc=", 0, 0)?;
        out.raw(c_api::local_keys(c_api::consumed_count()))?;
    }
    Some(())
}

/// Append the R5 entries. Only m5 and dh accept the compact all-zero spelling on output.
pub fn put(mut out: Output, t: u64) -> Option<i32> {
    pack();
    out.label(c"|m5=", 0, 0)?;
    out.compact(c_api::saved())?;
    out.label(c"|dh=", 0, 0)?;
    out.compact(c_api::held_keys())?;
    for k in 0..SLOTS {
        for i in 0..UI_RING_SIZE {
            if c_api::ui_present(k, i) != 0 && c_api::ui_tick(k, i) > t {
                out.label(c"|ur%u_%u=", k, i)?;
                out.raw(c_api::local_ui(k, i))?;
            }
        }
    }
    hits_put(&mut out, t)?;
    out.finish()
}
