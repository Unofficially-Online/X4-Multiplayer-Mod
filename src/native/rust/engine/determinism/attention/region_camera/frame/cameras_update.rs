//! Refresh the camera pairs after viewpoints latch, including the partial pass at hot join admission.
use x4::c::Opaque;
use x4::data::{component, universe};
use x4::{Address, CText, Ordering, image, os};

use super::super::ancestors_find::ancestor;
use super::super::c_api;
use super::super::shape::shape_points_latch;
use super::super::state::STATE;
use super::super::types::{STANDINS, group};
use super::super::views::field_fill_apply;
use super::super::world_watch;
use super::standins_publish as publish;

/// A freshly validated latch entry. An ID of zero is allowed on a matching read.
#[derive(Clone, Copy)]
struct Point {
    /// Object held by the latched viewpoint.
    object: Address,
    /// Runtime ID read from the object and checked against the latch.
    id: u64,
}

/// The first latch attempts its ID read even with a NULL object. Every other scan checks NULL first.
fn point(i: u32, first: bool) -> Option<Point> {
    let object = c_api::view_point_object(i);
    if !first && object.is_null() {
        return None;
    }
    let id = object.offset(component::RUNTIME_ID.offset).read::<u64>()?;
    (id == c_api::view_id(i) && !object.is_null()).then_some(Point { object, id })
}

/// Never latch a replacement world during teardown.
fn first_point() -> Option<Point> {
    if c_api::view_latched() == 0 || c_api::view_count() == 0 {
        return None;
    }
    let first = point(0, true)?;
    if world_watch::world_gone() {
        return None;
    }
    if STATE.universe.get().is_null() {
        STATE.universe.set(image::load_global(&universe::global::INSTANCE));
    }
    Some(first)
}

/// Prefer another sector and validate the chosen slot again, falling back to slot one.
fn second_point() -> Option<Point> {
    if c_api::view_count() < 2 {
        return None;
    }
    let mut chosen = 1;
    let mut i = 1;
    while i < c_api::view_count() && i < STANDINS as u32 {
        if let Some(p) = point(i, false) {
            let sector = ancestor(p.object, component::CLASS_SECTOR);
            if !sector.is_null() && sector.value() != c_api::view_sector58().value() {
                chosen = i;
                break;
            }
        }
        i += 1;
    }
    point(chosen, false)
}

/// A missing sector is skipped during selection and also counts as covered.
fn covered(sector: Address, more: impl Fn() -> u32) -> bool {
    if sector.is_null()
        || sector.value() == c_api::view_sector58().value()
        || sector.value() == c_api::vp2_sector().value()
    {
        return true;
    }
    let mut k = 2;
    while k < 2u32.wrapping_add(more()) {
        if STATE.k_sector.at(k as usize).value() == sector.value() {
            return true;
        }
        k += 1;
    }
    false
}

/// Allocate the first point of each remaining sector first (preserving distinct-sector coverage priority),
/// then any remaining distinct viewpoints in already-covered sectors so same-sector players each hold a stand-in.
fn extra_points(first: Option<Point>, second: Option<Point>) -> u32 {
    if STATE.standins_max.get() <= 2 {
        return 0;
    }
    let (Some(first), Some(second)) = (first, second) else {
        return 0;
    };
    let mut held = [Address::NULL; STANDINS];
    held[0] = first.object;
    held[1] = second.object;
    let mut more = 0;
    if c_api::vp2_sector().value() != 0 && c_api::vp2_sector().value() != c_api::view_sector58().value() {
        let mut i = 1;
        while i < c_api::view_count() && i < STANDINS as u32 && 2 + more < STATE.standins_max.get() {
            if let Some(p) = point(i, false) {
                let sector = ancestor(p.object, component::CLASS_SECTOR);
                if !covered(sector, || more) {
                    let k = 2 + more;
                    publish::extra(k, p.object, sector);
                    held[k as usize] = p.object;
                    more += 1;
                }
            }
            i += 1;
        }
    }
    let mut i = 1;
    while i < c_api::view_count() && i < STANDINS as u32 && 2 + more < STATE.standins_max.get() {
        if let Some(p) = point(i, false)
            && !held[..(2 + more) as usize].contains(&p.object)
        {
            let sector = ancestor(p.object, component::CLASS_SECTOR);
            if !sector.is_null() {
                let k = 2 + more;
                publish::extra(k, p.object, sector);
                held[k as usize] = p.object;
                more += 1;
            }
        }
        i += 1;
    }
    more
}

