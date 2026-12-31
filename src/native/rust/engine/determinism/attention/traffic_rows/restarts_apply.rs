//! Rebuild traffic at the common join tick, then test whether Zone::Move can run the pass.
use x4::data::mass_traffic_object::proposed::{CAMERA_STEP_TIME, ON, RESTART};
use x4::{Address, os, thread};

use super::c_api as c;
use super::networks_read::Objects;
use super::queues_log::{self, Source};
use super::{notes_set, views_apply, watch_log, x4_needs};
use crate::perf::sector_owner::craft;

/// Always make one attempt. Only a positive wait budget permits a second one.
fn switch_on(object: Address) -> bool {
    let on = x4_needs::switch_on();
    let start = os::tick_count64();
    let mut now = 0u8;
    loop {
        on(object);
        c::count_tries();
        if c::read_into(object.offset(ON), &mut now) && now != 0 {
            break;
        }
        if os::tick_count64().wrapping_sub(start) >= u64::from(c::wait_ms.get()) {
            break;
        }
        thread::sleep(2);
    }
    c::add_wait(os::tick_count64().wrapping_sub(start) as i64);
    now != 0
}

/// Only the first matching zone is considered, even when its network has a different size.
fn request(zone: Address, count: usize) -> Option<usize> {
    if c::received_count.get() == 0 {
        return None;
    }
    let key = notes_set::zone_key(zone);
    let mut index = 0;
    while key != 0 && index < c::received_count.get() as usize {
        let entry = c::received(index);
        if entry.zone.get() == key {
            if entry.count.get() != count as u32 {
                c::count_mismatch();
                return None;
            }
            return Some(index);
        }
        index += 1;
    }
    None
}

/// Reset every camera step and mark the union of the local and requested active sets.
pub fn mark(network: Address, zone: Address) {
    let objects = Objects::read(network);
    let wanted = request(zone, objects.entries().len());
    let mut any = false;
    for (i, &object) in objects.entries().iter().enumerate() {
        object.offset(CAMERA_STEP_TIME).store_plain(-1.0f64);
        let here = object.offset(ON).read::<u8>().unwrap_or(0) != 0;
        let there = wanted.is_some_and(|k| i < 64 && c::received(k).mask.get() >> i & 1 != 0);
        if there && !here {
            if switch_on(object) {
                c::count_built();
            } else {
                c::count_unbuilt();
            }
            watch_log::switched(network, object);
        }
        if here || there {
            object.offset(RESTART).store_plain(1u8);
            c::count_rebuilt();
            any = true;
        }
        if there && !here {
            c::count_switched();
        }
        if here && wanted.is_some() && !there {
            c::count_extra();
        }
    }
    if any {
        c::count_rebuild_networks();
    }
}

/// During a join's quiet window a network with any active object must be switched off.
fn quiet(network: Address) {
    c::count_quiet_checks();
    let objects = Objects::read(network);
    if objects.entries().iter().any(|p| p.offset(ON).read::<u8>().unwrap_or(0) != 0) {
        x4_needs::switch_off(network);
        c::count_quiet_offs();
    }
}

/// Run the restart and capture the saver's notes even when the quiet window suppresses the native check.
pub fn check(network: Address, zone: Address) -> i8 {
    c::count_call(c::CHECK);
    let at = c::restart_tick();
    if at != 0 && c::issued() == at as u64 {
        mark(network, zone);
    }
    notes_set::observe(network, zone);
    queues_log::note(network, Source::Outside);
    let watched = watch_log::watching(network);
    if watched {
        watch_log::note(watch_log::BEFORE, 0);
    }
    let sector_quiet = craft::is_quiet(zone);
    if c::quiet(c::issued()) != 0 || sector_quiet {
        quiet(network);
        if sector_quiet {
            let objects = Objects::read(network);
            objects.entries().iter().for_each(|own| own.offset(CAMERA_STEP_TIME).store_plain(-1.0_f64));
        }
        return 0;
    }
    let ready = c::ready(network);
    if watched {
        c::count_checks();
        if ready != 0 {
            c::count_ready();
        }
        watch_log::note(watch_log::AFTER, ready as u8);
    }
    if ready != 0 && c::pass_installed() != 0 {
        views_apply::run(network, zone);
    }
    ready
}
