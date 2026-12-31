//! The capture ring's rows: one written per captured call, and all of them since the last call written as the
//! text gate.ui_missions_rows answers ("tick:op:name:id,...").
use x4::{CText, Row};

use super::c_api::{self, OP_MISSION};
use super::state::{STATE, bump};
use super::types::{C_SKIPLINE, CONV_KINDS, CapturedRow, RING};

/// One row for gate.ui_missions_rows; counted as lost when the ring is full (uimis_note).
pub fn write_row(op: u32, kind: u32, id: u64) {
    let head = STATE.row_head.get();
    if head.wrapping_sub(STATE.row_tail.get()) >= RING {
        bump(&STATE.counts.rows_lost);
        return;
    }
    let row = CapturedRow { tick: c_api::issued(), id, op: op as u8, kind: kind as u8 };
    STATE.rows.set_at((head % RING) as usize, row);
    STATE.row_head.set(head.wrapping_add(1));
}

/// The name a row shows: the export's, the conversation global's, or the answer's.
fn row_name(row: CapturedRow) -> CText {
    if u32::from(row.op) == OP_MISSION {
        c_api::export_name(row.kind)
    } else if usize::from(row.kind) < CONV_KINDS {
        c_api::conversation_name(row.kind)
    } else if row.kind == C_SKIPLINE {
        CText::of(c"DialogSkipLine")
    } else {
        CText::of(c"RaisePlayerInteractionEvent")
    }
}

/// "tick:op:name:id,..." of the rows since the last call into `out`, as many as fit whole: their length, 0 when
/// none (uimis_rows_text). `out` must hold at least one byte (C writes its first byte unchecked).
pub fn write_rows_text(out: &mut [u8]) -> i32 {
    let mut n = 0usize;
    out[0] = 0;
    while STATE.row_tail.get() != STATE.row_head.get() {
        let row = STATE.rows.at((STATE.row_tail.get() % RING) as usize);
        let name = row_name(row);
        let room = out.len() - n;
        let more = {
            let mut part = Row::begin(&mut out[n..]);
            part.append_text(if n != 0 { "," } else { "" });
            part.append_u64(row.tick).append_text(":").append_uint(u32::from(row.op)).append_text(":");
            part.append_ctext(name).append_text(":").append_u64(row.id);
            part.length()
        };
        if more < 0 || more as usize >= room {
            break;
        }
        n += more as usize;
        STATE.row_tail.set(STATE.row_tail.get().wrapping_add(1));
    }
    n as i32
}

#[cfg(test)]
mod tests {
    use super::super::persons_hand;
    use super::super::types::{KINDS, PERSON};
    use super::*;

    /// Every number behind the C table has a name without a read of that table: the handover's its export's.
    #[test]
    fn no_number_reads_past_the_table() {
        for kind in KINDS as u8..=u8::MAX {
            let name = row_name(CapturedRow { tick: 0, id: 0, op: OP_MISSION as u8, kind });
            let expected = if kind == PERSON { persons_hand::NAME } else { c"?" };
            assert_eq!(name.bytes(), Some(expected.to_bytes()), "{kind}");
        }
    }

    /// The row a handover leaves is read back whole; the shipped script asks for the rows on every PC.
    #[test]
    fn a_handovers_row_is_read_back() {
        let row = CapturedRow { tick: 1860, id: 1_961_611, op: OP_MISSION as u8, kind: PERSON };
        STATE.rows.set_at(0, row);
        STATE.row_tail.set(0);
        STATE.row_head.set(1);
        let mut out = [0; 128];
        let length = write_rows_text(&mut out) as usize;
        assert_eq!(&out[..length], b"1860:72:SignalObjectWithNPCSeedAndMissionID:1961611");
        assert_eq!(write_rows_text(&mut out), 0);
    }
}
