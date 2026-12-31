//! The PILOT_AIM_STATUS text (paim_status): the arming, the counters, the last gate, cone and config values, the
//! fold, the edges and the per-slot counts.
use x4::math::sqrtf;
use x4::{AtomicI64, Ordering, Row};

use super::c_api;
use super::dots_resolve::own_slot;
use super::ship_place_resolve;
use super::state::STATE;
use super::types::{EDGES, ENTRIES, SLOTS};

/// A counter's value as C reads the volatile LONG64.
fn value(counter: &AtomicI64) -> i64 {
    counter.load(Ordering::SeqCst)
}

/// The text into `row` (a buffer of `capacity` bytes); answers snprintf's count as C sums it (paim_status).
pub fn status(row: &mut Row<'_>, capacity: usize) -> i32 {
    let fits = |row: &Row<'_>| row.length() > 0 && (row.length() as usize) < capacity;
    let c = &STATE.counts;
    let mut installed = [0u8; ENTRIES];
    for (i, mark) in installed.iter_mut().enumerate() {
        *mark = if STATE.entry_installed.at(i) != 0 { b'1' } else { b'0' };
    }
    let distance2 = STATE.last_distance2.get();
    row.append_text("armed=")
        .append_int(c_api::aim_armed())
        .append_text(" why=")
        .append_ctext(STATE.why.get())
        .append_text(" installed=")
        .append_chars(&installed)
        .append_text(" assist_on=")
        .append_int(STATE.assist_on.get())
        .append_text(" aim=")
        .append_i64(value(&c.calls))
        .append_text("/")
        .append_i64(value(&c.aimed))
        .append_text("/")
        .append_i64(value(&c.rest))
        .append_text("/")
        .append_i64(value(&c.other))
        .append_text("/")
        .append_i64(value(&c.foreign))
        .append_text(" manual=")
        .append_i64(value(&c.manual_calls))
        .append_text("/")
        .append_i64(value(&c.manual_answers))
        .append_text(" target=")
        .append_i64(value(&c.target_calls))
        .append_text("/")
        .append_i64(value(&c.target_answers))
        .append_text(" assist=")
        .append_i64(value(&c.assisted))
        .append_text("/")
        .append_i64(value(&c.assist_missed))
        .append_text("/")
        .append_i64(value(&c.out_of_range))
        .append_text(" gate=")
        .append_fixed(f64::from(sqrtf(if distance2 > 0.0 { distance2 } else { 0.0 })), 0)
        .append_text("/")
        .append_fixed(f64::from(STATE.last_reach.get()), 0)
        .append_text(" samples=")
        .append_i64(value(&c.samples))
        .append_text("/")
        .append_i64(value(&c.manual_samples))
        .append_text("/")
        .append_i64(value(&c.assist_samples))
        .append_text("/")
        .append_i64(value(&c.sample_failures))
        .append_text(" no_scope=")
        .append_i64(value(&c.no_scope))
        .append_text(" script=")
        .append_int(STATE.script_on.get().wrapping_add(8i32.wrapping_mul(c_api::script_fire())))
        .append_text(" cone=")
        .append_i64(value(&c.cone_hits))
        .append_text("/")
        .append_i64(value(&c.cone_misses))
        .append_text("/")
        .append_i64(value(&c.cone_unread))
        .append_text(" cos=")
        .append_fixed(f64::from(STATE.last_cosine.get()), 4)
        .append_text(" cfg=")
        .append_fixed(f64::from(STATE.last_cone.get()), 4)
        .append_text("/")
        .append_fixed(f64::from(STATE.last_min_distance.get()), 0)
        .append_text(" lock=")
        .append_i64(value(&c.lock_refused))
        .append_text("/")
        .append_i64(value(&c.lock_answers))
        .append_text("/")
        .append_i64(value(&c.lock_calls))
        .append_text(" class=")
        .append_i64(value(&c.class_refused))
        .append_text(" persons=")
        .append_i64(value(&c.persons))
        .append_text(" no_angle=")
        .append_i64(value(&c.no_angle))
        .append_text(" turn=")
        .append_i64(value(&c.via_answers))
        .append_text("/")
        .append_i64(value(&c.via_calls))
        .append_text(" track=")
        .append_i64(value(&c.tracked))
        .append_text("/")
        .append_i64(value(&c.track_far))
        .append_text("/")
        .append_i64(value(&c.track_fresh))
        .append_text(" config_unread=")
        .append_i64(value(&c.config_unread))
        .append_text(" dot=")
        .append_i64(value(&c.dot_asks))
        .append_text("/")
        .append_i64(value(&c.dot_shown))
        .append_text("/")
        .append_i64(value(&c.dot_distances))
        .append_text("/")
        .append_i64(value(&c.dot_elsewhere))
        .append_text(" lead=")
        .append_i64(value(&c.hud_leads))
        .append_text(" own=")
        .append_uint(own_slot())
        .append_text(" source=")
        .append_int(c_api::fire_source())
        .append_text("/")
        .append_uint(u32::from(c_api::own_fire_cursor()))
        .append_text("/")
        .append_i64(c_api::fire_straight())
        .append_text("/")
        .append_i64(c_api::fire_at_cursor())
        .append_text("/")
        .append_i64(c_api::fire_differs());
    row.append_text(" fold=").append_i64(STATE.fold_total.get());
    let [ship, target, spot] = STATE.cone_parts.get();
    row.append_text(" cone_parts=").append_hex_u64(ship).append_text("/").append_hex_u64(target);
    row.append_text("/").append_hex_u64(spot);
    if fits(row) {
        ship_place_resolve::fields(row, fits);
    }
    let count = STATE.edge_count.get();
    if fits(row) && count != 0 {
        row.append_text(" edges=");
        let first = if count as usize > EDGES { count - EDGES as u32 } else { 0 };
        let mut i = first;
        while fits(row) && i < count {
            let e = STATE.edges.at(i as usize % EDGES);
            row.append_text(if i > first { ";" } else { "" })
                .append_u64(e.tick)
                .append_text(":")
                .append_uint(e.slot)
                .append_text(".")
                .append_uint(e.gun)
                .append_text(":")
                .append_fixed(f64::from(e.off), 6)
                .append_text(":")
                .append_fixed(f64::from(e.origin[0]), 3)
                .append_text(",")
                .append_fixed(f64::from(e.origin[1]), 3)
                .append_text(",")
                .append_fixed(f64::from(e.origin[2]), 3)
                .append_text(":")
                .append_fixed(f64::from(e.at[0]), 3)
                .append_text(",")
                .append_fixed(f64::from(e.at[1]), 3)
                .append_text(",")
                .append_fixed(f64::from(e.at[2]), 3);
            i += 1;
        }
    }
    // Per slot with any aim: s<k>=manual points/cone hits/X4's aims on the target.
    let mut s = 0;
    while fits(row) && s < SLOTS {
        let (points, cones, locks) =
            (STATE.slot_points.at(s), STATE.slot_cones.at(s), STATE.slot_locks.at(s));
        if points != 0 || cones != 0 || locks != 0 {
            row.append_text(" s")
                .append_uint(s as u32 + 1)
                .append_text("=")
                .append_u64(points)
                .append_text("/")
                .append_u64(cones)
                .append_text("/")
                .append_u64(locks);
        }
        s += 1;
    }
    row.length()
}
