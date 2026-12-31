//! At the join the main thread collects each pending object's parts in the builder thread's view.
use x4::crt::CBlock;
use x4::data::{component, object_nav_octree_builder as builder, thread_state, x_lib_object};
use x4::{Address, AtomicU32, Ordering, os, tls};

use super::state::STATE;
use super::types::{CAPTURED, GONE, PENDING, Part, SCRATCH_PARTS};
use super::{c_api as c, models_track, requests_read, snapshots_track};
use crate::perf::octree_store;

/// The tests provide their own per-thread block. The game uses X4's first static TLS slot.
pub fn thread_block() -> Address {
    let block = c::view_override();
    if block.is_null() { tls::x4_block() } else { block }
}

/// Drop the lookup reference and release the holder only on the last reference and state change.
pub fn release(object: Address) {
    if object.offset(component::REFERENCE_COUNT).decrement_i32() == 0
        && object.offset(component::REFERENCE_STATE).compare_exchange_i32(2, 3) == 2
    {
        c::release_holder(object.offset(x_lib_object::proposed::XLIB_REFERENCE_INTERFACE));
    }
}

/// Initialize the original collector's object, flag and empty parts vector.
fn prepare(scratch: Address, object: Address, flag: u8, begin: Address) {
    x4::mem::own_zero(scratch.as_c(), 0, builder::proposed::SIZE as usize);
    scratch.offset(builder::proposed::OBJECT).store_plain(object);
    scratch.offset(builder::WITH_TRIGGER_PARTS).store_plain(flag);
    scratch.offset(builder::PARTS).store_plain(begin);
    scratch.offset(builder::PARTS_END).store_plain(begin);
    scratch.offset(builder::PARTS_CAPACITY).store_plain(begin.offset(SCRATCH_PARTS * size_of::<Part>()));
}

/// The thread inside our collection, 0 between two: only its questions get the live answers.
static COLLECTOR: AtomicU32 = AtomicU32::new(0);

/// This thread is inside our collection.
pub fn collecting() -> bool {
    COLLECTOR.load(Ordering::Acquire) == os::thread_id()
}

/// The step's game time as this thread has it (0 on a thread without X4's block).
pub fn step_time() -> f64 {
    let block = thread_block();
    if block.is_null() { 0.0 } else { block.offset(thread_state::GAME_TIME).load_plain() }
}

/// Call the original collector with the builder's view and the step's game time, and restore the thread's own after timing it.
/// The main thread's clock is as old as the last picture it drew: a server draws none, or one in many steps, and what moves
/// on the object stood elsewhere there.
fn collect(block: Address, scratch: Address) -> u64 {
    let view = c::builder_view();
    let selector = block.offset(thread_state::VIEW_SELECTOR);
    let clock = block.offset(thread_state::GAME_TIME);
    let saved = (!block.is_null()).then(|| {
        let previous = (selector.load_plain::<i32>(), clock.load_plain::<f64>());
        c::set_main_view(previous.0);
        selector.store_plain(view.max(0));
        clock.store_plain(c::game_time());
        previous
    });
    let start = os::performance_counter();
    COLLECTOR.store(os::thread_id(), Ordering::Release);
    c::collect(scratch);
    COLLECTOR.store(0, Ordering::Release);
    let end = os::performance_counter();
    let micros = requests_read::micros(start, end, os::performance_frequency());
    if let Some((view, time)) = saved {
        selector.store_plain(view);
        clock.store_plain(time);
    }
    micros
}

/// Copy the produced parts to the C heap. An empty vector needs no allocation.
fn copy_parts(begin: Address, count: u32) -> Result<Option<CBlock<Part>>, &'static core::ffi::CStr> {
    if count == 0 {
        return Ok(None);
    }
    let block = CBlock::<Part>::allocate(count as usize).ok_or(c"snapshot_memory")?;
    let bytes = x4::mem::own_slice(begin.as_c(), count as usize * size_of::<Part>());
    x4::mem::own_copy(block.as_ptr().cast(), bytes);
    Ok(Some(block))
}

