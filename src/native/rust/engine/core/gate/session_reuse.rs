//! Lua calls that hand a finished session over to a fresh gate copy at the start menu.
use core::ffi::CStr;

use x4::c::{c_char, c_int, c_uint};
use x4::lua::Lua;
use x4::{CText, Row};

use super::c_api as c;
use super::state;
use super::types::ReleasedSession;

/// Return one numeric Lua result, including the negative refusal codes.
fn reply(lua: &mut Lua, value: i32) -> i32 {
    lua.push_number(f64::from(value));
    1
}

/// Enable reuse before the registry is set. A second call may change the eviction flag.
/// 4 (6 with eviction): this X4 made a universe before (map_again's floor).
pub fn runtime_ids_again(lua: &mut Lua) -> i32 {
    let allowed = c::reuse_mode_c() == 0 || c::reuse_on_c() != 0;
    if allowed {
        let n = lua.number(1);
        c::enable_reuse_c();
        c::evict_reused_c(i32::from(n == 2.0 || n == 6.0));
        c::foreign_reused_c(i32::from(n == 4.0 || n == 6.0));
    }
    reply(lua, i32::from(allowed))
}

/// The probe distinguishes a fresh copy, a finished one, and the one still playing.
pub fn spent(lua: &mut Lua) -> i32 {
    let state = if c::used_c() == 0 { 0 } else { 1 + c::stats_active_c() };
    reply(lua, state)
}

/// Save the original read-only sections before this copy installs any hooks.
pub fn image_take(lua: &mut Lua) -> i32 {
    reply(lua, c::take_image_c(c::running_image_c()))
}

/// The start name is safe to query only after the session has stopped.
fn menu() -> i32 {
    if c::used_c() != 0 && c::stats_active_c() == 0 { c::reuse_menu_c() } else { 0 }
}

/// Return the number of differing ranges or the image helper's refusal code.
pub fn unhook(lua: &mut Lua) -> i32 {
    let used = i32::from(c::used_c() != 0);
    reply(lua, c::unhook_image_c(used, c::stats_active_c(), menu()))
}

/// Expose the section counts and changed ranges recorded by this copy.
pub fn image_status(lua: &mut Lua) -> i32 {
    let mut text = [0u8; 1400];
    let n = c::image_status_c(text.as_mut_ptr().cast(), text.len());
    lua.push_text(&text[..n as usize]);
    1
}

/// Report the exact state the probe found when searching loaded copies.
pub fn again_state(lua: &mut Lua) -> i32 {
    let mut text = [0u8; 160];
    let n = {
        let mut row = Row::begin(&mut text);
        row.append_text("used=").append_int(c::used_c());
        row.append_text(" active=").append_int(c::reuse_active_c());
        row.append_text(" reason=").append_uint(c::stats_reason_c());
        row.append_text(" issued=").append_u64(c::issued());
        row.append_text(" boot=").append_int(c::boot_mode.get());
        row.append_text("/").append_int(c::boot_phase.get());
        row.len()
    };
    lua.push_text(&text[..n]);
    1
}

/// Supply the executable base just for the clock reset before a new copy starts; argument 1 = 1
/// (native_gate_gravidar_again_zero) also zeroes the radar clock kept from the finished session.
pub fn again_clock_reset(lua: &mut Lua) -> i32 {
    let original = c::image_base();
    let zero = lua.number(1) == 1.0;
    if original.is_null() {
        c::image.set(c::running_image_c());
    }
    let previous = if c::reuse_on_ui_c() != 0 || c::used_c() == 0 { c::reset_speech_c() } else { -1.0 };
    if previous >= 0.0 {
        c::mark_radar_reused_c();
        let _ = c::zero_radar_clock_c(c_int::from(zero));
    }
    c::image.set(original);
    lua.push_number(previous);
    1
}

/// Drop the old world's extra player references after teardown.
pub fn players_drop(lua: &mut Lua) -> i32 {
    reply(lua, if menu() == 1 { c::drop_players_c() } else { -2 })
}

