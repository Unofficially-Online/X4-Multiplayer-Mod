//! Gate methods for arming a pilot window, transferring slots and exchanging pilot records.
use core::ffi::CStr;

use x4::float::{to_u32_c, to_u64_c};
use x4::lua::Lua;
use x4::math::{floor, isfinite};
use x4::{Address, Row, registry};

use super::c_api as c;
use super::types::{BYTES, DELAY_MAX, LOCAL_RING, Packet, Record, SCRIPT, SLOTS, TICK_MAX, WIRE};
use super::window_arm::Window;
use super::{
    handover_apply, presence_write, proposal_read, record_decode, record_encode, records_latch, status_write,
    why_write,
};
use crate::perf::sector_owner;

/// Only finite whole numbers can name ticks, masks or slots.
fn whole(value: f64) -> bool {
    isfinite(value) && floor(value) == value
}

/// Select the source up to the first NUL, as for a C string.
fn source(text: Option<&[u8]>) -> u32 {
    match text.and_then(|t| t.split(|&byte| byte == 0).next()) {
        Some(b"script") => SCRIPT,
        Some(b"wire") => WIRE,
        _ => 0,
    }
}

/// The arming path checks only the upper bound of stop before its C conversion.
pub fn inputs(lua: &mut Lua) -> i32 {
    let manifest = c::manifest_text(lua.text_c(1));
    let kind = source(lua.text(2));
    let (delay, start, stop, suppress) = (lua.number(3), lua.number(4), lua.number(5), lua.number(6));
    let valid = kind != 0
        && whole(delay)
        && (0.0..=f64::from(DELAY_MAX)).contains(&delay)
        && whole(start)
        && (1.0..=TICK_MAX as f64).contains(&start)
        && whole(stop)
        && stop <= TICK_MAX as f64
        && (suppress == 0.0 || suppress == 1.0);
    let ok = valid
        && Window {
            source: kind,
            delay: to_u32_c(delay),
            start: to_u64_c(start),
            stop: to_u64_c(stop),
            suppress: to_u32_c(suppress),
        }
        .arm(manifest);
    lua.push_flag(ok);
    1
}

/// The optional second mask defaults to zero and describes rejoining players.
pub fn absent(lua: &mut Lua) -> i32 {
    let (mask, rejoin) = (lua.number(1), lua.number(2));
    let limit = f64::from(1_u32 << SLOTS);
    let ok = c::accept_ui() != 0
        && whole(mask)
        && mask > 0.0
        && mask < limit
        && whole(rejoin)
        && (0.0..limit).contains(&rejoin)
        && handover_apply::arm(to_u32_c(mask), to_u32_c(rejoin));
    lua.push_flag(ok);
    1
}

/// The host is never transferred or removed by a join record.
fn guest(slot: f64) -> bool {
    c::accept_ui() != 0 && c::running() != 0 && whole(slot) && (2.0..=f64::from(SLOTS)).contains(&slot)
}

/// Apply the agreed first input tick of a guest against the current issued tick.
pub fn handover(lua: &mut Lua) -> i32 {
    let (slot, tick) = (lua.number(1), lua.number(2));
    let ok = guest(slot)
        && whole(tick)
        && tick > 0.0
        && handover_apply::handover(to_u32_c(slot), to_u64_c(tick), c::issued());
    lua.push_flag(ok);
    1
}

/// Cancel a transfer with the current wire lookahead.
pub fn abort(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let ok = guest(slot) && handover_apply::abort(to_u32_c(slot), c::issued(), c::lookahead());
    lua.push_flag(ok);
    1
}

