//! The joiner's pilot_state: the text back into staging (applied by the resume once the seats exist), and the stock
//! scalars written back into pilot_stock.
use x4::CText;

use super::c_api;
use super::state::STATE;
use super::tables_encode::blob_bytes;
use super::types::{
    BLOB_NAMES, BLOBS, BLOCK_MAX_BYTES, OFD_MAX, OfdEntry, PILOT_RING_ENTRIES, PilotStaged, SLOTS,
    STOCK_RING_ENTRIES, StockStaged,
};
use super::word_get;

/// The stock blob written back into pilot_stock's scalars (pjoin_stock_unpack).
pub fn stock_unpack() {
    let v = STATE.stock_scalars.bytes_mut();
    c_api::set_stock_flight(word_get(v, 0));
    c_api::set_stock_flight_known(word_get(v, 1));
    c_api::set_stock_cursor_tick(word_get(v, 2));
    c_api::set_stock_frame_tick(word_get(v, 3));
    c_api::set_stock_frame_hash(word_get(v, 4));
    c_api::set_stock_aim_tick(word_get(v, 5));
    c_api::set_stock_aim_steer(word_get(v, 6));
    c_api::set_stock_aim_valid(((word_get(v, 6) >> 8) & 1) as i32);
    c_api::set_stock_capture_start(word_get(v, 7));
    c_api::set_stock_first_apply(word_get(v, 8));
}

/// `hex` (two lower-case digits per byte, or "0" for all zero) into `data`: false on a wrong length or digit, `data`
/// then written up to the bad byte (pjoin_hex_get).
pub fn hex_get(hex: &[u8], data: &mut [u8]) -> bool {
    if hex.len() == 1 && hex[0] == b'0' {
        data.fill(0);
        return true;
    }
    if hex.len() != 2 * data.len() {
        return false;
    }
    for i in 0..data.len() {
        let mut v: u32 = 0;
        for j in 0..2 {
            let c = hex[2 * i + j];
            v <<= 4;
            if c.is_ascii_digit() {
                v |= u32::from(c - b'0');
            } else if (b'a'..=b'f').contains(&c) {
                v |= u32::from(c - b'a' + 10);
            } else {
                return false;
            }
        }
        data[i] = v as u8;
    }
    true
}

/// Refuse with `why` (pjoin_resume_why) and answer 0.
fn refuse(why: &'static core::ffi::CStr) -> i32 {
    STATE.resume_why.set(CText::of(why));
    0
}

/// The position of the first `byte` in `text` (C's strchr over the 0-ended text; None at the 0).
fn find(text: &[u8], byte: u8) -> Option<usize> {
    text.iter().position(|&c| c == byte)
}

/// A joiner (R3, R4): the pilot_state text back into staging; 1 parsed, every blob present once with its exact
/// size; 0 refused (pjoin_resume_why) (pjoin_tables_parse).
pub fn parse(text: Option<&[u8]>) -> i32 {
    let mut t: u64 = 0;
    let mut used: i32 = 0;
    let mut seen: u32 = 0;
    STATE.store_received_bytes.fill(0);
    STATE.first_received_bytes.fill(0);
    STATE.ofd_received_count.fill(0);
    STATE.stock_ring.fill([StockStaged::ZERO; STOCK_RING_ENTRIES]);
    STATE.pilot_ring.fill(PilotStaged::ZERO);
    c_api::m5_reset();
    let Some(mut text) = text else {
        return refuse(c"state_head");
    };
    if c_api::scan_tick_at(text, &mut t, &mut used) != 1 {
        return refuse(c"state_head");
    }
    text = text.get(usize::try_from(used).expect("%n")..).expect("pilot_state: %n past the text");
    while text.first() == Some(&b'|') {
        text = &text[1..];
        let name_text = text;
        let Some(eq) = find(text, b'=') else {
            return refuse(c"state_entry");
        };
        let name = &name_text[..eq];
        let value_text = &text[eq + 1..];
        let end = find(value_text, b'|').unwrap_or(value_text.len());
        let value = &value_text[..end];
        let b = BLOB_NAMES.iter().position(|blob| blob.as_bytes() == name).unwrap_or(BLOBS);
        if b < BLOBS {
            if (seen >> b) & 1 != 0 || !hex_get(value, blob_bytes(b)) {
                return refuse(c"state_blob");
            }
            seen |= 1 << b;
        } else if name_text.first() == Some(&b's') && name_text.get(1) == Some(&b'r') {
            let mut k: u32 = 0;
            let mut i: u32 = 0;
            if c_api::scan_ring_name_at(name_text, &mut k, &mut i) != 2
                || k as usize >= SLOTS
                || i as usize >= STOCK_RING_ENTRIES
                || STATE.stock_ring.at2(k as usize, i as usize).present != 0
                || !hex_get(value, c_api::stock_entry_bytes(k as usize, i as usize))
                || STATE.stock_ring.at2(k as usize, i as usize).present == 0
            {
                return refuse(c"state_ring");
            }
        } else if name_text.first() == Some(&b'p') && name_text.get(1) == Some(&b'r') {
            let mut i: u32 = 0;
            if c_api::scan_pilot_name_at(name_text, &mut i) != 1
                || i as usize >= PILOT_RING_ENTRIES
                || STATE.pilot_ring.at(i as usize).present != 0
                || !hex_get(value, c_api::pilot_entry_bytes(i as usize))
                || STATE.pilot_ring.at(i as usize).present == 0
            {
                return refuse(c"state_ring");
            }
        } else {
            let r5 = c_api::m5_get_at(name, value);
            if r5 >= 0 {
                if r5 == 0 {
                    return 0;
                }
            } else if name_text.starts_with(b"first") {
                // native_gate_pilot_first_stores: a slot's first store
                if !received_store_parse(name_text, value, true) {
                    return refuse(c"state_first");
                }
            } else if name.len() >= 3 && name.starts_with(b"ofd") {
                if !received_ofd_parse(name, value) {
                    return refuse(c"state_ofd");
                }
            } else if !received_store_parse(name_text, value, false) {
                return refuse(c"state_store");
            }
        }
        text = &value_text[end..];
    }
    if !text.is_empty() || seen != (1u32 << BLOBS) - 1 {
        return refuse(c"state_missing");
    }
    if c_api::m5_complete(t) == 0 {
        return 0;
    }
    STATE.tables_tick.set(t);
    1
}

