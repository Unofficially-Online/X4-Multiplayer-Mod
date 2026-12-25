//! Admit the slots' reports as a single transaction. Parsing completes before taking the octree lock.
use core::fmt::{self, Write};

use x4::CText;

use super::types::{CLIENTS, GATE_CLIENTS_MAX, REPORT_BITS, REPORT_BYTES, Report};
use super::{apart_track, c_api as c, order_compute, report_encode};

/// A missing report leaves the slot's previous completion set intact.
type Admission = [Option<Report>; GATE_CLIENTS_MAX];

/// The wire accepts only lowercase hex.
fn digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

/// Decode the four-byte cursor and the following completion bits.
fn decode(field: &[u8]) -> Option<Report> {
    if field.len() != 2 * REPORT_BYTES {
        return None;
    }
    let mut bytes = [0; REPORT_BYTES];
    for (byte, pair) in bytes.iter_mut().zip(field.chunks_exact(2)) {
        *byte = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(Report {
        first: u64::from(u32::from_le_bytes(bytes[..4].try_into().ok()?)),
        bits: bytes[4..].try_into().ok()?,
        seen: 1,
        pad: [0; 4],
    })
}

/// Require exactly one field per client, even for a silent slot.
fn parse(payload: &[u8], clients: usize) -> Option<Admission> {
    let mut fields = payload.split(|&byte| byte == b',');
    let mut reports = [None; GATE_CLIENTS_MAX];
    for report in &mut reports[..clients] {
        let field = fields.next()?;
        if !field.is_empty() {
            *report = Some(decode(field)?);
        }
    }
    fields.next().is_none().then_some(reports)
}

/// The cursor itself is incomplete. The first bit describes the index after it.
fn covers(report: Report, index: u64) -> bool {
    if report.seen == 0 {
        return false;
    }
    if index <= report.first {
        return index < report.first;
    }
    let bit = index - report.first - 1;
    bit < REPORT_BITS as u64 && report.bits[bit as usize / 8] >> (bit % 8) & 1 != 0
}

/// Keep an equal cursor's new bit set and ignore an older cursor.
fn update(reports: &[Option<Report>]) {
    for (i, &incoming) in reports.iter().enumerate() {
        let Some(report) = incoming else {
            continue;
        };
        let place = c::entry(&c::slot_reports, i);
        let old = place.get();
        if old.seen == 0 || report.first >= old.first {
            place.set(report);
            c::add_reports();
        }
    }
}

/// Mark each index just once when every playing slot covers it.
fn mark(clients: usize, silent: u32) {
    c::silent.set(silent);
    for index in c::shown_index()..c::next_index.get() {
        let place = order_compute::at(index);
        let mut item = place.get();
        if item.agreed != 0 {
            continue;
        }
        let all =
            (0..clients).all(|k| silent >> k & 1 != 0 || covers(c::entry(&c::slot_reports, k).get(), index));
        if all {
            item.agreed = 1;
            place.set(item);
            c::agreed_total.set(c::agreed_total.get().wrapping_add(1));
            if silent != 0 {
                c::add_unheard();
            }
        }
    }
}

/// A receipt retains the prefix that fits and counts the entire text, as snprintf does.
struct Receipt<'a> {
    /// Destination, including room for the terminator.
    out: &'a mut [u8],
    /// Total bytes requested, even when the destination truncates the row.
    len: usize,
}

impl Write for Receipt<'_> {
    /// Reserve the final byte for the terminator.
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let limit = self.out.len().saturating_sub(1);
        let start = self.len.min(limit);
        self.len += text.len();
        let end = self.len.min(limit);
        self.out[start..end].copy_from_slice(&text.as_bytes()[..end - start]);
        Ok(())
    }
}

/// End the text with a zero whenever there is room. A text that does not fit whole counts as none.
fn finish(text: Receipt<'_>) -> i32 {
    let Receipt { out, len } = text;
    if out.is_empty() {
        return 0;
    }
    let end = len.min(out.len() - 1);
    out[end] = 0;
    if end == len { len as i32 } else { 0 }
}

/// Write the agreed state under the lock.
fn receipt(tick: u64, out: &mut [u8]) -> i32 {
    let shown = c::shown_index();
    let total = c::agreed_total.get();
    let next = c::next_index.get();
    let hash = c::keys_hash.get();
    let mut text = Receipt { out, len: 0 };
    let _ = write!(text, "OCT_1|{tick}|{shown}|{total}|{next}|{hash:016x}");
    finish(text)
}

/// The players are in different sectors: the agreement ends here.
fn part(out: &mut [u8]) -> i32 {
    c::locked(apart_track::begin);
    let mut text = Receipt { out, len: 0 };
    let _ = text.write_str("OCT_1|apart");
    finish(text)
}

/// Apply an admission even when the caller's receipt buffer turns out to be too small.
pub fn agree(tick: u64, clients: u32, payloads: CText, silent: u32, out: &mut [u8]) -> i32 {
    if !report_encode::enabled() || payloads.is_null() || !(1..=CLIENTS).contains(&clients) {
        return 0;
    }
    if payloads.bytes() == Some(b"apart".as_slice()) {
        return part(out);
    }
    let mask = (1 << clients) - 1;
    let silent = silent & mask;
    if silent == mask {
        return 0;
    }
    let clients = clients as usize;
    let Some(reports) = payloads.bytes().and_then(|text| parse(text, clients)) else {
        return 0;
    };
    c::enter();
    update(&reports[..clients]);
    mark(clients, silent);
    let length = receipt(tick, out);
    c::leave();
    length
}
