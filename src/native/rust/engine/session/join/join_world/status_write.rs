//! The JOIN status row's join world texts (C's jcw_text, join_nav_fields_text, join_agent_fields_text,
//! join_attn_high_text) and an AGENT record's field as a number (join_agent_field). Each text is written as C's
//! snprintf calls write it, call for call (one x4::Row per call): a call's text cut at the buffer's end and ended by
//! 0, its full length answered, and C's tests on that length (a cut call ends the text) kept as they are.
use x4::Row;
use x4::c::cstr;

use super::c_api;
use super::records::{AGENT_FLAG_COUNT, AGENT_MADE, AGENT_VALUES, AgentRecord};

/// The capture's timed parts C keeps (C's JCW_MAX, capture/walk.h).
pub const JCW_MAX: usize = 96;
/// The slowest parts the cap_world text shows.
const JCW_SHOWN: usize = 8;
/// The NAV fields counted per field (C's JOIN_NAVF_COUNT, admit/nav.h).
pub const NAVF_COUNT: u32 = 10;
/// The AGENT fields counted per field (C's JOIN_AGENT_FIELDS, flight_1.h).
pub const AGENT_FIELDS: u32 = (AGENT_MADE_FIELD + AGENT_MADE) as u32;
/// The first of the limits of its making.
pub const AGENT_MADE_FIELD: usize = AGENT_VALUES + AGENT_FLAG_COUNT + 5;
/// The level fixes attn_high keeps (C's JOIN_ATTN_HIGH_IDS, admit/attention.h).
pub const ATTN_IDS: u32 = 8;
/// The room attn_high keeps free before another entry (C's `at + 40 < cap`).
const ATTN_ENTRY_ROOM: usize = 40;
/// What UCRT's "%s" prints for a NULL text.
const NULL_TEXT: &[u8] = b"(null)";

