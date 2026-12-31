//! Every aim of a leased gun folded into the fire receipt (pilot_fire), so an aim that differs between clients
//! parts the digest at its own tick. The edges: the last cone tests near
//! the cone's edge, with their inputs, for the status row.
use super::c_api;
use super::state::STATE;
use super::types::{EDGE, EDGES, EdgeRow, FOLD_DOMAIN, SLOTS};
use crate::perf::sector_owner::shots;

/// One aim folded: its slot, gun, path, answer, the point given (none: zeros) and the cone's cosine
/// (paim_fold_note). Not while one PC works the ship's place out for all: the others do not aim there. Asked at the aim, so
/// that no aim is left over in the step in which the place gets an owner or loses it.
pub fn fold_note(slot: u32, gun: u32, path: u32, answer: u32, out: Option<[f32; 3]>, cosine: f32) {
    if slot < 1 || slot as usize > SLOTS || !shots::guns_compared(c_api::slot_object(slot - 1)) {
        return;
    }
    let point = out.map_or(0, |p| u64::from(p[0].to_bits()) << 32 | u64::from(p[1].to_bits()));
    let rest = out.map_or(0, |p| u64::from(p[2].to_bits())) << 32 | u64::from(cosine.to_bits());
    let word = c_api::seed(
        FOLD_DOMAIN,
        c_api::issued(),
        u64::from(slot) << 8 | u64::from(gun),
        u64::from(path) << 1 | u64::from(answer != 0),
        point,
        rest,
    );
    STATE.fold.set(STATE.fold.get().wrapping_add(word));
    STATE.fold_count.set(STATE.fold_count.get().wrapping_add(1));
    STATE.fold_total.set(STATE.fold_total.get().wrapping_add(1));
}

/// A cone test nearer than EDGE to the cone's edge, kept with the last cone test's inputs (paim_edge_note).
pub fn edge_note(slot: u32, gun: u32, cosine: f32, cone: f32) {
    let off = cosine - cone;
    if !(off < EDGE && off > -EDGE) {
        return;
    }
    let count = STATE.edge_count.get();
    STATE.edge_count.set(count.wrapping_add(1));
    let row = EdgeRow {
        tick: c_api::issued(),
        slot,
        gun,
        off,
        origin: STATE.last_origin.get(),
        at: STATE.last_at.get(),
        pad: 0,
    };
    STATE.edges.set_at(count as usize % EDGES, row);
}

/// The fire receipt's part: the aims since the last receipt, then a new fold (paim_receipt_take).
pub fn receipt_take() -> u64 {
    let fold = STATE.fold.get();
    STATE.fold.set(0);
    STATE.fold_count.set(0);
    fold
}
