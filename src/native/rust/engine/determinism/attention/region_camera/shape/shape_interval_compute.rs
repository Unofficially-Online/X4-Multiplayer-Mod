//! shape_refresh (C's rc_shape_update, rc_shape_interval, rc_shape_sector): Body_UpdateShape's refresh call aligns
//! the due time once per body record of an object key, and the next refresh interval comes from the simulation's
//! distance to the nearest latched view point in the object's Sector, jittered on a random word of the object's own
//! (no frame-level draw order). X4's MoveWorker / physics threads; objects live in the native caller (plain loads,
//! as C). One deviation, as the policy part's: IsClass's vtable pointer is read guarded (the core's
//! is_class_fn_live), so an unreadable object ends the Sector walk where C's plain load would fault.
use x4::data::{component, shape_holder};
use x4::lockstep::seed;
use x4::math::sqrtf;
use x4::{Address, Ordering};

use super::super::c_api;
use super::super::c_api::{
    WORLD_KEY_NONE, call_float_state, call_native_bounds, call_target, class_test, fail, issued_tick,
    stub_count, world_key,
};
use super::super::state::{RandFn, STATE, ShapeIntervalFn, ShapeMacroFn, ShapeUpdateFn};
use super::super::transform_get::{thread_time, transform_in};
use super::super::types::{SHAPE_INTERVAL_CALL, SHAPE_RNG_DOMAIN, SHAPE_UPDATE_CALL, STANDINS};
use super::shape_keys_find::{key_first, record_key};
use crate::perf::shape_aboard;
use x4::c::Opaque;

/// Parents walked up to the Sector before the walk gives up.
const SECTOR_DEPTH: u32 = 17;
/// The macro data's flag byte that turns the refresh off (interval 0; no fact names it).
const MACRO_NO_REFRESH: usize = 0x278;
/// The holder's body's shape pointer (+8 of shape_holder's BODY).
const BODY_SHAPE: usize = 8;
/// The interval without a view point in the object's Sector (seconds).
const FAR_INTERVAL: f32 = 5.0;
/// The interval's floor, and the answer without an owner or holder or for a shape without a size.
const MIN_INTERVAL: f32 = 0.5;
/// The smallest box diagonal taken as a size.
const MIN_SIZE: f32 = 0.0001;
/// The jitter's range (FloatState's range argument).
const JITTER: f32 = 0.1;

/// A shape's bounds buffer, 16-aligned as C's `__declspec(align(16)) float box_buffer[16]`.
#[repr(C, align(16))]
pub struct BoundsBuffer {
    /// Sixteen floats; X4 writes the box's min (0..2) and max (4..6).
    pub v: [f32; 16],
}

/// The first Sector (class 0x58) from `start` up the +0x70 parents; NULL when none within 17 or IsClass is missing.
pub fn shape_sector(start: Address) -> Address {
    let mut at = start;
    let mut depth = 0;
    while !at.is_null() && depth < SECTOR_DEPTH {
        let Some(is_class) = at.component().and_then(|c| c.is_class_fn_live()) else {
            return Address::NULL;
        };
        if class_test(is_class, at, component::CLASS_SECTOR) {
            return at;
        }
        at = Address::new(at.offset(component::PARENT.offset).load_plain::<usize>());
        depth += 1;
    }
    Address::NULL
}

/// The world identity key of the captured runtime ID, zero without one.
fn object_key(runtime: u64) -> u64 {
    let mut class = WORLD_KEY_NONE;
    if runtime != 0 { world_key(runtime, &mut class) } else { 0 }
}

/// Preserve a force already requested by the engine, even outside a lift ride.
fn refresh(force: u8, riding: bool) -> u8 {
    if riding && force == 0 { 1 } else { force }
}

/// Body_UpdateShape's refresh call (stub 18): the first call per body record of an object key after the install
/// sets the due time to the thread's game time (a refresh at once); then X4's call.
pub fn update(holder: Address, owner: Address, mut force: u8) -> i8 {
    stub_count(SHAPE_UPDATE_CALL);
    let live = !holder.is_null() && !owner.is_null();
    let count = if live { STATE.shape_count.load(Ordering::SeqCst) } else { -1 };
    if count >= 0 {
        let runtime = owner.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        let key = object_key(runtime);
        if key == 0 {
            STATE.shape_unmapped.fetch_add(1, Ordering::SeqCst);
        } else {
            let first = key_first(record_key(key, owner, holder));
            if first < 0 {
                fail(x4::CText::of(c"shape_keys"));
            } else if first != 0 {
                let now = thread_time();
                holder.offset(shape_holder::proposed::DUE_TIME).store_plain(now);
                STATE.shape_aligned.fetch_add(1, Ordering::SeqCst);
            }
        }
        let riding = count > 0 && c_api::lift_match(owner, runtime) != 0;
        if riding {
            if force != 0 {
                c_api::lift_native_add();
            } else {
                if holder.offset(shape_holder::proposed::DUE_TIME).load_plain::<f64>() > thread_time() {
                    c_api::lift_future_add();
                }
                c_api::lift_forced_add();
            }
        }
        force = refresh(force, riding);
        // What another player on foot is aboard of: due now, as X4 has it for player 1 (`perf/shape_aboard.rs`).
        if force == 0 && count > 0 {
            shape_aboard::hurry(holder, owner);
        }
    }
    let native: ShapeUpdateFn = STATE
        .shape_update_native
        .get()
        .unwrap_or_else(|| call_target(SHAPE_UPDATE_CALL).as_c_fn().expect("rc_calls[RC_SHAPE_UPDATE_CALL]"));
    native(opaque(holder), opaque(owner), force)
}

