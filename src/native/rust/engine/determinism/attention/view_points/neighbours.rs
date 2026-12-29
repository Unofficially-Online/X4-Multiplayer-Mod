//! The zones beside the one a player comes into. X4 shows the ships of a neighbouring zone only from level 7 on;
//! below it a ship has no body and its fight is worked out by numbers. A zone above level 5 asks again for its level
//! by itself in every step, one at 5 or below never does. What lifts it then is X4's OnCameraEntered (slot 366) of
//! the zone the camera comes into: it asks every zone linked to it. A camera is one PC's own, so objects_filter
//! answers those questions with the old level, and only the player's own ship, zone and sector were asked again.
//! Whoever came back from far away within one sector, or arrived where another player already was, could have
//! neighbours that stayed far off for good, with ships nobody saw and that still hit.
//! Here the latch calls that handler itself for each zone a view point comes into, in the same step on every PC. The
//! handler only names the zones: each question of it is answered with the old level and noted. Then they are asked in
//! the order of their runtime IDs, for the order of a zone's links is not promised to be alike on two PCs.
use x4::c::c_int;
use x4::data::{attention_level, component};
use x4::{Cell, Component, Row, call};

use super::chains_refresh::level_recompute;
use super::types::*;

/// X4's OnCameraEntered of a zone: the zone, and the object the camera came into (the zone itself, or it does nothing).
type CameraEntered = extern "C" fn(Component, Component);

/// The lowest level at which a zone asks for its level by itself.
const LEVEL_ASKS: c_int = attention_level::proposed::ADJACENTZONE as c_int;

/// 1 while X4's handler runs for us.
static NAMING: Cell<u32> = Cell::new(0);
/// The zones it named, with their runtime IDs.
static NAMED: Cell<[(u64, Option<Component>); NEIGHBOURS_MAX]> = Cell::new([(0, None); NEIGHBOURS_MAX]);
/// Entries of NAMED.
static NAMED_COUNT: Cell<u32> = Cell::new(0);
/// Zones a view point came into.
static ENTERED: Cell<u64> = Cell::new(0);
/// Neighbours asked for their level.
static ASKED: Cell<u64> = Cell::new(0);
/// Those of them that did not ask by themselves and do now.
static RAISED: Cell<u64> = Cell::new(0);
/// Neighbours past NEIGHBOURS_MAX: not asked.
static LEFT: Cell<u64> = Cell::new(0);
/// The last zone raised.
static LAST: Cell<Raised> = Cell::new(Raised { tick: 0, id: 0, from: 0, to: 0 });

/// A zone's raise.
#[derive(Clone, Copy)]
struct Raised {
    /// The step.
    tick: u64,
    /// Its runtime ID.
    id: u64,
    /// Its level before.
    from: c_int,
    /// Its level now.
    to: c_int,
}

/// A question of X4's handler while it runs for us: the zone is noted and keeps its level (that level); None: another
/// question. Under the lock, so no other thread's question comes in between.
pub fn neighbour_noted(object: Option<Component>) -> Option<c_int> {
    if NAMING.get() == 0 {
        return None;
    }
    let level = object.and_then(Component::attention)?;
    let count = NAMED_COUNT.get() as usize;
    if count < NEIGHBOURS_MAX {
        NAMED.set_at(count, (object.and_then(Component::runtime_id).unwrap_or(0), object));
        NAMED_COUNT.bump();
    } else {
        LEFT.bump();
    }
    Some(level)
}

/// Asks the zones linked to each of `zones` (the ones view points came into) for their level, each once.
pub fn neighbours_refresh(zones: &[Option<Component>]) {
    NAMED_COUNT.set(0);
    for &zone in zones.iter().flatten() {
        let Some(entered) = call::vtable_entry::<CameraEntered>(zone, component::slot::CAMERA_ENTERED) else {
            continue;
        };
        ENTERED.bump();
        NAMING.set(1);
        entered(zone, zone);
        NAMING.set(0);
    }
    let count = NAMED_COUNT.get() as usize;
    NAMED.with_mut(|named| named[..count].sort_unstable_by_key(|&(id, _)| id));
    let mut last = 0;
    for index in 0..count {
        let (id, zone) = NAMED.at(index);
        // The zones come into themselves were asked with their view point's chain.
        if id == last || zones.contains(&zone) {
            continue;
        }
        last = id;
        if let Some(zone) = zone {
            neighbour_ask(zone, id);
        }
    }
}

/// One neighbour's question, counted when it lifts the zone.
fn neighbour_ask(zone: Component, id: u64) {
    if zone.in_universe().is_none_or(|in_universe| in_universe == 0) {
        return;
    }
    let from = zone.attention().unwrap_or(0);
    level_recompute(zone);
    ASKED.bump();
    let to = zone.attention().unwrap_or(0);
    if from < LEVEL_ASKS && to >= LEVEL_ASKS {
        RAISED.bump();
        LAST.set(Raised { tick: x4::gate::tick(), id, from, to });
    }
}

/// At arming: the counters start from zero.
pub fn counts_reset() {
    for counter in [&ENTERED, &ASKED, &RAISED, &LEFT] {
        counter.set(0);
    }
    LAST.set(Raised { tick: 0, id: 0, from: 0, to: 0 });
}

/// Appends neighbours=entered/asked/raised/left[@step:zone:from:to], the last zone raised: the same on every PC that
/// played the same steps.
pub fn status_write(row: &mut Row<'_>) {
    let mark = row.mark();
    row.u64("neighbours", ENTERED.get());
    for counter in [&ASKED, &RAISED, &LEFT] {
        row.append_text("/").append_u64(counter.get());
    }
    if RAISED.get() != 0 {
        let last = LAST.get();
        row.append_text("@").append_u64(last.tick);
        row.append_text(":").append_hex_u64(last.id);
        row.append_text(":").append_int(last.from).append_text(":").append_int(last.to);
    }
    row.keep_whole_or_clear(mark, 0);
}
