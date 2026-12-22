//! The saver's pilot_state text: the stock scalars, the tables as named hex blobs, the ring entries after T, each
//! seated slot's store and first store (pointers made portable), then pilot_join_modules' m5 entries (R5).
use super::c_api;
use super::players_encode::fits;
use super::pointers_encode::store_pointers;
use super::state::STATE;
use super::types::{
    BLOB_FIRST_NEIGHBOUR, BLOB_LAST_NEIGHBOUR, BLOB_NAMES, BLOB_PCTL, BLOB_PK_FIELDS, BLOB_SEAT_FLAGS,
    BLOCK_MAX_BYTES, OFD_MAX, PILOT_RING_ENTRIES, PilotStaged, SLOTS, STOCK_RING_ENTRIES, StockStaged,
};
use super::words_read::{ofd_pack, pctl_pack, pk_pack, seat_pack};
use super::{text_write, word_set};

/// The stock path's scalars at the save into the stock blob (pjoin_stock_pack).
pub fn stock_pack() {
    let v = STATE.stock_scalars.bytes_mut();
    v.fill(0);
    word_set(v, 0, c_api::stock_flight());
    word_set(v, 1, c_api::stock_flight_known());
    word_set(v, 2, c_api::stock_cursor_tick());
    word_set(v, 3, c_api::stock_frame_tick());
    word_set(v, 4, c_api::stock_frame_hash());
    word_set(v, 5, c_api::stock_aim_tick());
    word_set(v, 6, u64::from(c_api::stock_aim_steer()) | (u64::from(c_api::stock_aim_valid() != 0) << 8));
    word_set(v, 7, c_api::stock_capture_start());
    word_set(v, 8, c_api::stock_first_apply());
}

/// The rings' entries for apply ticks after `t` copied into ours, the rest zero (pjoin_rings_pack).
pub fn rings_pack(t: u64) {
    STATE.stock_ring.fill([StockStaged::ZERO; STOCK_RING_ENTRIES]);
    STATE.pilot_ring.fill(PilotStaged::ZERO);
    for k in 0..SLOTS as u32 {
        for i in 0..STOCK_RING_ENTRIES as u32 {
            if c_api::stock_ring_present(k, i) != 0 && c_api::stock_ring_tick(k, i) > t {
                STATE.stock_ring.set_at2(k as usize, i as usize, c_api::stock_ring_entry(k, i));
            }
        }
    }
    for i in 0..PILOT_RING_ENTRIES as u32 {
        if c_api::pilot_ring_present(i) != 0 && c_api::pilot_ring_tick(i) > t {
            STATE.pilot_ring.set_at(i as usize, c_api::pilot_ring_entry(i));
        }
    }
}

/// Blob `b`'s bytes (C's pjoin_blobs[b].data and .size): ours, or a neighbour's table.
pub fn blob_bytes(b: usize) -> &'static mut [u8] {
    match b {
        0 => STATE.stock_scalars.bytes_mut(),
        BLOB_FIRST_NEIGHBOUR..=BLOB_LAST_NEIGHBOUR => c_api::neighbour_blob_of(b as u32),
        BLOB_SEAT_FLAGS => STATE.seat_flags.bytes_mut(),
        BLOB_PK_FIELDS => STATE.pk_fields.bytes_mut(),
        BLOB_PCTL => STATE.pctl.bytes_mut(),
        _ => panic!("pjoin_blobs index"),
    }
}

/// Every byte of `data` as two hex digits at byte `n` of `out`, 0-ended; the new length, -1 when it does not fit
/// (pjoin_hex_raw).
pub fn hex_raw(out: &mut [u8], n: i32, data: &[u8]) -> i32 {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    if n < 0 || n as usize + 2 * data.len() >= out.len() {
        return -1;
    }
    let mut at = n as usize;
    for &byte in data {
        out[at] = HEX[usize::from(byte >> 4)];
        out[at + 1] = HEX[usize::from(byte & 15)];
        at += 2;
    }
    out[at] = 0;
    at as i32
}

/// As hex_raw, but bytes that are all zero are written as "0" (most rings and frames are sparse) (pjoin_hex_put).
pub fn hex_put(out: &mut [u8], n: i32, data: &[u8]) -> i32 {
    let mut used = 0;
    while used < data.len() && data[used] == 0 {
        used += 1;
    }
    if used == data.len() {
        return text_write(out, n, |row| {
            row.append_text("0");
        });
    }
    hex_raw(out, n, data)
}