/// A separator before every piece but the first (C's `k ? "," : ""`).
fn after(not_first: bool, separator: &'static str) -> &'static str {
    if not_first { separator } else { "" }
}

/// snprintf(out + at, cap - at, ...): `write` writes the call's pieces as a status row (x4::Row: integers as C's
/// conversions write them, also at their widest in the test program's widest mode); the answer is its full length.
fn print(out: &mut [u8], at: usize, write: impl FnOnce(&mut Row<'_>)) -> usize {
    let rest = out.get_mut(at..).unwrap_or_default();
    if let Some(first) = rest.first_mut() {
        *first = 0;
    }
    let mut call = Row::begin(rest);
    write(&mut call);
    call.len()
}

/// A C text as "%s" prints it (UCRT's "(null)" for NULL).
fn name(text: Option<&[u8]>) -> &[u8] {
    text.unwrap_or(NULL_TEXT)
}

/// The text's first byte set to 0 (C's `out[0] = 0`: a buffer of 0 bytes is a fault in both).
fn clear(out: &mut [u8]) {
    out[0] = 0;
}

/// jcw_text: the capture's eight slowest parts, "name:ms" by "," (the first of equal times first); "-" for none.
pub fn capture_world(out: &mut [u8]) {
    let cap = out.len();
    let n = c_api::jcw_count_c() as usize;
    let mut used = [false; JCW_MAX];
    let mut at = 0usize;
    clear(out);
    for k in 0..JCW_SHOWN.min(n) {
        let mut best: Option<usize> = None;
        for (i, taken) in used.iter().enumerate().take(n) {
            if !taken && best.is_none_or(|b| c_api::jcw_us_c(i as u32) > c_api::jcw_us_c(b as u32)) {
                best = Some(i);
            }
        }
        let Some(best) = best else { break };
        used[best] = true;
        let text = cstr(c_api::jcw_name_c(best as u32));
        let ms = c_api::jcw_us_c(best as u32) / 1000;
        let written = print(out, at, |p| {
            p.append_text(after(k > 0, ",")).append_chars(name(text)).append_text(":").append_u64(ms);
        });
        if written >= cap - at {
            break;
        }
        at += written;
    }
    if at == 0 {
        print(out, 0, |p| {
            p.append_text("-");
        });
    }
}

/// join_nav_fields_text: the NAV admission's per-field counts by ":" (a cut field ends the text).
pub fn nav_fields(out: &mut [u8]) {
    let cap = out.len();
    let mut used = 0usize;
    clear(out);
    for f in 0..NAVF_COUNT {
        let count = c_api::nav_field_c(f);
        let written = print(out, used, |p| {
            p.append_text(after(f > 0, ":")).append_u64(count);
        });
        if written >= cap - used {
            return;
        }
        used += written;
    }
}

/// join_agent_fields_text: "name:records" for every AGENT field that differed, by ","; "-" when none (also when
/// the first one is cut).
pub fn agent_fields(out: &mut [u8]) {
    let cap = out.len();
    let mut used = 0usize;
    clear(out);
    for i in 0..AGENT_FIELDS {
        if used >= cap {
            break;
        }
        let count = c_api::agent_field_c(i);
        if count == 0 {
            continue;
        }
        let text = Some(c_api::AGENT_FIELD_NAMES[i as usize].to_bytes());
        let first = used == 0;
        let written = print(out, used, |p| {
            p.append_text(after(!first, ",")).append_chars(name(text)).append_text(":").append_u64(count);
        });
        if written >= cap - used {
            break;
        }
        used += written;
    }
    if used == 0 {
        print(out, 0, |p| {
            p.append_text("-");
        });
    }
}

/// The uncarried classes, each with its count. Leave the same 24-byte margin as the C status writer.
pub fn steer_classes(out: &mut [u8]) {
    print(out, 0, |row| {
        row.append_text("-");
    });
    let mut at = 0;
    for i in 0..super::steer_capture::OTHER_CLASSES {
        let key = c_api::steer_class_key_c(i);
        if key == 0 || at + 24 >= out.len() {
            break;
        }
        at += print(out, at, |row| {
            row.append_text(after(i > 0, ","));
            row.append_hex(key).append_text(":").append_uint(c_api::steer_class_n_c(i));
        });
    }
}

/// join_attn_high_text: the kept level fixes at 7 or more, "portable:joiner>session" by ","; "-" for none.
pub fn attn_high(out: &mut [u8]) {
    let cap = out.len();
    let n = c_api::attn_high_count_c();
    if n == 0 {
        print(out, 0, |p| {
            p.append_text("-");
        });
        return;
    }
    clear(out);
    let mut at = 0usize;
    let mut i = 0u32;
    while i < n && at + ATTN_ENTRY_ROOM < cap {
        let (portable, from, to) =
            (c_api::attn_high_portable_c(i), c_api::attn_high_from_c(i), c_api::attn_high_to_c(i));
        at += print(out, at, |p| {
            p.append_text(after(i > 0, ","));
            p.append_hex64(portable).append_text(":").append_uint(from).append_text(">").append_uint(to);
        });
        i += 1;
    }
}

/// join_agent_field: field `f` of an AGENT record as a number (values, flag bytes, the five counts, the limits of
/// its making).
pub fn agent_field(r: &AgentRecord, f: u32) -> u32 {
    let f = f as usize;
    if f < AGENT_VALUES {
        return r.value[f];
    }
    if f < AGENT_VALUES + AGENT_FLAG_COUNT {
        return u32::from(r.flag[f - AGENT_VALUES]);
    }
    if f >= AGENT_MADE_FIELD {
        return r.made[f - AGENT_MADE_FIELD];
    }
    let counts = [r.waypoints, r.pending, r.members, r.formation].map(u32::from);
    counts.get(f - AGENT_VALUES - AGENT_FLAG_COUNT).copied().unwrap_or(r.waited)
}
