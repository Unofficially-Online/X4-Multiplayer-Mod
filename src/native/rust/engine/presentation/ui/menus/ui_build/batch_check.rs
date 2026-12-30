//! A whole received batch walked without running anything (C's check part): the version, the record count, every
//! record's head, kind, flags and family, every claimed call's arguments decoded by the check pass (strings are
//! taken into the slot's pool on the way and dropped again at the end). One malformed record stops the batch.
use x4::{Address, CText};

use super::arguments_decode::{Marks, decode};
use super::c_api::{self, RecordReader};
use super::types::{
    ARGS, CLAIMS, FAMILY_BUILD, FLAG_AFTER, FLAG_REACH, FLAG_SCOPED, HEAD, KIND_CALL, KIND_LUA, KIND_PLOT,
    LUA_MAX, PLOT_BOX_BYTES, PLOT_XFORM_BYTES, RECORD_HEAD, RECORDS_MAX, VERSION,
};

/// The batch of the received batch at `rx`, walked: true when well-formed, else false with `why`.
pub fn batch_ok(rx: Address, why: &mut CText) -> bool {
    let x = c_api::rx_mut(rx);
    let length = x.length as usize;
    if length < HEAD || x.buf[0] != VERSION || x.buf[1] == 0 || x.buf[1] as usize > RECORDS_MAX {
        *why = CText::of(c"ui_build_batch");
        return false;
    }
    let records = u32::from(x.buf[1]);
    let mut at = HEAD;
    x.strings = 0;
    x.pool_length = 0;
    for record in 0..records {
        let x = c_api::rx_mut(rx);
        if length.wrapping_sub(at) < RECORD_HEAD {
            *why = CText::of(c"ui_build_batch");
            return false;
        }
        let head = &x.buf[at..at + RECORD_HEAD];
        let (kind, id, flags) = (head[0], u32::from(head[1]), u32::from(head[2]));
        let n = usize::from(head[3]) | usize::from(head[4]) << 8;
        at += RECORD_HEAD;
        if n > length.wrapping_sub(at)
            || (kind == KIND_CALL && flags & !(FLAG_AFTER | FLAG_REACH) != 0)
            || (kind == KIND_LUA && flags & !FLAG_SCOPED != 0)
            || (kind == KIND_PLOT && flags != 0)
        {
            *why = CText::of(c"ui_build_batch");
            return false;
        }
        if kind == KIND_LUA {
            if id == 0 || id > LUA_MAX || c_api::families() & c_api::lua_family(id) == 0 {
                *why = CText::of(c"ui_build_lua");
                return false;
            }
        } else if kind == KIND_PLOT {
            if id != 0 || c_api::families() & FAMILY_BUILD == 0 {
                *why = CText::of(c"ui_build_claim");
                return false;
            }
            let mut r = RecordReader::over(rx, at, n as u32, false);
            let mut gone = 0;
            if super::record_read::component(&mut r, record, &mut gone).0 < 0
                || super::record_read::component(&mut r, record, &mut gone).0 < 0
            {
                *why = CText::of(c"ui_build_record");
                return false;
            }
            super::record_read::bytes(&mut r, None, PLOT_BOX_BYTES as u32);
            super::record_read::bytes(&mut r, None, PLOT_XFORM_BYTES as u32);
            if !r.why.is_null() || r.at as usize != n {
                *why = CText::of(c"ui_build_record");
                return false;
            }
        } else if kind == KIND_CALL {
            if id as usize >= CLAIMS || c_api::families() & c_api::claim(id).family == 0 {
                *why = CText::of(c"ui_build_claim");
                return false;
            }
            if flags & FLAG_REACH != 0 && !c_api::claim(id).name.is(c"ExtendBuildPlot") {
                *why = CText::of(c"ui_build_batch");
                return false;
            }
            let mut r = RecordReader::over(rx, at, n as u32, false);
            let mut a = [0u64; ARGS];
            let mut marks = Marks::NONE;
            if decode(c_api::claim_spec(id), &mut r, record, &mut a, &mut marks) < 0 || r.at as usize != n {
                *why = CText::of(c"ui_build_record");
                return false;
            }
        } else {
            *why = CText::of(c"ui_build_batch");
            return false;
        }
        at += n;
    }
    let x = c_api::rx_mut(rx);
    if at != length {
        *why = CText::of(c"ui_build_batch");
        return false;
    }
    x.strings = 0;
    x.pool_length = 0;
    true
}