/// "|<name>=" then `data` as hex at byte `n`; the new length, or None when the text no longer fits (the caller
/// answers 0, C's `return 0`).
fn entry_put(out: &mut [u8], n: i32, name: impl FnOnce(&mut x4::Row<'_>), data: &[u8]) -> Option<i32> {
    let n = text_write(out, n, name);
    if !fits(n, out) {
        return None;
    }
    let n = hex_put(out, n, data);
    if n < 0 { None } else { Some(n) }
}

/// gate.pilot_join_state() on a saver in frame T: every blob, the ring entries, the stores per seated slot after
/// them, then R5's entries; the length, 0 when it does not fit (pjoin_tables_state).
pub fn tables_state(out: &mut [u8], t: u64) -> i32 {
    stock_pack();
    rings_pack(t);
    for k in 2..=SLOTS as u32 {
        seat_pack(k);
    }
    pk_pack();
    pctl_pack();
    if !ofd_pack() {
        return 0;
    }
    let mut n = text_write(out, 0, |row| {
        row.append_text("v1/t").append_hex_u64(t);
    });
    for (b, name) in BLOB_NAMES.iter().enumerate() {
        if !fits(n, out) {
            break;
        }
        let name_part = |row: &mut x4::Row<'_>| {
            row.append_text("|").append_text(name).append_text("=");
        };
        match entry_put(out, n, name_part, blob_bytes(b)) {
            Some(next) => n = next,
            None => return 0,
        }
    }
    // The rings sparsely: one entry per present index (srK_I for slot K's stock ring, prI for the pilot ring).
    'slots: for k in 0..SLOTS {
        if !fits(n, out) {
            break;
        }
        for i in 0..STOCK_RING_ENTRIES {
            if !fits(n, out) {
                continue 'slots;
            }
            if STATE.stock_ring.at2(k, i).present == 0 {
                continue;
            }
            let name_part = |row: &mut x4::Row<'_>| {
                row.append_text("|sr")
                    .append_uint(k as u32)
                    .append_text("_")
                    .append_uint(i as u32)
                    .append_text("=");
            };
            match entry_put(out, n, name_part, c_api::stock_entry_bytes(k, i)) {
                Some(next) => n = next,
                None => return 0,
            }
        }
    }
    for i in 0..PILOT_RING_ENTRIES {
        if !fits(n, out) {
            break;
        }
        if STATE.pilot_ring.at(i).present == 0 {
            continue;
        }
        let name_part = |row: &mut x4::Row<'_>| {
            row.append_text("|pr").append_uint(i as u32).append_text("=");
        };
        match entry_put(out, n, name_part, c_api::pilot_entry_bytes(i)) {
            Some(next) => n = next,
            None => return 0,
        }
    }
    for k in 2..=SLOTS as u32 {
        if !fits(n, out) {
            break;
        }
        if (c_api::slot_mask() >> (k - 1)) & 1 == 0
            || c_api::slot_player(k).is_null()
            || c_api::slot_length(k) == 0
            || c_api::slot_length(k) as usize > BLOCK_MAX_BYTES
        {
            continue;
        }
        let length = c_api::slot_length(k) as usize;
        let portable = STATE.portable_store.bytes_mut();
        portable[..length].copy_from_slice(&c_api::store_of(k)[..length]);
        if !store_pointers(portable, c_api::slot_length(k), true) {
            return 0;
        }
        let name_part = |row: &mut x4::Row<'_>| {
            row.append_text("|store").append_uint(k).append_text("=");
        };
        match entry_put(out, n, name_part, &portable[..c_api::slot_length(k) as usize]) {
            Some(next) => n = next,
            None => return 0,
        }
    }
    for k in 2..=SLOTS as u32 {
        // native_gate_pilot_first_stores
        if c_api::slot_first_stores() == 0 || !fits(n, out) {
            break;
        }
        if (c_api::slot_mask() >> (k - 1)) & 1 == 0
            || c_api::slot_first_length(k) == 0
            || c_api::slot_first_length(k) as usize > BLOCK_MAX_BYTES
        {
            continue;
        }
        let length = c_api::slot_first_length(k) as usize;
        let portable = STATE.portable_first.bytes_mut();
        portable[..length].copy_from_slice(&c_api::first_of(k)[..length]);
        if !store_pointers(portable, c_api::slot_first_length(k), true) {
            return 0;
        }
        let name_part = |row: &mut x4::Row<'_>| {
            row.append_text("|first").append_uint(k).append_text("=");
        };
        match entry_put(out, n, name_part, &portable[..c_api::slot_first_length(k) as usize]) {
            Some(next) => n = next,
            None => return 0,
        }
    }
    for k in 2..=SLOTS as u32 {
        if !fits(n, out) {
            break;
        }
        let count = STATE.ofd_count.at(k as usize) as usize;
        if count == 0 || count > OFD_MAX {
            continue;
        }
        n = text_write(out, n, |row| {
            row.append_text("|ofd").append_uint(k).append_text("=");
        });
        if !fits(n, out) {
            return 0;
        }
        n = hex_raw(out, n, c_api::ofd_bytes(k as usize, count));
        if n < 0 {
            return 0;
        }
    }
    if fits(n, out) {
        n = c_api::m5_put_at(out, n, t);
        if n < 0 {
            return 0; // R5
        }
    }
    if fits(n, out) { n } else { 0 }
}
