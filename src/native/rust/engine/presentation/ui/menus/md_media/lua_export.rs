//! Lua: gate.md_media(1), gate.md_media_frame([how]) (md_fullscreen's upkeep runs there too), gate.md_media_answer(seq),
//! gate.md_media_question(), gate.md_media_status() (the probe, the replay core, the bots; frame thread).
use x4::Row;
use x4::lua::Lua;
use x4::{float, math};

use crate::presentation::ui::menus::md_fullscreen::end_scenes;

use super::answer_apply::answer;
use super::c_api;
use super::calls_end;
use super::frame_apply::frame;
use super::questions_find::{actor, question, question_of};
use super::session_arm::arm;
use super::status_write::status;

/// gate.md_media(1): 1 armed (C: lua_md_media).
pub fn md_media(lua: &mut Lua) -> i32 {
    let armed = lua.number(1) == 1.0 && Lua::has_userdata() && c_api::accept_ui() && arm();
    lua.push_flag(armed);
    1
}

/// gate.md_media_frame(): the pictures the table holds (C: lua_md_media_frame). A save the session needs passes how
/// far it goes, a few steps before X4 is asked: 1 ends the running calls that ask nothing, 2 also every full-screen
/// scene a player could end, 3 every call and every full-screen scene. The second number is how many ended.
pub fn md_media_frame(lua: &mut Lua) -> i32 {
    let (mut n, mut ended) = (0, 0);
    if c_api::accept_ui() {
        let how = lua.number(1);
        if how >= 1.0 {
            ended = calls_end::end(how >= 3.0);
        }
        if how >= 2.0 {
            ended += end_scenes(how >= 3.0);
        }
        n = frame();
        let _ = c_api::fullscreen_frame(); // md_fullscreen installs and keeps its table here too
    }
    lua.push_number(f64::from(n));
    lua.push_number(f64::from(ended));
    2
}

/// Both notification lookups require an exact, nonzero sequence on the UI thread.
fn sequence(lua: &mut Lua) -> u32 {
    let seq = lua.number(1);
    if c_api::accept_ui() && (1.0..=4_294_967_295.0).contains(&seq) && math::floor(seq) == seq {
        float::to_u32_c(seq)
    } else {
        0
    }
}

/// gate.md_media_answer(seq[, slot]) returns 1 raised, 0 gone, -1 scope refused.
pub fn md_media_answer(lua: &mut Lua) -> i32 {
    let seq = sequence(lua);
    let slot = lua.number(2);
    let k = if (2.0..=f64::from(c_api::player_slots())).contains(&slot) && math::floor(slot) == slot {
        float::to_u32_c(slot)
    } else {
        1
    };
    let raised = if seq != 0 { answer(seq, k) } else { 0 };
    lua.push_number(f64::from(raised));
    1
}

/// gate.md_media_actor(seq) returns a decimal ID. Lua numbers cannot hold all runtime bits.
pub fn md_media_actor(lua: &mut Lua) -> i32 {
    let seq = sequence(lua);
    let id = if seq != 0 { actor(seq) } else { 0 };
    let mut out = [0u8; 24];
    let n = if id != 0 {
        let mut row = Row::begin(&mut out);
        row.append_u64(id);
        row.length()
    } else {
        0
    };
    lua.push_text(&out[..n.max(0) as usize]);
    1
}

/// gate.md_media_question([1]) returns the interaction ID and owner, optionally for this monitor.
pub fn md_media_question(lua: &mut Lua) -> i32 {
    let here = lua.number(1) == 1.0;
    let (id, owner) = if !c_api::accept_ui() {
        (0, 0)
    } else if here {
        question_of(true)
    } else {
        let id = question();
        (id, if id != 0 { question_of(false).1 } else { 0 })
    };
    lua.push_number(f64::from(id));
    lua.push_number(f64::from(owner));
    2
}

/// gate.md_media_status(): the MD_MEDIA_STATUS row; an empty text when srow_done answers 0 or less, as C (C:
/// lua_md_media_status).
pub fn md_media_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 1600];
    out[0] = 0;
    let answer = {
        let mut row = Row::begin(&mut out);
        status(&mut row);
        super::calls_write::write(&mut row);
        row.end()
    };
    let n = c_api::status_done(&mut out, answer);
    lua.push_text(&out[..usize::try_from(n).unwrap_or(0)]);
    1
}

/// gate.speech_line_picture(1|0) selects the requesting player's own call.
pub fn speech_line_picture(lua: &mut Lua) -> i32 {
    let on = c_api::accept_ui() && super::pictures_find::line_set(i32::from(lua.number(1) == 1.0)) != 0;
    lua.push_flag(on);
    1
}
