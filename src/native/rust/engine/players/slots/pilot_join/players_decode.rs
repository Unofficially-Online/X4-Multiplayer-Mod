//! The joiner's side of pilot_players: the session's text parsed into each slot's received IDs.
use x4::CText;

use super::c_api;
use super::state::{IDS_MAX_U32, STATE};
use super::types::{SLOTS, STEP_CONSTRUCT, STEP_SEAT, STEPS, SlotReceived};

/// `text` advanced by C's `text += used` (a `used` past the text's 0 is C reading beyond it: a panic here).
fn advance(text: &[u8], used: i32) -> &[u8] {
    let at = usize::try_from(used).expect("pilot_players: a negative %n");
    text.get(at..).expect("pilot_players: %n past the text")
}

/// Refuse with `why` (pjoin_resume_why) and answer 0.
fn refuse(why: &'static core::ffi::CStr) -> i32 {
    STATE.resume_why.set(CText::of(why));
    0
}

/// pilot_players (pjoin_state's text) parsed into the received table: 1 parsed, 0 refused (pjoin_resume_why). The
/// construct's and the seat's ranges must be the whole list of IDs, one behind the other (pjoin_parse_players).
pub fn parse(text: Option<&[u8]>) -> i32 {
    let mut mask: u32 = 0;
    let mut used: i32 = 0;
    STATE.received.fill(SlotReceived::ZERO);
    STATE.received_mask.set(0);
    STATE.session_mask.set(0);
    let Some(mut text) = text else {
        return refuse(c"players_head");
    };
    if c_api::scan_mask_at(text, &mut mask, &mut used) != 1 || mask & 1 != 0 || mask >= 1u32 << SLOTS {
        return refuse(c"players_head");
    }
    text = advance(text, used);
    while !text.is_empty() {
        let mut k: u32 = 0;
        if c_api::scan_slot_at(text, &mut k, &mut used) != 1
            || k < 2
            || k as usize > SLOTS
            || (mask >> (k - 1)) & 1 == 0
        {
            return refuse(c"players_slot");
        }
        text = advance(text, used);
        if text.starts_with(b"none") {
            text = &text[4..];
            continue;
        }
        match STATE.received.with_mut(|rx| slot_parse(&mut rx[k as usize], &mut text, &mut used)) {
            Ok(()) => {}
            Err(why) => return refuse(why),
        }
        STATE.received_mask.set(STATE.received_mask.get() | 1u32 << (k - 1));
    }
    STATE.session_mask.set(mask);
    1
}

/// One slot's "c0-c1,s0-s1,b0-b1;<id>:<created>:<tick>,..." into `r`, `text` advanced past it; the refusal's
/// reason on a mismatch (the body of pjoin_parse_players' loop for slot k).
fn slot_parse(
    r: &mut SlotReceived,
    text: &mut &[u8],
    used: &mut i32,
) -> Result<(), &'static core::ffi::CStr> {
    for step in 0..STEPS {
        let mut a: u32 = 0;
        let mut b: u32 = 0;
        if c_api::scan_range_at(text, step as u32, &mut a, &mut b, used) != 2 || b < a {
            return Err(c"players_range");
        }
        r.range[step][0] = a;
        r.range[step][1] = b;
        *text = advance(text, *used);
    }
    if text.first() == Some(&b';') {
        *text = &text[1..];
        loop {
            let mut id: u64 = 0;
            let mut created: u64 = 0;
            let mut tick: u32 = 0;
            if r.n >= IDS_MAX_U32 || c_api::scan_id_at(text, &mut id, &mut created, &mut tick, used) != 3 {
                return Err(c"players_ids");
            }
            r.ids[r.n as usize] = id;
            r.created[r.n as usize] = created;
            r.tick[r.n as usize] = tick;
            r.n += 1;
            *text = advance(text, *used);
            if text.first() != Some(&b',') {
                break;
            }
            *text = &text[1..];
        }
    }
    let ([first, construct], [seat, end]) = (r.range[STEP_CONSTRUCT], r.range[STEP_SEAT]);
    if first != 0 || seat != construct || seat > end || end != r.n || r.n == 0 {
        return Err(c"players_count");
    }
    r.listed = 1;
    Ok(())
}
