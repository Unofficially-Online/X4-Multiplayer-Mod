//! The session's side of pilot_players: each slot's player as the IDs its construct and seat steps took.
use super::c_api;
use super::text_write;
use super::types::{SLOTS, STEP_CONSTRUCT, STEP_SEAT, STEPS};

/// C's `n > 0 && (size_t)n < capacity`: the text so far fits.
pub fn fits(n: i32, out: &[u8]) -> bool {
    n > 0 && (n as usize) < out.len()
}

/// The created identity's tick of `runtime` in the session's created table, 0 none or while it is off
/// (pjoin_created_tick; the table's lock shared as C takes it).
pub fn created_tick(runtime: u64) -> u32 {
    if c_api::created_enabled() == 0 || runtime == 0 {
        return 0;
    }
    let mut tick = 0;
    c_api::created_lock_shared();
    if c_api::created_index_present() != 0 {
        let slot = c_api::created_index_slot_of(runtime);
        if c_api::created_position(slot) != 0 {
            tick = c_api::created_live_tick(c_api::created_position(slot));
        }
    }
    c_api::created_unlock_shared();
    tick
}

/// "v2/m<slot mask>|k:c0-c1,s0-s1,b0-b1;<runtime>:<created>:<tick>,...|..." for every slot of the mask, hex; a slot
/// without a player says so (k:none). The length, 0 when it does not fit (pjoin_state).
pub fn state(out: &mut [u8]) -> i32 {
    let mut n = text_write(out, 0, |row| {
        row.append_text("v2/m").append_hex(c_api::slot_mask());
    });
    let mut k = 2u32;
    while fits(n, out) && k as usize <= SLOTS {
        if (c_api::slot_mask() >> (k - 1)) & 1 == 0 {
            k += 1;
            continue;
        }
        if c_api::slot_player(k).is_null() {
            n = text_write(out, n, |row| {
                row.append_text("|").append_uint(k).append_text(":none");
            });
            k += 1;
            continue;
        }
        n = text_write(out, n, |row| {
            row.append_text("|").append_uint(k).append_text(":");
        });
        let mut step = 0u32;
        let mut first = 0u32;
        while fits(n, out) && (step as usize) < STEPS {
            let end = first + c_api::took(k, step, 0) as u32;
            n = text_write(out, n, |row| {
                row.append_text(if step != 0 { "," } else { "" });
                row.append_hex(first).append_text("-").append_hex(end);
            });
            first = end;
            step += 1;
        }
        let mut sep = b';';
        let listed = [STEP_CONSTRUCT as u32, STEP_SEAT as u32];
        let mut i = 0;
        while fits(n, out) && i < 2 {
            let count = c_api::took(k, listed[i], 0) as u32;
            let mut at = 1;
            while fits(n, out) && at <= count {
                let runtime = c_api::took(k, listed[i], at);
                let created = c_api::created_lookup(runtime);
                let tick = if created != 0 { created_tick(runtime) } else { 0 };
                n = text_write(out, n, |row| {
                    row.append_char(sep).append_hex_u64(runtime).append_text(":").append_hex_u64(created);
                    row.append_text(":").append_hex(tick);
                });
                sep = b',';
                at += 1;
            }
            i += 1;
        }
        k += 1;
    }
    if fits(n, out) { n } else { 0 }
}