/// The next refresh's interval (stub 19): X4's before the first latch; else from the latched view points.
pub fn interval(holder: Address, owner: Address) -> f32 {
    stub_count(SHAPE_INTERVAL_CALL);
    let count = STATE.shape_count.load(Ordering::SeqCst);
    if count < 0 {
        STATE.shape_native.fetch_add(1, Ordering::SeqCst);
        let native: ShapeIntervalFn = STATE.shape_interval_native.get().unwrap_or_else(|| {
            call_target(SHAPE_INTERVAL_CALL).as_c_fn().expect("rc_calls[RC_SHAPE_INTERVAL_CALL]")
        });
        return native(opaque(holder), opaque(owner));
    }
    if owner.is_null() || holder.is_null() {
        return MIN_INTERVAL;
    }
    let macro_native: ShapeMacroFn = STATE.shape_macro_native.get().unwrap_or_else(|| {
        x4::image::address(x4::data::r#macro::proposed::function::SHIP_DATA.rva)
            .as_c_fn()
            .expect("macro data 0x7ad890")
    });
    let macro_data = Address::new(macro_native(Opaque::of_value(
        owner.offset(component::MACRO).load_plain::<usize>(),
    )) as usize);
    if !macro_data.is_null() && macro_data.offset(MACRO_NO_REFRESH).load_plain::<u8>() != 0 {
        return 0.0;
    }
    let sector = shape_sector(Address::new(owner.offset(component::PARENT.offset).load_plain::<usize>()));
    let now = thread_time();
    let best = nearest_point(owner, sector, count, now);
    if best < 0.0 {
        STATE.shape_far.fetch_add(1, Ordering::SeqCst);
        return FAR_INTERVAL;
    }
    STATE.shape_near.fetch_add(1, Ordering::SeqCst);
    let size = shape_size(holder);
    if size.is_nan() || size < MIN_SIZE {
        return MIN_INTERVAL;
    }
    let mut v = (best - size) / size;
    if v > FAR_INTERVAL {
        v = FAR_INTERVAL;
    }
    if v.is_nan() || v <= MIN_INTERVAL {
        v = MIN_INTERVAL; // C's maxss: 0.5 also for NaN
    }
    // Its own word: no frame-level draw, no due time depending on what drew before it. Without a key: the tick's.
    let key = object_key(owner.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
    if key == 0 {
        STATE.shape_unkeyed.fetch_add(1, Ordering::SeqCst);
    }
    let mut word = seed(SHAPE_RNG_DOMAIN, issued_tick(), key, 0, 0, 0);
    let rand: RandFn = STATE.shape_rand_native.get().unwrap_or_else(|| {
        x4::image::address(x4::data::random::function::FLOAT_RANGE.rva).as_c_fn().expect("Random::FloatState")
    });
    v - call_float_state(rand, &mut word, JITTER)
}

/// The distance from `owner` to the nearest latched view point in `sector` (both through the simulation's
/// GetTransformRelativeTo at `now`), -1 when none; f32 in C's order.
fn nearest_point(owner: Address, sector: Address, count: i32, now: f64) -> f32 {
    let mut best = -1.0f32;
    let mut i = 0;
    while !sector.is_null() && i < count && (i as usize) < STANDINS {
        let index = i as usize;
        let point = Address::new(STATE.shape_points.at(index).value());
        if !point.is_null() && STATE.shape_sectors.at(index).value() == sector.value() {
            let a = transform_in(point, now, sector).m;
            let b = transform_in(owner, now, sector).m;
            let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
            let d = sqrtf(dx * dx + dy * dy + dz * dz);
            if best < 0.0 || d < best {
                best = d;
            }
        }
        i += 1;
    }
    best
}

/// The diagonal of the holder's shape's bounding box (X4's bounds call, vtable slot 3, by plain loads as C).
fn shape_size(holder: Address) -> f32 {
    let body = Address::new(holder.offset(shape_holder::proposed::BODY).load_plain::<usize>());
    let shape = Address::new(body.offset(BODY_SHAPE).load_plain::<usize>());
    let mut buffer = BoundsBuffer { v: [0.0; 16] };
    let bounds = call_native_bounds(shape, &mut buffer).load_plain::<[f32; 7]>();
    let (ex, ey, ez) = (bounds[4] - bounds[0], bounds[5] - bounds[1], bounds[6] - bounds[2]);
    sqrtf(ex * ex + ey * ey + ez * ez)
}

/// An address handed to X4 as a pointer.
fn opaque(at: Address) -> Opaque {
    Opaque::of_value(at.value())
}

/// A rider needs a refresh every step. Other owners keep the native flag.
#[cfg(test)]
mod tests {
    use super::refresh;

    /// Preserve even a noncanonical nonzero force without rewriting it to one.
    #[test]
    fn lift_refresh() {
        assert_eq!(refresh(0, false), 0);
        assert_eq!(refresh(0, true), 1);
        assert_eq!(refresh(3, false), 3);
        assert_eq!(refresh(3, true), 3);
    }
}
