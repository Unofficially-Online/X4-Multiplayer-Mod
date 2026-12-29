//! The look: would X4's Move of this region do anything? Asked by the frame thread, right before that call.
//!
//! What the Move does, in its order: a movement controller (attention 5 and more), the animation timelines, the paths
//! of people (never: a region is not walkable), the children, the turn of every field, then, at attention 3 and more,
//! the fields' objects, or the end of the objects made before. Only two kinds of field have a turn: damage and
//! influence, each with the time of its next one. So a region sleeps while its attention is below 3, it has no
//! timelines, no children, no objects, and no field that is due. Nothing here is remembered as true but one thing:
//! which fields of a region have a turn. X4 makes a region's fields from its definition and only all together, so
//! that holds while region, definition and number of fields are the same.
use core::cmp::Ordering::{Equal, Greater};

use x4::data::{component, damage_field, region};
use x4::mem::prefetch;
use x4::{Address, Cell};

use super::x4_needs as n;

/// Fields with a turn that one region may have here; a region with more is never left out.
const TURNS: usize = 4;
/// The regions the table takes, in the order X4 moves them; the ones behind are never left out.
const REGIONS: usize = 1024;
/// How far ahead of the walk the lines are asked for.
const AHEAD: usize = 4;
/// `Known::turns` of a region that is never left out.
const NEVER: u32 = u32::MAX;

/// Why a region was called: its attention, its timelines, a child, an object, a field that is due, a region that is
/// never left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Awake {
    /// Attention 3 and more.
    Attention,
    /// It has animation timelines.
    Timelines,
    /// It has a child.
    Children,
    /// It has objects to end.
    Objects,
    /// A field is due.
    Due,
    /// `NEVER`, or past the table's end.
    Never,
}

/// How many reasons there are.
pub(super) const REASONS: usize = 6;

/// What is known of the region at one place of the walk. One cache line.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Known {
    /// The region, NULL none.
    region: Address,
    /// Its runtime ID.
    id: u64,
    /// Its definition.
    definition: Address,
    /// How many fields it has.
    fields: u32,
    /// How many of them have a turn, or `NEVER`.
    turns: u32,
    /// Which: the place in the field list, twice, and 1 more for an influence field.
    turn: [u32; TURNS],
    /// The first of these fields when last seen, for the hint alone.
    seen: Address,
    /// Fills the line.
    pad: u64,
}

const _: () = assert!(size_of::<Known>() == 64);

impl Known {
    /// No region.
    const NONE: Self = Self {
        region: Address::NULL,
        id: 0,
        definition: Address::NULL,
        fields: 0,
        turns: NEVER,
        turn: [0; TURNS],
        seen: Address::NULL,
        pad: 0,
    };
}

/// The regions in the order of the walk.
static TABLE: Cell<[Known; REGIONS]> = Cell::new([Known::NONE; REGIONS]);
/// The next one's place.
static NEXT: Cell<usize> = Cell::new(0);
/// Places made anew: another region stood there in the last step, or none.
static MADE: Cell<u64> = Cell::new(0);

/// Where X4's three turns of a field are: none, a damage field's, an influence field's. NULL: no field is known.
static TURN_CODE: Cell<[Address; 3]> = Cell::new([Address::NULL; 3]);

/// How many places were made anew.
pub(super) fn made() -> u64 {
    MADE.get()
}

/// A step begins: the walk starts at the table's first place; `code` is where X4's three turns are. With `forget`
/// nothing is known any more.
pub(super) fn begin(forget: bool, code: [Address; 3]) {
    NEXT.set(0);
    TURN_CODE.set(code);
    if forget {
        TABLE.fill(Known::NONE);
    }
}

/// A word of an object X4 is about to use itself.
fn at<T: x4::mem::Plain>(object: Address, offset: usize) -> T {
    object.offset(offset).load_plain()
}

/// The lines the look at a region will read.
fn hint(region: Address, field: Address) {
    if region.is_null() {
        return;
    }
    for line in [0, component::ATTACHMENTS, component::ATTENTION.offset, n::TIMELINES, region::DEFINITION] {
        prefetch(region.offset(line));
    }
    if !field.is_null() {
        prefetch(field);
        prefetch(field.offset(n::EFFECT));
    }
}

/// How many of the region's fields have a turn (or `NEVER`), and which: a field's turn is told by `kind`.
fn turns(region: Address, fields: u32, kind: impl Fn(Address) -> Option<Option<u32>>) -> (u32, [u32; TURNS]) {
    let list: Address = at(region, region::FIELDS);
    let (mut count, mut turn) = (0, [0; TURNS]);
    for place in 0..fields {
        let field: Address = at(list, 8 * place as usize);
        match kind(field) {
            Some(None) => {}
            Some(Some(influence)) if (count as usize) < TURNS => {
                turn[count as usize] = 2 * place + influence;
                count += 1;
            }
            _ => return (NEVER, turn),
        }
    }
    (count, turn)
}

