//! Part 64: the spread census's part of a step beside the frame thread (`x4::ahead`, lane CENSUS). The probe hands it over
//! behind the view points' latch (which moves levels) and asks for it before the step's report: between the two the
//! world rests, so the rows read are those of the part's own place. Only a part in the middle of a cycle goes: one that opens or
//! publishes a cycle, a join's or a save's, stays where it was. A failure stops the same step, with the same text.
use x4::{Cell, ahead};

use crate::session::world_hash::{shield_time, spread_open, spread_part};

/// One part's arguments (`world_hash::spread_part`).
#[derive(Clone, Copy)]
struct Part {
    /// The step.
    tick: u64,
    /// The cycle's first step.
    first: u64,
    /// The cycle's last step.
    publish: u64,
    /// The census schema.
    schema: u32,
}

/// The part on the lane.
static PART: Cell<Option<Part>> = Cell::new(None);
/// Whether it was read and hashed.
static READ: Cell<bool> = Cell::new(false);
/// The shield clock was read by the frame thread: the lane's thread has none of X4's thread blocks.
static CLOCK_HELD: Cell<bool> = Cell::new(false);

/// Whether the part under way has its shield clock already.
pub(crate) fn clock_held() -> bool {
    CLOCK_HELD.get()
}

/// The lane's work.
extern "C" fn job() {
    if let Some(part) = PART.get() {
        READ.set(spread_part(part.tick, part.first, part.publish, part.schema));
    }
}

/// Hand over the part of `tick`; false: it is made at its own place.
pub(crate) fn start(tick: u64, first: u64, publish: u64, schema: u32) -> bool {
    if tick <= first || tick >= publish || !spread_open(first, publish, schema) {
        return false;
    }
    let _left_over = join(); // of a step that broke off
    if !shield_time() {
        return false;
    }
    PART.set(Some(Part { tick, first, publish, schema }));
    READ.set(false);
    CLOCK_HELD.set(true);
    let started = ahead::start(ahead::CENSUS, job);
    if !started {
        CLOCK_HELD.set(false);
        PART.set(None);
    }
    started
}

/// Wait for the part handed over: whether it was read and hashed; None when there is none.
pub(crate) fn join() -> Option<bool> {
    PART.get()?;
    ahead::join(ahead::CENSUS);
    CLOCK_HELD.set(false);
    PART.set(None);
    Some(READ.get())
}
