//! This client's set ("id:code,...") and the configuration (the chunk and the 24 map colours), read from their text.
use x4::Ordering;

use super::c_api;
use super::state::STATE;
use super::types::{CHUNK_BYTES, CODES, MAX_OBJECTS};

/// The largest colour taken: 24 bits of red, green and blue.
const RGB_LARGEST: core::ffi::c_ulong = (1 << 24) - 1;

/// The byte at `at` of a NUL-ended text, its NUL past the slice reading as 0 (C's `*text`).
fn byte_at(text: &[u8], at: usize) -> u8 {
    text.get(at).copied().unwrap_or(0)
}

/// Takes the set whole from "id:code,..." (decimal runtime IDs, codes 1..24; "" clears); false when malformed, a
/// code is out of range or there are too many, and the old set stays (pcol_set_text).
pub fn set_text(text: &[u8]) -> bool {
    let mut ids = [0u64; MAX_OBJECTS];
    let mut codes = [0u8; MAX_OBJECTS];
    let mut n = 0usize;
    let mut at = 0usize;
    while byte_at(text, at) != 0 {
        let (id, end) = c_api::decimal_at(text, at);
        if end == at || byte_at(text, end) != b':' || id == 0 || n >= MAX_OBJECTS {
            return false;
        }
        at = end + 1;
        let (code, end) = c_api::decimal_at(text, at);
        if end == at || code < 1 || code > CODES as u64 {
            return false;
        }
        ids[n] = id;
        codes[n] = code as u8;
        n += 1;
        at = end;
        if byte_at(text, at) == b',' {
            at += 1;
            if byte_at(text, at) == 0 {
                return false;
            }
        } else if byte_at(text, at) != 0 {
            return false;
        }
    }
    STATE.count.swap(0, Ordering::SeqCst);
    for i in 0..n {
        STATE.ids[i].store(ids[i], Ordering::Relaxed);
        STATE.codes[i].store(codes[i], Ordering::Relaxed);
    }
    STATE.count.swap(n as i32, Ordering::SeqCst);
    STATE.sets.fetch_add(1, Ordering::SeqCst);
    true
}

/// Takes the chunk (`chunk`, already checked non-empty and shorter than the room) and the 24 colours "rrggbb,..." in
/// code order before the arming; false, nothing taken, when armed, absent or malformed (pcol_configure).
pub fn configure(chunk: Option<&[u8]>, colours: Option<&[u8]>) -> bool {
    let mut rgb = [0u32; CODES + 1];
    let (Some(chunk), Some(colours)) = (chunk, colours) else {
        return false;
    };
    if STATE.armed.is_set() || chunk.is_empty() || chunk.len() >= CHUNK_BYTES {
        return false;
    }
    let mut at = 0usize;
    for (code, slot) in rgb.iter_mut().enumerate().skip(1) {
        let (value, end) = c_api::hex_at(colours, at);
        if end != at + 6 || value > RGB_LARGEST {
            return false;
        }
        // strtoul returns 64 bits on LP64. The six-digit check above bounds the colour to 24.
        *slot = value as u32;
        at = end;
        if code < CODES {
            if byte_at(colours, at) != b',' {
                return false;
            }
            at += 1;
        }
    }
    if byte_at(colours, at) != 0 {
        return false;
    }
    STATE.chunk.with_mut(|room| {
        for (to, from) in room.iter_mut().zip(chunk) {
            *to = *from as core::ffi::c_char;
        }
        room[chunk.len()] = 0;
    });
    STATE.chunk_size.set(chunk.len());
    STATE.rgb.set(rgb);
    true
}
