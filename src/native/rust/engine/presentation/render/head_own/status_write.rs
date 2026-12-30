//! The HEAD_OWN row, written as C's status calls wrote it, with the camera's head links now.
use x4::data::{
    camera, camera_movement_controller as link_class, cockpit_head_camera_movement_controller as head,
};
use x4::{Address, Ordering, Row};

use super::c_api;
use super::owners_resolve::{own, slot_of};
use super::state::STATE;
use super::types::{HEADS_BYTES, LINKS, MODE_OBSERVE, MODE_OFF, MODE_ON};
use crate::players::camera::{pilot_eye, pilot_walk_camera};

/// The camera's head links as text, like "1+2"; "0" none, "-" unreadable, '?' not a player's (C's `heads[40]`).
pub struct HeadsText {
    /// The text's bytes (ASCII).
    bytes: [u8; HEADS_BYTES],
    /// How many bytes are the text.
    len: usize,
}

impl HeadsText {
    /// The text as written.
    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }

    /// The text replaced by `text` (C's snprintf(out, capacity, text) of a short constant).
    fn set(&mut self, text: &[u8]) {
        self.bytes[..text.len()].copy_from_slice(text);
        self.len = text.len();
    }

    /// One head's slot appended: "+" before every one but the first, then the digit k % 10, or '?' for 0.
    fn push_slot(&mut self, k: u32) {
        if self.len != 0 {
            self.bytes[self.len] = b'+';
            self.len += 1;
        }
        // k % 10 is below 10: the digit's byte.
        self.bytes[self.len] = if k != 0 { b"0123456789"[(k % 10) as usize] } else { b'?' };
        self.len += 1;
    }
}

/// The camera's head links now, read only on the frame thread, and whether one of them is another slot's
/// (hown_heads_now).
pub fn heads_now() -> (HeadsText, bool) {
    let universe_at = c_api::universe_now();
    let mut text = HeadsText { bytes: [0; HEADS_BYTES], len: 0 };
    let mut foreign = false;
    let own_slot = own();
    let chain = if universe_at.is_null() || STATE.head_vtable.get() == 0 {
        None
    } else {
        universe_at
            .offset(x4::data::universe::proposed::PLAYER_CAMERA)
            .read::<Address>()
            .filter(|camera_at| !camera_at.is_null())
            .and_then(|camera_at| camera_at.offset(camera::MOVEMENT_CONTROLLER).read::<Address>())
    };
    let Some(mut link) = chain else {
        text.set(b"-");
        return (text, false);
    };
    let mut i = 0;
    while !link.is_null() && i < LINKS {
        let Some(vtable) = link.read::<usize>() else {
            break;
        };
        if vtable == STATE.head_vtable.get() {
            let k = link.offset(head::PLAYER_CONTROLLER).read::<Address>().map_or(0, slot_of);
            if k != 0 && k != own_slot {
                foreign = true;
            }
            if text.len + 4 < HEADS_BYTES {
                text.push_slot(k);
            }
        }
        let Some(next) = link.offset(link_class::proposed::NEXT).read::<Address>() else {
            break;
        };
        link = next;
        i += 1;
    }
    STATE.links.fetch_max(i64::from(i), Ordering::Relaxed);
    if text.len == 0 {
        text.set(b"0");
    }
    (text, foreign)
}

/// "installed=.. on=.. mode=on|observe|off asked=.. made=.. skipped=.. dropped=.. kept=.. plain=.. swept=..
/// dice=.. head=.. foreign=.. own=.. why=..", the camera's sites, then the sweep, the walks' length and end
/// and the pose's guard (hown_status; its caller answers status_end).
pub fn status(row: &mut Row, heads: &HeadsText) {
    let mode = STATE.mode.get();
    row.int("installed", STATE.installed.raw());
    row.int("on", i32::from(mode != MODE_OFF));
    row.text(
        "mode",
        if mode == MODE_ON {
            "on"
        } else if mode == MODE_OBSERVE {
            "observe"
        } else {
            "off"
        },
    );
    row.i64("asked", STATE.asked.load(Ordering::Relaxed));
    row.i64("made", STATE.made.load(Ordering::Relaxed));
    row.i64("skipped", STATE.skipped.load(Ordering::Relaxed));
    row.i64("dropped", STATE.dropped.load(Ordering::Relaxed));
    row.i64("kept", STATE.kept.load(Ordering::Relaxed));
    row.i64("plain", STATE.plain.load(Ordering::Relaxed));
    row.i64("swept", STATE.swept.load(Ordering::Relaxed));
    row.i64("dice", STATE.dice.load(Ordering::Relaxed));
    row.text("head", heads.as_str());
    row.i64("foreign", STATE.foreign.load(Ordering::Relaxed));
    row.uint("own", own());
    row.ctext("why", STATE.why.get());
    row.int("judge", STATE.judge_installed.raw())
        .append_text("/")
        .append_i64(c_api::judge_skipped())
        .append_text("/")
        .append_i64(c_api::judge_kept());
    row.ctext("judge_why", STATE.judge_why.get());
    row.int("blur", STATE.blur_installed.raw())
        .append_text("/")
        .append_i64(c_api::blur_skipped())
        .append_text("/")
        .append_i64(c_api::blur_kept());
    row.ctext("blur_why", STATE.blur_why.get());
    row.int("tele", STATE.tele_installed.raw())
        .append_text("/")
        .append_i64(c_api::tele_skipped())
        .append_text("/")
        .append_i64(c_api::tele_kept());
    row.ctext("tele_why", STATE.tele_why.get());
    row.i64("ext", c_api::ext_skipped()).append_text("/").append_i64(c_api::ext_kept());
    row.i64("stream", c_api::stream_skipped()).append_text("/").append_i64(c_api::stream_kept());
    row.i64("activate", c_api::activate_skipped()).append_text("/").append_i64(c_api::activate_kept());
    row.i64("own_view", STATE.own_views.load(Ordering::SeqCst));
    let global = c_api::blur_value();
    let value = if global.is_null() { None } else { global.read::<f32>() };
    if let Some(value) = value {
        row.fixed("blur_now", f64::from(value), 3);
    } else {
        row.text("blur_now", "-");
    }
    row.i64("sweeps", STATE.sweeps.load(Ordering::Relaxed));
    row.i64("links", STATE.links.load(Ordering::Relaxed));
    row.i64("cut", STATE.cut.load(Ordering::Relaxed));
    row.i64("dead", STATE.dead.load(Ordering::Relaxed));
    row.i64("pose", STATE.posed.load(Ordering::Relaxed))
        .append_text("/")
        .append_i64(STATE.gone.load(Ordering::Relaxed));
    pilot_walk_camera::own_shake::status(row);
    pilot_eye::holder_rest::status(row);
    super::own_look::status(row);
}

/// The head links for the HEAD_OWN row, a foreign one counted, before the row begins (hown_status's order).
pub fn heads_counted() -> HeadsText {
    let (heads, foreign) = heads_now();
    if foreign {
        STATE.foreign.fetch_add(1, Ordering::SeqCst);
    }
    heads
}