/// Push a complete nonempty diagnostic, or nil when unavailable or truncated.
fn report(lua: &mut Lua, enabled: bool, out: &mut [u8], write: fn(&mut Row<'_>)) -> i32 {
    let n = if enabled {
        let mut row = Row::begin(out);
        write(&mut row);
        row.end()
    } else {
        0
    };
    if n != 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// Serialize all guest slots when the absence mask is active.
pub fn absent_state(lua: &mut Lua) -> i32 {
    let enabled = c::accept_ui() != 0 && c::absent.get() != 0;
    report(lua, enabled, &mut [0; 512], presence_write::state)
}

/// Restore the join package's presence state before the first resumed tick.
pub fn absent_restore(lua: &mut Lua) -> i32 {
    let saved = c::saved_text(lua.text_c(1));
    lua.push_flag(c::accept_ui() != 0 && handover_apply::restore(saved));
    1
}

/// Even a refused status request passes through the gate's completion check.
pub fn status(lua: &mut Lua) -> i32 {
    lua.push_status_row(c"pilot_inputs_status", &mut [0; 16384], |row| {
        if c::accept_ui() == 0 {
            return 0;
        }
        status_write::status(row);
        row.end()
    });
    1
}

/// Return the most recent frame receipt for an armed window.
pub fn frame(lua: &mut Lua) -> i32 {
    let enabled = c::accept_ui() != 0 && c::armed.get() != 0;
    report(lua, enabled, &mut [0; 96], status_write::frame)
}

/// Pending captures use the same generous ring buffer as the C method.
pub fn pending(lua: &mut Lua) -> i32 {
    let enabled = c::accept_ui() != 0 && c::armed.get() != 0;
    let mut out = [0; 2 * LOCAL_RING * (2 * BYTES + 48)];
    report(lua, enabled, &mut out, status_write::pending)
}

/// Return the short stop report while regular status polling has stopped.
pub fn why(lua: &mut Lua) -> i32 {
    report(lua, c::accept_ui() != 0, &mut [0; 1024], why_write::write)
}

/// Read either the current native channels for observation or the client's pending proposal.
fn sample(native: bool) -> Result<Packet, &'static CStr> {
    if c::accept_ui() == 0 || c::phase() != 3 || c::running() == 0 || (native && c::armed.get() == 0) {
        return Err(c"ui");
    }
    let mut packet = [0; BYTES];
    if native {
        let mut record = Record::default();
        proposal_read::native(c::issued(), &mut record)?;
        record_encode::encode(&record, &mut packet);
    } else {
        proposal_read::capture(c::issued(), |bytes| packet = bytes)?;
    }
    Ok(packet)
}

/// Success returns the hex packet alone and refusal returns nil followed by a reason.
fn proposal(lua: &mut Lua, native: bool) -> i32 {
    match sample(native) {
        Ok(packet) => {
            let mut hex = [0; 2 * BYTES + 1];
            record_encode::hex(&packet, &mut hex);
            lua.push_text(&hex[..2 * BYTES]);
            1
        }
        Err(why) => {
            lua.push_nil();
            lua.push_text(why.to_bytes());
            2
        }
    }
}

/// Capture the client's proposal once per issued tick.
pub fn capture(lua: &mut Lua) -> i32 {
    proposal(lua, false)
}

/// Observe native channels without staging a record.
pub fn native_capture(lua: &mut Lua) -> i32 {
    proposal(lua, true)
}

/// Count any refused wire admission, including malformed text and a failed UI check.
pub fn apply(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let text = lua.text(2);
    let mut packet = [0; BYTES];
    let ok = c::accept_ui() != 0
        && c::running() != 0
        && c::phase() == 3
        && whole(slot)
        && (1.0..=f64::from(SLOTS)).contains(&slot)
        && text.is_some_and(|t| t.len() == 2 * BYTES && record_decode::unhex(t, &mut packet).is_some())
        && records_latch::stage(to_u32_c(slot), || packet, c::issued());
    if !ok && c::armed.get() != 0 && c::source.get() == WIRE {
        c::count_failure();
    }
    lua.push_flag(ok);
    1
}

/// A valid slot always returns the saved ID, even without an exactly representable runtime ID. Behind them: 1 while one PC
/// works out the place the ship is in for all (sector sharing), else 0. Then where that player's PC told the ship is, six numbers
/// (`sector_owner::told_place`), if it did.
pub fn ship(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    if c::accept_ui() == 0
        || c::armed.get() == 0
        || !whole(slot)
        || slot < 1.0
        || slot > f64::from(c::slot_count.get())
    {
        lua.push_nil();
        return 1;
    }
    let i = to_u32_c(slot) - 1;
    let mut saved = [0; 17];
    Row::begin(&mut saved).append_hex64(c::saved_id(i as usize));
    let runtime = c::slot(i).runtime();
    if runtime != 0 && runtime < (1_u64 << 53) {
        lua.push_number(runtime as f64);
    } else {
        lua.push_nil();
    }
    lua.push_text(&saved[..16]);
    let has_owner = || registry::find(runtime).is_some_and(|ship| sector_owner::has_owner(Address::of(ship)));
    lua.push_flag(sector_owner::requested() && has_owner());
    let Some(place) = sector_owner::told_place(i + 1, runtime) else { return 3 };
    place.into_iter().for_each(|own| lua.push_number(own.into()));
    9
}

/// Report the compile-time slot limit without binding the UI thread.
pub fn slots_max(lua: &mut Lua) -> i32 {
    lua.push_number(f64::from(SLOTS));
    1
}

/// Windows' MAX_PATH: the longest early-second file path taken, in UTF-16 units with its 0.
const MAX_PATH: usize = 260;

/// The launcher's earlier common second from the file at `path` for the arm second `arm` (0 when it does not
/// apply: see the comment inside).
fn early_second(path: &[u8], arm: f64) -> f64 {
    // The path is UTF-8, read up to its first NUL as C does; the file's first two numbers are the early second and
    // the arm second it was written for. 0 when the path is empty or not UTF-8, the file cannot be opened or read,
    // its text is not two numbers, it was written for another arm second, or the early second is not above 0 and
    // below `arm`.
    let path = path.split(|&byte| byte == 0).next().unwrap_or_default();
    let mut wide = [0u16; MAX_PATH];
    if path.is_empty() || !isfinite(arm) || x4::os::utf8_to_utf16(path, &mut wide).is_none() {
        return 0.0;
    }
    let Some(mut file) = x4::os::File::open_read_shared(&wide) else {
        return 0.0;
    };
    // At most 63 bytes are read, so the text always ends in a 0 for the number reader.
    let mut text = [0u8; 64];
    let got = file.read_some(&mut text[..63]).unwrap_or(0);
    if got == 0 {
        return 0.0;
    }
    // sscanf "%lf %lf": two numbers, each after optional white space (strtod skips it itself).
    let (early, used) = x4::crt::parse_f64(&text);
    if used == 0 {
        return 0.0;
    }
    let (session, used_second) = x4::crt::parse_f64(&text[used..]);
    // NaN fails every comparison and so reads as no early second.
    if used_second != 0 && session == arm && early > 0.0 && early < arm { early } else { 0.0 }
}

/// gate.arm_early(file path, arm second): the launcher's earlier common second to load at, or 0 when there is
/// none. Asked every frame in the start menu; reads one small file and binds to no thread.
pub fn arm_early(lua: &mut Lua) -> i32 {
    let early = lua.text(1).map_or(0.0, |path| early_second(path, lua.number(2)));
    lua.push_number(early);
    1
}
