//! Publish a generated helper or post a rebuild event with the release join's time.
use x4::Address;
use x4::c::Opaque;
use x4::data::{nav_helper, thread_state};

use super::types::{GENERATE, KEY_NONE, REGENERATE};
use super::{c_api as c, model_read, release_wait, tiles_apply, timing};

/// Record the worker's elapsed time at the first ready point.
pub fn mark_ready() {
    if c::work_us.get() == 0 && c::build_start.get() != 0 {
        c::work_us.set(timing::since(c::build_start.get()));
    }
}

/// The TLS override can be absent or return a missing thread block.
fn set_time(time: f64) {
    let block = c::tls_block();
    if !block.is_null() {
        block.offset(thread_state::GAME_TIME).store_plain(time);
    }
}

/// A failed wait still requires the ordinary publication, held tile swaps and release marker.
#[derive(Clone, Copy)]
enum Release {
    /// Pass through to the original callback without waiting.
    Direct,
    /// A stop ended the wait before a release time was available.
    Escaped,
    /// The release join supplied the simulation time to stamp.
    Joined(f64),
}

impl Release {
    /// Use the publish argument for generation and the current build's cache for a rebuild.
    fn wait(cache: Option<Address>) -> Self {
        c::locked(|| {
            if c::active.get() == 0
                || c::background.get() == 0
                || c::snapped.get() == 0
                || c::build_released.get() != 0
                || (cache.is_none() && c::build_kind.get() != REGENERATE)
            {
                return Self::Direct;
            }
            mark_ready();
            let entered = release_wait::wait(cache.unwrap_or_else(|| c::build_cache.get()));
            let time = c::game_time.get();
            if entered { Self::Joined(time) } else { Self::Escaped }
        })
    }

    /// Publish completion under the lock only after the original callback returned.
    fn finish(self) {
        if !matches!(self, Self::Direct) {
            c::locked(|| c::build_released.set(1));
        }
    }
}

/// Site 5 stamps the helper before setting worker time and calling the native publisher.
pub fn publish(cache: Opaque, id: u64, record: Opaque) -> u64 {
    if c::lock_ready() == 0 {
        return c::publish(cache, id, record);
    }
    release_wait::slow_down();
    let release = Release::wait(Some(Address::new(cache.value())));
    if let Release::Joined(time) = release {
        if !record.is_null() {
            Address::new(record.value()).offset(nav_helper::proposed::TIME).store_plain(time);
        }
        set_time(time);
    }
    let result = c::publish(cache, id, record);
    release.finish();
    result
}

/// Site 8 swaps the tiles before dispatching the event, including during shutdown.
pub fn post(object: Opaque, event: Opaque, mut time: f64) -> u64 {
    if c::lock_ready() == 0 {
        return c::post(object, event, time);
    }
    if c::build_kind.get() == REGENERATE {
        release_wait::slow_down();
    }
    let release = Release::wait(None);
    if !matches!(release, Release::Direct) {
        tiles_apply::swap();
    }
    if let Release::Joined(at) = release {
        time = at;
        set_time(at);
    }
    let result = c::post(object, event, time);
    release.finish();
    result
}

/// NPCSlotsValidatedEvent's interior.
const SLOTS_OWNER: usize = 0x18;
/// Whether that interior's plan was rebuilt; the session hears of such a one now.
const SLOTS_AGAIN: usize = 0x20;

/// A plan the session had at the join and this joiner built again; never one without a portable key.
fn slots_known(id: u64) -> bool {
    if c::skip_count.get() == 0 || c::join_tick.get() > c::skip_until.get() {
        return false;
    }
    let mut class = KEY_NONE;
    let key = c::world_key(id, &mut class);
    if class == KEY_NONE {
        return false;
    }
    let hash = model_read::fold(0xcbf29ce484222325, key);
    let hash = model_read::fold(hash, u64::from(class));
    c::skip_built(model_read::fold(hash, u64::from(GENERATE)))
}

/// Sites 11 to 14 tell the scripts of a new floor plan. The session heard of a known one long ago.
pub fn slots_post(object: Opaque, event: Opaque, time: f64, at_once: u8) -> u64 {
    if !event.is_null() && c::skip_count.get() != 0 {
        let at = Address::new(event.value());
        let id = at.offset(SLOTS_OWNER).load_plain::<u64>();
        if at.offset(SLOTS_AGAIN).load_plain::<u8>() == 0 && id != 0 && slots_known(id) {
            c::slots_quiet.set(c::slots_quiet.get().wrapping_add(1));
            c::free_event(event);
            return 0;
        }
    }
    c::post_slots(object, event, time, at_once)
}