/// X4's three turns of a field: none, a damage field's (0), an influence field's (1). None: a function we do not know.
fn kind(field: Address) -> Option<Option<u32>> {
    if field.is_null() {
        return None;
    }
    let turn: Address = at(at(field, 0), n::TURN_SLOT);
    let [none, damage, influence] = TURN_CODE.get();
    if turn.is_null() {
        None
    } else if turn == none {
        Some(None)
    } else if turn == damage {
        Some(Some(0))
    } else if turn == influence {
        Some(Some(1))
    } else {
        None
    }
}

/// How many fields the region's list has.
fn fields_of(region: Address) -> u32 {
    let (begin, end): (Address, Address) = (at(region, region::FIELDS), at(region, region::FIELDS_END));
    (end.value().wrapping_sub(begin.value()) / 8) as u32
}

/// The region at place `place` made known. A region that X4 moved before in this step is never left out any more, nor
/// is this second place of it: the number of its key counts its Moves of a step.
fn make(place: usize, region: Address, fields: u32) -> Known {
    let (mut turns, turn) = turns(region, fields, kind);
    for before in 0..place {
        let mut other = TABLE.at(before);
        if other.region == region {
            other.turns = NEVER;
            TABLE.set_at(before, other);
            turns = NEVER;
        }
    }
    let known = Known {
        region,
        id: at(region, component::RUNTIME_ID.offset),
        definition: at(region, region::DEFINITION),
        fields,
        turns,
        turn,
        seen: Address::NULL,
        pad: 0,
    };
    TABLE.set_at(place, known);
    MADE.set(MADE.get() + 1);
    known
}

/// The children list at `offset` has one.
fn child(region: Address, offset: usize) -> bool {
    let list: Address = at(region, offset);
    !list.is_null() && at::<u32>(list, n::CHILDREN_COUNT) != 0
}

/// X4's own two tests before a turn at time `now`: a damage field's is due when the time is past it, an influence
/// field's when it is not still ahead (the two differ for a time that is no number).
pub(super) fn due(influence: bool, effect: u64, next: f64, now: f64) -> bool {
    effect != 0
        && if influence { !matches!(next.partial_cmp(&now), Some(Greater | Equal)) } else { now > next }
}

/// The fields with a turn of the region known as `known`, by `f`: the field, an influence field.
fn each(known: &Known, mut f: impl FnMut(usize, Address, bool)) {
    let list: Address = at(known.region, region::FIELDS);
    for (slot, turn) in known.turn[..known.turns as usize].iter().enumerate() {
        f(slot, at(list, 8 * (turn >> 1) as usize), turn & 1 != 0);
    }
}

/// Would X4's Move of `region` do something at the game time `now`? None: it sleeps. The answer is the same whether the
/// region was known before or not, so a client that just joined leaves out the regions the others leave out.
pub(super) fn look(region: Address, now: f64) -> Option<Awake> {
    let place = NEXT.get();
    if place >= REGIONS {
        return Some(Awake::Never);
    }
    NEXT.set(place + 1);
    if place + AHEAD < REGIONS {
        let ahead = TABLE.at(place + AHEAD);
        hint(ahead.region, ahead.seen);
    }
    let mut known = TABLE.at(place);
    let fields = fields_of(region);
    if known.region != region
        || known.id != at::<u64>(region, component::RUNTIME_ID.offset)
        || known.definition != at::<Address>(region, region::DEFINITION)
        || known.fields != fields
    {
        known = make(place, region, fields);
    }
    if known.turns == NEVER {
        return Some(Awake::Never);
    }
    if at::<i32>(region, component::ATTENTION.offset) >= n::ATTENTION {
        return Some(Awake::Attention);
    }
    if !at::<Address>(region, n::TIMELINES).is_null() {
        return Some(Awake::Timelines);
    }
    if child(region, component::CHILDREN) || child(region, component::ATTACHMENTS) {
        return Some(Awake::Children);
    }
    if at::<Address>(region, region::OBJECTS) != at::<Address>(region, n::OBJECTS_END) {
        return Some(Awake::Objects);
    }
    let (mut any, mut first) = (false, Address::NULL);
    each(&known, |slot, field, influence| {
        let next = if influence { n::INFLUENCE_DUE } else { damage_field::NEXT_PASS_TIME };
        any |= due(influence, at(field, n::EFFECT), at(field, next), now);
        if slot == 0 {
            first = field;
        }
    });
    if first != known.seen {
        TABLE.set_at(place, Known { seen: first, ..known });
    }
    any.then_some(Awake::Due)
}

/// The bytes X4's Move of the region just looked at could change, one number.
pub(super) fn sum() -> u64 {
    let known = TABLE.at(NEXT.get().wrapping_sub(1) & (REGIONS - 1));
    let mut sum = 0;
    for (from, to) in n::REGION_BYTES {
        sum = words(known.region.offset(from), to - from, sum);
    }
    if known.turns != NEVER {
        each(&known, |_, field, _| sum = words(field.offset(n::EFFECT), n::FIELD_BYTES, sum));
    }
    sum
}

/// `bytes` from `at` on, added to `sum` so that the order counts.
fn words(at: Address, bytes: usize, sum: u64) -> u64 {
    (0..bytes / 8).fold(sum, |sum, word| {
        (sum ^ at.offset(8 * word).load_plain::<u64>()).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
    })
}
