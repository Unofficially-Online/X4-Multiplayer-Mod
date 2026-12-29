//! Run the traffic update once per view in the zone's sector.
use core::ffi::CStr;

use x4::data::mass_traffic_object::proposed::LAST_UPDATE_TIME;
use x4::{Address, os, thread};

use super::c_api as c;
use super::networks_read::{LIMIT, Objects};
use super::queues_log::{self, Source};
use super::types::{OBSERVE, OFF, VIEW, VIEWS};
use super::{watch_log, x4_needs};
use crate::perf::switches;

/// Whether the renderer writes nothing into X4's traffic objects (default) or holds their times (`0`). `t` and a
/// number behind it make each of its updates that many milliseconds longer, for tests only.
const SWITCH: &CStr = c"X4MP_PICTURE_STILL";
/// The renderer writes nothing.
const STILL: i32 = 2;
/// It holds the last update times and puts them back, as until 0.29.1.
const HOLDS: i32 = 0;

/// The switch's text: the mode and the milliseconds.
fn setting(text: &[u8]) -> (i32, u32) {
    let mut parts = text.split(|&byte| byte == b't');
    let mode = if parts.next() == Some(b"0") { HOLDS } else { STILL };
    let digits = parts.next().and_then(|digits| core::str::from_utf8(digits).ok());
    (mode, digits.and_then(|digits| digits.parse::<u8>().ok()).map_or(0, u32::from))
}

/// True only in the current thread's own traffic pass.
pub fn ours() -> bool {
    let thread = c::pass_thread.get();
    thread != 0 && thread == os::thread_id()
}

/// Suppress this pass's writes in observe mode, the renderer's writes in view mode.
pub fn skip(ours: bool) -> bool {
    c::mode.get() == if ours { OBSERVE } else { VIEW }
}

/// Clear the mark seen by the hook before releasing the pass.
fn leave() {
    c::set_hook_skip(0);
    c::pass_thread.set(0);
}

/// First arm clears pass counters independently of the join and queue tables.
pub fn reset() {
    c::mode.set(OFF);
    leave();
    c::set_hook_only(0);
    c::clear_render();
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let (still, stretch) = setting(text.get(..length).unwrap_or(&[]));
    c::still.set(still);
    c::stretch.set(stretch);
    c::grown.set(0);
    c::near_count.set(0);
    c::near_apart.set(0);
    c::relative.set(0);
    c::draw_skipped.set(0);
    c::filter_skipped.set(0);
    c::place_skipped.set(0);
    c::take_kept();
    c::turned_kept.set(0);
    c::turned_righted.set(0);
    c::turned_left.set(0);
    c::turned_step.set(0);
    c::turned_full.set(0);
    c::turned_metres.set(0.0);
    c::calls.set(0);
    c::zones.set(0);
    for k in 0..2 {
        c::clear_pair(k);
    }
}

/// Preserve last-update words in observe mode across the reentrant call to X4.
fn update(network: Address, zone: Address, view: Address) {
    let mut times = [0u64; LIMIT];
    let saved = (c::mode.get() == OBSERVE).then(|| Objects::read(network));
    if let Some(objects) = &saved {
        for (&object, time) in objects.entries().iter().zip(&mut times) {
            c::read_into(object.offset(LAST_UPDATE_TIME), time);
        }
    }
    c::pass_thread.set(os::thread_id());
    // The stubs know the pass by its stack (x4/ui/traffic_hook.h), on a Mac not by the thread's number.
    let mark = core::ptr::from_ref(&times).addr() as i64;
    if c::mode.get() == OBSERVE {
        c::set_hook_skip(mark);
    } else {
        c::set_hook_only(mark);
    }
    if c::render_inside() == network {
        c::count_met();
    }
    // No render call in there and none begun until the end: what was kept back is the pass's own.
    let calls = c::render_calls();
    let alone = c::render_inside().is_null();
    let before = c::render_kept();
    x4_needs::update(network, zone, view);
    let kept = c::render_kept();
    if alone && c::render_calls() == calls {
        c::add_refused(kept - before);
    }
    leave();
    if c::mode.get() == VIEW {
        c::set_hook_only(1);
    }
    c::count_calls();
    if let Some(objects) = saved {
        for (&object, &time) in objects.entries().iter().zip(&times) {
            object.offset(LAST_UPDATE_TIME).store_plain(time);
        }
    }
}

