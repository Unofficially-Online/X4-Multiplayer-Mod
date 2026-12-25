//! Whose number was none in a save.
//!
//! In a player's game both X4s ended in the same periodic save: a zone's place had an X that was no number, X4's
//! formatter throws at such a one, and nobody catches it. Since then our hook at the formatter
//! (session/join/join_precise) writes a 0 instead. Who gives an object such a place is not known, so after a save with
//! such a number this module looks once over all objects and names the first ones whose published place is none.
//!
//! It only reads, and only after such a save: what it finds goes into the status row and nowhere else.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Component, Row, gate, registry};

/// Objects named.
const NAMED: usize = 4;
/// What is kept of an object: its number, the table of its functions, its parent's number and table.
const KEPT: usize = 4;

/// Numbers written as 0 since the start; the step of the last save with one.
static NUMBERS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Where X4 asked for the last one's text (from its image's start); objects whose place is none after that save.
static LAST: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// The first of these objects.
static OBJECTS: [[AtomicU64; KEPT]; NAMED] = [const { [const { AtomicU64::new(0) }; KEPT] }; NAMED];

/// Whether one of the two published places of the object at `object` is none. An object without one, or one that
/// cannot be read, has none to speak of.
fn is_none(object: Address) -> bool {
    [0, component::VIEW_CACHE_STRIDE].into_iter().any(|bank| {
        let place =
            object.offset(component::VIEW0_POSE + bank).read::<Address>().filter(|place| !place.is_null());
        place
            .and_then(|place| place.read::<[f32; 3]>())
            .is_some_and(|place| !place.iter().all(|x| x.is_finite()))
    })
}

/// An object's number and the table of its functions.
fn name(object: Component) -> [u64; 2] {
    [object.runtime_id().unwrap_or(0), object.vtable_rva().unwrap_or(0).into()]
}

/// A save is written in which `numbers` numbers were none, the last one asked for at `call`.
fn told(numbers: u64, call: u32) {
    NUMBERS[0].fetch_add(numbers, Relaxed);
    NUMBERS[1].store(gate::tick(), Relaxed);
    LAST[0].store(call, Relaxed);
    let Some(map) = registry::map() else { return };
    let mut found = 0;
    registry::each_live(map, |object: Component| {
        let at = Address::of(object);
        if !is_none(at) {
            return;
        }
        if let Some(kept) = OBJECTS.get(found as usize) {
            let parent = at.offset(component::PARENT.offset).read::<Address>().and_then(Address::component);
            let [[id, table], [over, above]] = [name(object), parent.map_or([0; 2], name)];
            kept.iter().zip([id, table, over, above]).for_each(|(kept, now)| kept.store(now, Relaxed));
        }
        found += 1;
    });
    LAST[1].store(found, Relaxed);
}

/// The status row's fields, once a save had such a number: how many since the start, the step and the call of the
/// last one, objects whose place is none, and the first of them as number:table:parent's number:its table.
pub(crate) fn fields(row: &mut Row<'_>) {
    let [numbers, step] = NUMBERS.each_ref().map(|number| number.load(Relaxed));
    if numbers == 0 {
        return;
    }
    let [call, found] = LAST.each_ref().map(|last| last.load(Relaxed));
    row.u64("none_saved", numbers).u64("none_step", step).hex_u64("none_call", call.into());
    row.uint("none_objects", found);
    for object in OBJECTS.iter().take(found as usize) {
        let [id, table, over, above] = object.each_ref().map(|kept| kept.load(Relaxed));
        row.key("none_at").append_hex_u64(id).append_text(":").append_hex_u64(table);
        row.append_text(":").append_hex_u64(over).append_text(":").append_hex_u64(above);
    }
}

/// What session/join tells after a save.
mod to_c {
    x4::c_api_function! { [] x4nones told(numbers: u64, call: u32) = super::told(numbers, call) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Any of the three numbers of either place counts; no place at all does not.
    #[test]
    fn a_place_is_none_by_any_of_its_numbers() {
        const WORDS: usize = (component::VIEW0_POSE + component::VIEW_CACHE_STRIDE) / size_of::<usize>() + 1;
        let good = [1.0f32, -2.0e9, 0.0];
        let mut object = [0usize; WORDS];
        let at = Address::new(object.as_ptr() as usize);
        assert!(!is_none(at));
        for bank in 0..2 {
            let word = (component::VIEW0_POSE + bank * component::VIEW_CACHE_STRIDE) / size_of::<usize>();
            object[word] = good.as_ptr() as usize;
            assert!(!is_none(Address::new(object.as_ptr() as usize)));
            for number in 0..3 {
                for none in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
                    let mut place = good;
                    place[number] = none;
                    object[word] = place.as_ptr() as usize;
                    assert!(is_none(Address::new(object.as_ptr() as usize)), "{bank} {number} {none}");
                }
            }
            object[word] = good.as_ptr() as usize;
        }
    }
}
