//! The record's wire codec (C: pilot_stock/record.h): encode, decode with every check, and the receipt's
//! FNV-1a 64. Little endian throughout; the layout is in types.rs and in record.h's header comment.
use super::c_api::{FOOT_CONTEXT, FOOT_GET_UP, FOOT_SEAT_CLICK, foot_armed, pilot_early};
use super::types::{
    BYTES_MAX, EVENT, EVENTS_MAX, Event, FLAG_AIM, FLAG_CURSOR, FLAG_FIRE, FLAG_PICK, FLAG_VIEW, FLAGS_KNOWN,
    FLY_KNOWN, FLY_SHIFT, HEAD, KIND_ACTION, KIND_RANGE, KIND_SPACE, KIND_STATE, LEDGER_BIT, PICK,
    PICK_EVENTS_MAX, REPLAY, Record, SETA_REASONS, SPACE_HELD, STEER_ASSIST, STEER_MANUAL, VERSION,
};
use super::verdict_decide::{ACTION_SETA, verdict};

/// `value`'s four bytes at `out[at..at + 4]`, little endian.
fn put_u32(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// The four bytes at `bytes[at..at + 4]` as a little-endian word.
fn get_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// The pick's float i of nine (point 0..3, vector 4..7, distance 8), as C's `f` pointer picks it.
fn pick_float(r: &mut Record, i: usize) -> &mut f32 {
    if i < 4 {
        &mut r.pick_point[i]
    } else if i < 8 {
        &mut r.pick_vector[i - 4]
    } else {
        &mut r.pick_distance
    }
}

/// The pick's float i of nine, read (point 0..3, vector 4..7, distance 8).
fn pick_value(r: &Record, i: usize) -> f32 {
    if i < 4 {
        r.pick_point[i]
    } else if i < 8 {
        r.pick_vector[i - 4]
    } else {
        r.pick_distance
    }
}

/// The bytes `encode` writes for `r`: the head, the events, the pick, the ledger when it fits.
pub fn encoded_length(r: &Record) -> usize {
    let n = HEAD + EVENT * r.count as usize + if r.flags & FLAG_PICK != 0 { PICK } else { 0 };
    if r.has_ledger != 0 && n + 4 <= BYTES_MAX { n + 4 } else { n }
}

/// The record's bytes into `out` (C: pstk_encode); its length.
pub fn encode(r: &Record, out: &mut [u8]) -> usize {
    out[0] = VERSION;
    out[1] = r.flags;
    out[2..4].copy_from_slice(&r.capture16.to_le_bytes());
    for i in 0..3 {
        put_u32(out, 4 + 4 * i, r.cursor[i].to_bits());
    }
    for i in 0..3 {
        put_u32(out, 16 + 4 * i, r.aim[i].to_bits());
    }
    out[28] = r.steer | r.fly << FLY_SHIFT;
    out[29] = r.view;
    put_u32(out, 30, r.fov.to_bits());
    out[34..42].copy_from_slice(&r.target.to_le_bytes());
    out[42] = r.count as u8;
    for (i, event) in r.events.iter().take(r.count as usize).enumerate() {
        let at = HEAD + EVENT * i;
        let head = (u16::from(event.kind) << 14) | event.id;
        out[at..at + 2].copy_from_slice(&head.to_le_bytes());
        put_u32(out, at + 2, event.value);
    }
    let mut n = HEAD + EVENT * r.count as usize;
    if r.flags & FLAG_PICK != 0 {
        // after the events: ID, point, vector, distance
        out[n..n + 8].copy_from_slice(&r.pick.to_le_bytes());
        for i in 0..9 {
            put_u32(out, n + 8 + 4 * i, pick_value(r, i).to_bits());
        }
        n += PICK;
    }
    // players/input/pilot_early.h: what the sender had replayed at the capture tick
    if r.has_ledger != 0 && n + 4 <= BYTES_MAX {
        out[42] |= LEDGER_BIT;
        put_u32(out, n, r.ledger);
        n += 4;
    }
    n
}

/// Whether a flags byte holds known flags only (C: `in[1] & ~PSTK_FLAGS_KNOWN`): every bit has been a flag since
/// the stall mark, so it always holds, in C as here.
#[allow(clippy::bad_bit_mask)]
fn flags_known(flags: u8) -> bool {
    flags & !FLAGS_KNOWN == 0
}

/// The record's head checks before anything is written (version, flags, count, length); the event count and
/// ledger length, or None (C: the first checks of pstk_decode).
fn head_check(input: &[u8]) -> Option<(usize, usize)> {
    let length = input.len();
    if length < HEAD || input[0] != VERSION || !flags_known(input[1]) {
        return None;
    }
    let ledger = if pilot_early() && input[42] & LEDGER_BIT != 0 { 4 } else { 0 };
    let events = usize::from(if ledger != 0 { input[42] & 0x7f } else { input[42] });
    if events > EVENTS_MAX {
        return None;
    }
    let picks = input[1] & FLAG_PICK != 0;
    if length != HEAD + EVENT * events + if picks { PICK } else { 0 } + ledger
        || (picks && events > PICK_EVENTS_MAX)
    {
        return None;
    }
    Some((events, ledger))
}

/// Whether the record's head passes C's first checks (before pstk_decode writes the record).
pub fn head_ok(input: &[u8]) -> bool {
    head_check(input).is_some()
}

/// The view, cursor, aim and steering checks of a record whose head was read (C: pstk_decode's middle).
fn values_check(input: &[u8], r: &mut Record) -> bool {
    if r.flags & FLAG_VIEW != 0 {
        if r.view > 3 || !r.fov.is_finite() {
            return false;
        }
    } else if r.view != 0 || r.target != 0 || r.fov.to_bits() != 0 {
        return false;
    }
    for i in 0..3 {
        let cursor = get_u32(input, 4 + 4 * i);
        r.cursor[i] = f32::from_bits(cursor);
        if !r.cursor[i].is_finite() || (r.flags & FLAG_CURSOR == 0 && cursor != 0) {
            return false;
        }
        let aim = get_u32(input, 16 + 4 * i);
        r.aim[i] = f32::from_bits(aim);
        if !r.aim[i].is_finite() || (r.flags & FLAG_AIM == 0 && aim != 0) {
            return false;
        }
    }
    !(r.steer > (1 | STEER_MANUAL | STEER_ASSIST)
        || r.fly & !FLY_KNOWN != 0
        || (r.flags & FLAG_AIM == 0 && r.steer != 0))
}

/// One event's checks (C: pstk_decode's event loop body); false refuses the record.
fn event_check(x: &Event) -> bool {
    if x.id >= 512 {
        return false;
    }
    let v = x.value;
    // GET_UP: a click on the own seat; the SETA key: X4's reason, told by the player's own PC (session/seta)
    let click = u32::from(x.id) == FOOT_GET_UP && (v & 0xff) == FOOT_SEAT_CLICK;
    let told = i32::from(x.id) == ACTION_SETA && v <= SETA_REASONS;
    if x.kind == KIND_ACTION && v != 0 && !click && !told {
        return false;
    }
    let most = if x.kind == KIND_SPACE && x.id == 8 { 1 | SPACE_HELD } else { 1 };
    if (x.kind == KIND_STATE || x.kind == KIND_SPACE) && v > most {
        return false;
    }
    if x.kind == KIND_SPACE && x.id != 8 && !(foot_armed() && u32::from(x.id) == FOOT_CONTEXT) {
        return false;
    }
    if x.kind == KIND_RANGE && !f32::from_bits(v).is_finite() {
        return false;
    }
    !(x.kind != KIND_SPACE && verdict(u32::from(x.kind), i32::from(x.id)) != REPLAY)
}

/// The pick after the events: only with the primary trigger; finite numbers, a component, a distance >= 0.
fn pick_read(input: &[u8], r: &mut Record) -> bool {
    let at = HEAD + EVENT * r.count as usize;
    if r.flags & FLAG_FIRE == 0 {
        return false;
    }
    for b in 0..8 {
        r.pick |= u64::from(input[at + b]) << (8 * b);
    }
    for i in 0..9 {
        let f = pick_float(r, i);
        *f = f32::from_bits(get_u32(input, at + 8 + 4 * i));
        if !f.is_finite() {
            return false;
        }
    }
    r.pick != 0 && r.pick_distance >= 0.0
}

/// The record in `input` decoded into `r` with every check (C: pstk_decode); `r` is written as C writes it.
pub fn decode(input: &[u8], r: &mut Record) -> bool {
    let Some((events, ledger)) = head_check(input) else {
        return false;
    };
    let length = input.len();
    *r = Record::default(); // C's memset: the padding too
    r.flags = input[1];
    r.capture16 = u16::from_le_bytes([input[2], input[3]]);
    r.count = events as u32;
    r.steer = input[28] & ((1 << FLY_SHIFT) - 1);
    r.fly = input[28] >> FLY_SHIFT;
    r.view = input[29];
    if ledger != 0 {
        r.has_ledger = 1;
        r.ledger = get_u32(input, length - 4);
    }
    r.fov = f32::from_bits(get_u32(input, 30));
    r.target = u64::from_le_bytes(input[34..42].try_into().expect("eight bytes"));
    if !values_check(input, r) {
        return false;
    }
    for i in 0..events {
        let at = HEAD + EVENT * i;
        let head = u16::from_le_bytes([input[at], input[at + 1]]);
        let x = &mut r.events[i];
        x.kind = (head >> 14) as u8;
        x.id = head & 0x3fff;
        x.value = get_u32(input, at + 2);
        if !event_check(&r.events[i]) {
            return false;
        }
    }
    r.flags & FLAG_PICK == 0 || pick_read(input, r)
}

/// FNV-1a 64 of `bytes`, starting from `h` (C: pstk_fnv).
pub fn fnv(bytes: &[u8], mut h: u64) -> u64 {
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}