/// Publish the number of extra cameras before clearing stale pairs, then refresh all effect sectors.
fn sectors(first: Option<Point>, second: Option<Point>) {
    let more = extra_points(first, second);
    STATE.more.swap(more as i32, Ordering::SeqCst);
    for k in 2 + more..STANDINS as u32 {
        publish::withdraw(k);
    }
    for i in 0..STANDINS {
        let sector = if first.is_some() && (i as u32) < c_api::view_count() {
            point(i as u32, false).map(|p| ancestor(p.object, component::CLASS_SECTOR))
        } else {
            None
        };
        STATE.vp_sector.set_at(i, Opaque::of_value(sector.unwrap_or(Address::NULL).value()));
    }
}

/// Revalidate each point for coverage. A teardown can withdraw the extra cameras while we scan.
fn coverage(first: Option<Point>) {
    c_api::set_uncovered(0);
    let mut i = 1;
    while first.is_some() && i < c_api::view_count() && i < STANDINS as u32 {
        if let Some(p) = point(i, false) {
            let sector = ancestor(p.object, component::CLASS_SECTOR);
            if !covered(sector, || STATE.more.load(Ordering::Relaxed) as u32) {
                c_api::set_uncovered(c_api::uncovered().wrapping_add(1));
            }
        }
        i += 1;
    }
    if c_api::uncovered() != 0 {
        c_api::set_uncovered_ticks(c_api::uncovered_ticks().wrapping_add(1));
    }
}

/// A zero runtime ID is displayed with key zero without consulting the identity table.
fn key(id: u64) -> u64 {
    if id == 0 { 0 } else { c_api::world_key(id, &mut 0) }
}

/// A joiner publishes cameras and coverage without running the frame-only scene, shape and fill work.
pub fn update(tick: u64, full: bool) -> i32 {
    let first = first_point();
    match first {
        None => publish::native(),
        Some(p) => publish::first(p.object),
    }
    if full && c_api::scenes_armed() != 0 && first.is_some() && c_api::scene_frame(tick) == 0 {
        return c_api::fail(CText::of(c"view_scenes"));
    }
    let second = first.and_then(|_| second_point());
    publish::second(second.map(|p| p.object));
    let second_id = second.map_or(0, |p| p.id);
    STATE.second_key.set(key(second_id));
    c_api::set_second_id(second_id);
    sectors(first, second);
    coverage(first);
    if full {
        shape_points_latch::latch();
        if STATE.fill_view.get() != 0
            && let Some(p) = first
            && c_api::installed_groups() & (1 << group::FIELD_FILL) != 0
            && !field_fill_apply::frame(p.object, tick)
        {
            return c_api::fail(CText::of(c"field_fill_entries"));
        }
    }
    let id = first.map_or(0, |p| p.id);
    c_api::set_first_identity(key(id), id);
    c_api::set_tick(tick);
    c_api::count_update();
    1
}

/// Only an admitted frame on the UI thread can refresh all the passes.
pub fn frame(tick: u64) -> i32 {
    if c_api::installed() == 0
        || c_api::active() == 0
        || os::thread_id() != c_api::ui_thread()
        || tick != c_api::issued_tick()
    {
        return c_api::fail(CText::of(c"frame_guard"));
    }
    update(tick, true)
}