/// Later than any member window. Preserve the original bits when restoring the timestamp.
const HELD: u64 = 1.0e300_f64.to_bits();

/// A nested render leaves an existing hold to its owner.
fn hold_time(previous: Option<u64>) -> Option<u64> {
    previous.filter(|&time| time != HELD)
}

/// The render pass leaves the network it is in for the one it was in before.
fn leave_render(outer: Address) {
    if c::stretch.get() != 0 {
        thread::sleep(c::stretch.get());
    }
    c::enter_render(outer);
}

/// Only the simulation pass advances traffic in view mode, even if a menu hides the scene. The start and end stubs
/// keep the renderer from starting a member's window and from writing its time, so nothing is written here: our
/// pass can be in the same network on its own thread, and it read the held time (published 0.29.0.3, one split).
pub fn render(network: Address, zone: Address, view: Address) {
    c::count_call(c::RENDER);
    if c::mode.get() != VIEW || network.is_null() || ours() {
        x4_needs::update(network, zone, view);
        return;
    }
    // In this order: for the pass no render call is about when `inside` is empty and `calls` stands still.
    let outer = c::enter_render(network);
    c::count_render();
    if c::still.get() != HOLDS {
        x4_needs::update(network, zone, view);
        leave_render(outer);
        return;
    }
    let objects = Objects::read(network);
    let mut saved = [None; LIMIT];
    let mut count = 0;
    for (&object, time) in objects.entries().iter().zip(&mut saved) {
        let at = object.offset(LAST_UPDATE_TIME);
        *time = hold_time(at.read());
        if time.is_some() {
            at.store_plain(HELD);
            count += 1;
        }
    }
    x4_needs::update(network, zone, view);
    leave_render(outer);
    for (&object, time) in objects.entries().iter().zip(saved) {
        if let Some(bits) = time {
            object.offset(LAST_UPDATE_TIME).store_plain(bits);
        }
    }
    c::add_held(count);
    if objects.entries().len() >= LIMIT {
        c::count_render_full();
    }
}

/// Enter only when a view belongs to this sector and no other pass is in flight.
pub fn run(network: Address, zone: Address) {
    if c::mode.get() == OFF || network.is_null() || zone.is_null() || c::pass_thread.get() != 0 {
        return;
    }
    let sector = x4_needs::sector(zone);
    let count = c::shape_count();
    let watched = watch_log::watching(network);
    if sector.is_null() || count <= 0 {
        if watched {
            c::count_nopoint();
        }
        return;
    }
    let camera = x4_needs::camera();
    let mut any = false;
    for i in 0..(count as u32).min(VIEWS as u32) {
        let point = c::point(i);
        if point.is_null() || c::point_sector(i) != sector {
            continue;
        }
        if watched {
            c::count_passes();
            watch_log::note(watch_log::PASS, 0);
        }
        if !any {
            c::count_zones();
            any = true;
        }
        update(network, zone, x4_needs::prepare_view(i, point, camera));
    }
    if watched && !any {
        c::count_nopoint();
    }
    if any {
        queues_log::note(network, Source::Pass);
    }
}

/// Time ownership for the native render hook.
#[cfg(test)]
mod tests {
    use super::{HELD, HOLDS, STILL, hold_time, setting};

    /// Unset, unknown and odd texts are the default; only `0` holds.
    #[test]
    fn the_switch() {
        for text in [&b""[..], b"2", b"1", b"x", b"2t", b"2t999", b"tt"] {
            assert_eq!(setting(text), (STILL, 0), "{text:?}");
        }
        assert_eq!(setting(b"0"), (HOLDS, 0));
        assert_eq!(setting(b"0t3"), (HOLDS, 3));
        assert_eq!(setting(b"2t40"), (STILL, 40));
    }

    /// An outer hold, an unreadable object and ordinary time words take distinct paths.
    #[test]
    fn render_saves_readable_times_once() {
        assert_eq!(hold_time(None), None);
        assert_eq!(hold_time(Some(HELD)), None);
        for time in [0.0_f64, -0.0, 5.0, f64::NAN] {
            assert_eq!(hold_time(Some(time.to_bits())), Some(time.to_bits()));
        }
    }
}