/// Refuse in the same order as the C gate, before stopping the watch or touching storage.
fn refusal(used: i32, active: i32, menu: i32, clean: i32) -> Option<&'static CStr> {
    if used == 0 || active != 0 {
        Some(c"active")
    } else if menu != 1 {
        Some(c"menu")
    } else if clean == 0 {
        Some(c"image")
    } else {
        None
    }
}

/// The worker ledger and the report refer to the C allocator's registered owner slots.
pub fn gate_release(used: i32, active: i32, menu: i32, clean: i32, out: *mut c_char, cap: usize) -> i32 {
    let repeated = state::RELEASED_SESSION.get().done != 0;
    if !repeated {
        if let Some(why) = refusal(used, active, menu, clean) {
            return refused(out, cap, why, 0);
        }
        c::reuse_stop_watch_c();
        let workers = c::reuse_workers_c();
        if workers != 0 {
            return refused(out, cap, c"threads:unknown", workers);
        }
        c::give_back_all_c(); // reads shape_order's table: before the buffers
        let mut buffers: c_uint = 0;
        let bytes = c::session_free_c(&mut buffers);
        state::RELEASED_SESSION.set(ReleasedSession { done: 1, bytes, buffers, ..ReleasedSession::ZERO });
    }
    report(out, cap, repeated)
}

/// C's gate_release_refused: the refusal line; a count of live workers names the threads (numbers through the
/// C unit's snprintf, so the line is C's in either build).
fn refused(out: *mut c_char, cap: usize, why: &'static CStr, alive: i32) -> i32 {
    let mut row = Row::begin_c(out, cap);
    row.append_text("release=refused why=");
    if alive > 0 {
        row.append_text("threads:").format_i32(c"%d", alive);
    } else {
        row.append_ctext(CText::of(why));
    }
    row.length()
}

/// C's gate_release_report: what the release freed, live virtual memory, lost owners and the largest kept sites
/// (C's text; numbers through the C unit's snprintf).
fn report(out: *mut c_char, cap: usize, repeated: bool) -> i32 {
    let mut kept = [0u8; 600];
    let mut given = [0u8; 120];
    let mut held: i64 = 0;
    c::give_back_text_c(given.as_mut_ptr().cast(), given.len());
    c::sites_text_c(kept.as_mut_ptr().cast(), kept.len(), 8, &mut held);
    let session = state::RELEASED_SESSION.get();
    let mut row = Row::begin_c(out, cap);
    row.append_text(if repeated { "release=done" } else { "release=1" });
    row.append_text(" freed_mb=").format_f64(c"%.1f", session.bytes as f64 / 1048576.0);
    row.append_text(" buffers=").format_u32(c"%u", session.buffers);
    row.append_text(" threads=0 virtual_mb=").format_f64(c"%.1f", c::virtual_live_c() as f64 / 1048576.0);
    row.append_text(" sites_mb=").format_f64(c"%.1f", held as f64 / 1048576.0);
    row.append_text(" lost=").format_u32(c"%u", c::session_lost_c());
    row.append_text(" given=").append_chars(&given);
    row.append_text(" kept=");
    if kept[0] != 0 {
        row.append_chars(&kept);
    } else {
        row.append_text("-");
    }
    row.length()
}

/// Bound the Lua result even if the C formatter reports a truncated line.
pub fn release(lua: &mut Lua) -> i32 {
    let mut text = [0u8; 900];
    let n = gate_release(
        i32::from(c::used_c() != 0),
        c::stats_active_c(),
        menu(),
        c::reuse_clean_c(),
        text.as_mut_ptr().cast(),
        text.len(),
    );
    lua.push_text(&text[..(n.max(0) as usize).min(text.len() - 1)]);
    1
}

/// A missing menu export and a dirty image both protect a finished session's buffers.
#[test]
fn refusal_precedes_worker_shutdown() {
    assert_eq!(refusal(0, 0, 0, 0), Some(c"active"));
    assert_eq!(refusal(1, 1, 1, 0), Some(c"active"));
    assert_eq!(refusal(1, 0, -1, 0), Some(c"menu"));
    assert_eq!(refusal(1, 0, 0, 1), Some(c"menu"));
    assert_eq!(refusal(1, 0, 1, 0), Some(c"image"));
    assert_eq!(refusal(1, 0, 1, 1), None);
}
