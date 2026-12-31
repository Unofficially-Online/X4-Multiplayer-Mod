//! The builder's parts collector can replay the join's snapshot, wait for it or use live inputs. An octree all objects
//! of a model share takes the model's parts (`models_track`), not those of the object the builder thread took.
use x4::c::Opaque;
use x4::data::{component, object_nav_octree_builder as builder, thread_state};
use x4::{Address, os};

use super::types::{CAPTURED, PENDING, Part, Snapshot};
use super::{
    builds_track, c_api as c, models_track, snapshots_capture, snapshots_track, visibility_apply, x4_needs,
};
use crate::perf::octree_store;

/// The builder's original parts collector, or its replacement in the C test.
pub type Collector = extern "C" fn(Opaque);
/// Grow the vector and append the part and its transform.
pub type Append = extern "C" fn(Opaque, Opaque, Opaque, Opaque);

/// Decision made while holding the octree lock.
enum Source {
    /// Captured parts have already been copied.
    Snapshot,
    /// Recheck the pending snapshot after waiting for the join.
    Wait,
    /// Fall back to the original collector.
    Live,
    /// The request was dropped: no parts, and no octree.
    Unwanted,
}

/// Guard the object and ID reads separately, then sample the trigger-parts flag directly.
fn request(builder: Address) -> Option<u64> {
    let object = Address::new(c::count(builder.offset(builder::proposed::OBJECT))? as usize);
    if object.is_null() {
        return None;
    }
    let id = c::count(object.offset(component::RUNTIME_ID.offset))?;
    if id == 0 {
        return None;
    }
    let flag = builder.offset(builder::WITH_TRIGGER_PARTS).load_plain::<u8>();
    Some(id.wrapping_mul(2) | u64::from(flag & 1))
}

/// The ticket of the shape the builder's octree is worked out from; 0: none.
fn ticket(builder: Address) -> u64 {
    if !octree_store::requested() || c::snapshot() == 0 || c::lock_ready() == 0 || c::installed() == 0 {
        return 0;
    }
    let Some(key) = request(builder) else {
        return 0;
    };
    c::locked(|| {
        let own = snapshots_track::find(key).map(|slot| slot.get());
        let captured = match models_track::source(key, own) {
            models_track::Source::Model(item) => Some(item),
            models_track::Source::Wait => None,
            models_track::Source::Own => own.filter(|item| item.state == CAPTURED),
        };
        captured.map_or(0, |item| {
            let bounds = (&raw const item.bounds) as usize;
            octree_store::ticket(item.parts.value(), item.count, bounds, (key & 1) as u32)
        })
    })
}

/// The octree of the builder's object: a copy when its shape is worked out, else X4 works it out.
pub fn octree(original: extern "C" fn(Opaque) -> Opaque, builder: Opaque) -> Opaque {
    let ticket = octree_store::Ticket(ticket(Address::new(builder.value())));
    let ready = if ticket.0 == 0 { 0 } else { octree_store::take(ticket) };
    if ready != 0 {
        c::set_tls_snapshot(1);
        if let Some(key) = request(Address::new(builder.value())) {
            c::locked(|| models_track::used(key));
        }
        return Opaque::of_value(ready);
    }
    let octree = original(builder);
    if ticket.0 != 0 {
        octree_store::give(ticket, if c::tls_snapshot() == 0 { 0 } else { octree.value() });
    }
    octree
}

/// Restore the bounds and reload both vector pointers after each possible reallocation.
fn replay(builder: Address, item: Snapshot, append: Option<Append>) {
    builder.offset(builder::BOUNDS).store_plain(item.bounds);
    let vector = builder.offset(builder::PARTS);
    let limit = builder.offset(builder::PARTS_END);
    for index in 0..item.count {
        let entry = item.parts.offset(index as usize * size_of::<Part>());
        let end = limit.load_plain::<Address>();
        let capacity = builder.offset(builder::PARTS_CAPACITY).load_plain::<Address>();
        if end == capacity {
            let transform = x4_needs::part_transform(entry);
            append.expect("parts append")(
                Opaque::of_value(vector.value()),
                Opaque::of_value(end.value()),
                Opaque::of_value(entry.value()),
                Opaque::of_value(transform.value()),
            );
        } else {
            end.store_plain(entry.load_plain::<Part>());
            limit.store_plain(end.offset(size_of::<Part>()));
        }
    }
}

/// The main thread never waits for its own join. Keep the lock across any vector growth.
fn choose(key: u64, main: bool, builder: Address, append: Option<Append>) -> Source {
    if visibility_apply::unwanted(key) {
        builds_track::drop_build();
        return Source::Unwanted;
    }
    let own = snapshots_track::find(key).map(|slot| slot.get());
    let (item, waits) = match models_track::source(key, own) {
        models_track::Source::Model(item) => (Some(item), false),
        models_track::Source::Wait => (own, true),
        models_track::Source::Own => (own, own.is_some_and(|item| item.state == PENDING)),
    };
    if waits && !main && c::installed() != 0 && c::read_failures() == 0 {
        c::add_wait();
        return Source::Wait;
    }
    models_track::used(key);
    let Some(item) = item.filter(|item| item.state == CAPTURED) else {
        return Source::Live;
    };
    replay(builder, item, append);
    c::add_used();
    c::set_tls_snapshot(1);
    Source::Snapshot
}

/// Builder slot 1, collect parts. Record the worker's view even for a request that will use live inputs.
pub fn fill(original: Option<Collector>, append: Option<Append>, builder: Address) {
    c::set_tls_snapshot(0);
    let live = || original.expect("parts collector")(Opaque::of_value(builder.value()));
    if c::snapshot() == 0 || c::lock_ready() == 0 || c::installed() == 0 {
        live();
        return;
    }
    let main = os::thread_id() == c::main_thread();
    let block = snapshots_capture::thread_block();
    if !main && !block.is_null() {
        c::exchange_view(block.offset(thread_state::VIEW_SELECTOR).load_plain());
    }
    if let Some(key) = request(builder) {
        loop {
            match c::locked(|| choose(key, main, builder, append)) {
                Source::Snapshot | Source::Unwanted => return,
                Source::Wait => c::wait_for_snapshot(),
                Source::Live => break,
            }
        }
    }
    c::add_live();
    c::live_note(builder);
    live();
}

/// Supply the original collector and append functions saved when the vtable was patched.
pub fn dispatch(builder: Opaque) {
    fill(c::collector().as_c_fn(), c::append().as_c_fn(), Address::new(builder.value()));
}
