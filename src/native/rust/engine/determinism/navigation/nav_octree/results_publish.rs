//! Publication is atomic with respect to requests and lookups under the octree lock.
use x4::Address;
use x4::c::Word;

use super::types::{
    BUILT, KEY_NONE, NEVER, NOCT_RECORDS, NOOP, REQUESTED, Record, SHOWN_ROWS, Shown, VISIBLE,
};
use super::{
    apart_track, c_api as c, models_track, order_compute, records_apply, requests_read, visibility_apply,
};

/// Use the deadline or the agreed assignment to select the release rule and row fields.
#[derive(Clone, Copy)]
enum Release {
    /// The record carries its own deadline and inline flag.
    Due,
    /// The assignment supplies both index and publication latency.
    Agreed {
        /// Absolute position in the ring.
        index: u64,
        /// Join tick that assigned the position.
        assigned: u64,
    },
}

/// Remove matching pointers in reverse, and matching keys only for an agreed publication.
fn reveal(item: Record, release: Release) {
    let agreed = matches!(release, Release::Agreed { .. });
    if !agreed && item.octree.is_null() {
        return;
    }
    for index in (0..c::hidden_count.get() as usize).rev() {
        let hidden = c::entry(&c::hidden, index).get();
        if (agreed && hidden.key == item.key) || (!item.octree.is_null() && hidden.octree == item.octree) {
            visibility_apply::remove(index);
        }
    }
}

/// Mark the request visible, then reserve and fill its row in the publication ring.
fn publish(slot: Word<Record>, mut item: Record, tick: u64, release: Release) {
    reveal(item, release);
    item.state = VISIBLE;
    item.octree = Address::NULL;
    slot.set(item);
    c::add_published();
    c::live.set(c::live.get().wrapping_sub(1));
    let (due, index, joined) = match release {
        Release::Due => (item.due, 0, item.inlined),
        Release::Agreed { index, assigned } => {
            let wait = tick.saturating_sub(assigned);
            if wait > c::max_wait() {
                c::set_max_wait(wait);
            }
            if !apart_track::on() {
                let mut class = KEY_NONE;
                let portable = c::world_key(item.key >> 1, &mut class);
                models_track::shown(portable, item.key & 1, item.content);
            }
            (assigned, index, 0)
        }
    };
    let position = c::next_row().wrapping_sub(1) as u64 % SHOWN_ROWS;
    c::entry(&c::shown_ring, position as usize).set(Shown {
        tick,
        id: item.key >> 1,
        micros: item.micros,
        due,
        index,
        content: item.content,
        cells: item.cells,
        flag: (item.key & 1) as u8,
        joined,
        snapshot: item.snapshot,
        pad: [0; 5],
    });
}

/// Drop every due result and update the earliest deadline still outstanding.
pub fn deadline(tick: u64) {
    for i in (0..c::hidden_count.get() as usize).rev() {
        if c::entry(&c::hidden, i).get().due <= tick {
            visibility_apply::remove(i);
        }
    }
    let mut next = NEVER;
    for i in 0..NOCT_RECORDS {
        let slot = c::entry(&c::records, i);
        let item = slot.get();
        if !item.live() {
            continue;
        }
        if item.state != REQUESTED && item.due <= tick {
            publish(slot, item, tick, Release::Due);
        } else {
            next = next.min(item.due);
        }
    }
    c::next_due.set(next);
    c::set_visible_tick(tick);
}

/// Consume the assignment even if its request has since disappeared or changed generation.
fn show(index: u64, tick: u64) {
    let place = order_compute::at(index);
    let mut order = place.get();
    if order.agreed == 0 || order.shown != 0 {
        return;
    }
    order.shown = 1;
    place.set(order);
    if let Some(slot) = records_apply::find(order.key) {
        let item = slot.get();
        if item.generation == order.generation && matches!(item.state, BUILT | NOOP) {
            publish(slot, item, tick, Release::Agreed { index, assigned: order.assigned });
        }
    }
}

/// With the players apart: what X4 finished since the last join shows. Nothing is built or waited for.
pub fn apart(tick: u64) {
    apart_track::take(|slot| {
        let item = slot.get();
        if matches!(item.state, BUILT | NOOP) {
            publish(slot, item, tick, Release::Agreed { index: 0, assigned: item.opened });
        }
    });
    c::set_visible_tick(tick);
}

/// Enumerate at most once. Advance the contiguous shown prefix even when assignment fails.
pub fn agreed(cache: Address, tick: u64) -> bool {
    let enumerated = if c::enumerated() != 0 {
        true
    } else {
        let ok = requests_read::enumerate(cache);
        c::set_enumerated(1);
        ok
    };
    let ok = enumerated && order_compute::assign(tick);
    if ok {
        for index in c::shown_index()..c::next_index.get() {
            show(index, tick);
        }
    }
    while c::shown_index() < c::next_index.get() && order_compute::at(c::shown_index()).get().shown != 0 {
        c::set_shown_index(c::shown_index().wrapping_add(1));
    }
    c::set_visible_tick(tick);
    ok
}