/// "first<k>=<hex>" (`first`) or "store<k>=<hex>" into slot k's received store; false refused (the two last
/// branches of pjoin_tables_parse's loop).
fn received_store_parse(name_text: &[u8], value: &[u8], first: bool) -> bool {
    let mut k: u32 = 0;
    let scanned = if first {
        c_api::scan_first_name_at(name_text, &mut k)
    } else {
        c_api::scan_store_name_at(name_text, &mut k)
    };
    let lengths = if first { &STATE.first_received_bytes } else { &STATE.store_received_bytes };
    let chars = value.len();
    if scanned != 1
        || k < 2
        || k as usize > SLOTS
        || lengths.at(k as usize) != 0
        || !chars.is_multiple_of(2)
        || chars / 2 > BLOCK_MAX_BYTES
        || chars == 0
    {
        return false;
    }
    let rows = if first { &STATE.first_received } else { &STATE.store_received };
    if !rows.with_mut(|rows| hex_get(value, &mut rows[k as usize][..chars / 2])) {
        return false;
    }
    lengths.set_at(k as usize, (chars / 2) as u32);
    true
}

/// "ofd<k>=<hex>" into slot k's received OFD_MEMORY entries; false refused.
pub(super) fn parse_ofd_slot(name: &[u8]) -> Option<usize> {
    if name.len() <= 3 || !name.starts_with(b"ofd") {
        return None;
    }
    let mut k = 0usize;
    for &b in &name[3..] {
        if !b.is_ascii_digit() || k > SLOTS {
            return None;
        }
        k = k * 10 + usize::from(b - b'0');
    }
    if (2..=SLOTS).contains(&k) { Some(k) } else { None }
}

/// One slot's received entries, from its name and value; false when they are not of the expected form.
fn received_ofd_parse(name: &[u8], value: &[u8]) -> bool {
    let Some(k) = parse_ofd_slot(name) else {
        return false;
    };
    let entry_hex = 2 * size_of::<OfdEntry>();
    let chars = value.len();
    if STATE.ofd_received_count.at(k) != 0
        || chars == 0
        || !chars.is_multiple_of(entry_hex)
        || chars / entry_hex > OFD_MAX
    {
        return false;
    }
    let count = chars / entry_hex;
    if !hex_get(value, c_api::ofd_rx_bytes(k, count)) {
        return false;
    }
    STATE.ofd_received_count.set_at(k, count as u32);
    true
}

#[cfg(test)]
mod tests {
    use super::parse_ofd_slot;

    #[test]
    fn parse_ofd_slot_accepts_only_guest_slots_2_to_8() {
        for k in 2..=8usize {
            let name = [b'o', b'f', b'd', b'0' + k as u8];
            assert_eq!(parse_ofd_slot(&name), Some(k));
        }
        for bad in [&b"ofd"[..], b"ofd0", b"ofd1", b"ofd9", b"ofd2x", b"ofd-2", b"store2"] {
            assert_eq!(parse_ofd_slot(bad), None);
        }
    }
}
