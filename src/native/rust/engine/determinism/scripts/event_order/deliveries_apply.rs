//! Delivery consumes the current slot after any reordering. The caller will release that same slot.
use x4::c::Opaque;
use x4::data::{event_source, event_system};
use x4::{Address, CText, gate, image};

use super::types::{CAPACITY, Entry};
use super::{batch_read, c_api as state, passes_sort};
use crate::perf::v3_events::ahead;
use crate::perf::v3_events::kinds::{self, Delivery};

/// X4's event source, event and due time.
pub type Deliver = extern "C" fn(Opaque, Opaque, f64);

/// Locate the original tuple, order its outstanding suffix once and take the replacement in its slot.
fn select(batch: Address, count: u64, target: Entry) -> Option<Entry> {
    let index = if count <= CAPACITY as u64 { batch_read::find(batch, count, target) } else { None };
    let Some(index) = index else {
        state::set_stage(CText::of(c"find"));
        return None;
    };
    let mark = state::marks().at(index as usize);
    let ordered = mark.event == target.event && mark.time == target.time && mark.end == count;
    if !ordered && !passes_sort::sort(batch, index, count, gate::boot_mode() != 0 && gate::boot_phase() < 3) {
        return None;
    }
    let entry = batch_read::read(batch, index);
    state::clear_mark(index as usize);
    state::next.set(index + 1);
    Some(entry)
}

/// Keep the order of catch-up, scope entry, delivery, forwarding and scope exit across callbacks.
fn apply(native: Option<Deliver>, entry: Entry, mut clock: Delivery) {
    if entry.source == 0 {
        return;
    }
    let source = Opaque::of_value(entry.source);
    let event = Opaque::of_value(entry.event);
    let due = f64::from_bits(entry.time);
    if let Some(catch_up) = state::catch_up().as_c_fn::<extern "C" fn(Opaque, Opaque)>() {
        catch_up(source, event);
    }
    let scope =
        state::scope_enter().as_c_fn::<extern "C" fn(Opaque) -> i32>().map_or(0, |enter| enter(source));
    let outer = (state::now_source.get(), state::now_event.get());
    state::now_source.set(Address::new(entry.source));
    state::now_event.set(Address::new(entry.event));
    // Player 1's own word to a mod's scripts: said so around X4's delivery of it alone.
    let word = state::word_begin()
        .as_c_fn::<extern "C" fn(Opaque, Opaque) -> i32>()
        .is_some_and(|begin| begin(source, event) != 0);
    clock.native_begins(Address::new(entry.event));
    state::rng_deliver(native, source, event, due);
    clock.native_ended();
    if word && let Some(end) = state::word_end().as_c_fn::<extern "C" fn()>() {
        end();
    }
    if scope != 0
        && let Some(forward) = state::scope_forward().as_c_fn::<extern "C" fn(i32, Opaque, f64)>()
    {
        forward(scope, event, due);
    }
    state::now_source.set(outer.0);
    state::now_event.set(outer.1);
    if scope != 0
        && let Some(leave) = state::scope_leave().as_c_fn::<extern "C" fn(i32)>()
    {
        leave(scope);
    }
    if let Some(after) = state::scope_after().as_c_fn::<extern "C" fn(Opaque, Opaque, f64)>() {
        after(source, event, due);
    }
    clock.ended();
}

/// A refusal delivers the original tuple and makes every remaining delivery native until the gate stops.
pub fn deliver_with(
    native: Option<Deliver>,
    batch: Address,
    count_slot: Address,
    source: Opaque,
    event: Opaque,
    time: f64,
) {
    if state::armed() == 0 || !gate::active() || state::failures() != 0 {
        return native.expect("event delivery")(source, event, time);
    }
    let clock = kinds::begin();
    let count = count_slot.load_plain::<u64>();
    let target = Entry { source: source.value(), event: event.value(), time: time.to_bits() };
    state::add(&state::calls, 1);
    if let Some(entry) = select(batch, count, target) {
        ahead::delivering(batch, state::next.get(), count.min(CAPACITY as u64));
        apply(native, entry, clock);
    } else {
        state::failure();
        native.expect("event delivery")(source, event, time);
    }
}

/// The dispatch called from X4's ProcessDueEvents.
pub fn deliver(source: Opaque, event: Opaque, time: f64) {
    deliver_with(
        Some(event_source::function::DELIVER_EVENT.as_c_fn::<Deliver>()),
        image::address(event_system::global::DUE_EVENT_BATCH.rva),
        image::address(event_system::global::DUE_EVENT_BATCH_COUNT.rva),
        source,
        event,
        time,
    );
}