/// Transfer ownership only to a still-pending key. The lock was released during collection.
fn publish(key: u64, tick: u64, scratch: Address, count: u32, parts: Address, micros: u64) -> bool {
    let Some(slot) = snapshots_track::find(key) else {
        return false;
    };
    let mut item = slot.get();
    if item.state != PENDING {
        return false;
    }
    item.parts = parts;
    item.count = count;
    item.bounds = scratch.offset(builder::BOUNDS).load_plain();
    item.tick = tick;
    item.state = CAPTURED;
    slot.set(item);
    octree_store::offer(item.parts.value(), count, (&raw const item.bounds) as usize, (key & 1) as u32);
    c::add_captured();
    c::add_capture_us(micros);
    if micros > c::snap_max_us() {
        c::set_max_capture_us(micros);
    }
    if u64::from(count) > c::snap_max_parts() {
        c::set_max_parts(u64::from(count));
    }
    true
}

/// A missing object marks any surviving entry, even if the request changed during the lookup.
fn gone(key: u64) {
    c::locked(|| {
        if let Some(slot) = snapshots_track::find(key) {
            slot.set(super::types::Snapshot { state: GONE, ..slot.get() });
        }
    });
    c::add_gone();
}

/// Collect the pending key at place `at` of the queue, releasing the lookup reference before validating the resulting
/// vector.
fn capture_key(at: usize, tick: u64, block: Address) -> Result<(), &'static core::ffi::CStr> {
    let key = STATE.snapshot_keys.at(at);
    models_track::skip(at);
    let pending = c::locked(|| snapshots_track::find(key).is_some_and(|s| s.get().state == PENDING));
    if !pending {
        return Ok(());
    }
    let object = c::object_for(key >> 1);
    if object.is_null() {
        gone(key);
        return Ok(());
    }
    let scratch = c::scratch_builder();
    let begin = c::scratch_parts();
    prepare(scratch, object, (key & 1) as u8, begin);
    let micros = collect(block, scratch);
    let got = scratch.offset(builder::PARTS).load_plain::<Address>();
    let end = scratch.offset(builder::PARTS_END).load_plain::<Address>();
    models_track::note(at, object);
    release(object);
    let length = end.value().checked_sub(begin.value()).ok_or(c"snapshot_parts")?;
    if got != begin || !length.is_multiple_of(size_of::<Part>()) {
        return Err(c"snapshot_parts");
    }
    let count = (length / size_of::<Part>()) as u32;
    let parts = copy_parts(begin, count)?;
    let address = parts.map_or(Address::NULL, |p| Address::new(p.as_ptr() as usize));
    if !c::locked(|| publish(key, tick, scratch, count, address, micros))
        && let Some(unused) = parts
    {
        unused.free();
    }
    Ok(())
}

/// Drain the fresh queue into main-thread scratch before calling any object lookup.
fn take_queue() -> usize {
    let count = c::queued.get() as usize;
    for i in 0..count {
        STATE.snapshot_keys.set_at(i, c::entry(&c::snapshot_keys, i).get());
    }
    c::queued.set(0);
    count
}

/// Wake waiting builders only when a nonempty collection finishes without a fatal error.
pub fn capture(tick: u64) {
    if c::snapshot() == 0 || c::lock_ready() == 0 {
        return;
    }
    let count = c::locked(|| {
        let count = take_queue();
        if count != 0 {
            models_track::open(tick);
        }
        count
    });
    if count == 0 {
        return;
    }
    if let Some(event) = c::snapshot_event() {
        event.reset();
    }
    let block = thread_block();
    for i in 0..count {
        if let Err(why) = capture_key(i, tick, block) {
            c::fail(why);
            return;
        }
    }
    c::locked(|| models_track::settle(count, tick, |i| STATE.snapshot_keys.at(i)));
    if c::read_failures() != 0 {
        return;
    }
    if let Some(event) = c::snapshot_event() {
        event.set();
    }
}
