//! What the look at a region takes from X4 9.00: the code it was read from, pinned, and the words it asks. Read with
//! the atlas on 24 Dec: `U::Region::Move` (0x767410, the hook's own pin), `Positional::Move`, the turn (vtable slot 8)
//! of every kind of region field.
use x4::data::{component, damage_field, positional, region};
use x4::facts::Function;
use x4::{Address, image};

/// The code it was read from.
pub(super) static PINS: [&Function; 8] = [
    &region::pin::MOVE,
    &positional::pin::MOVE_BODY,
    &component::pin::CHILDREN_BEGIN,
    &region::pin::ATTENTION_REACHES,
    &region::pin::NO_PEOPLE,
    &region::pin::FIELD_NO_TURN,
    &region::pin::INFLUENCE_TURN,
    &damage_field::proposed::function::PASS,
];

/// The two places of a region's table that decide what its Move does, and what stands there.
pub(super) const REGION_SLOTS: [(usize, u32); 2] =
    [(0x1580, region::pin::ATTENTION_REACHES.rva), (0x1c08, region::pin::NO_PEOPLE.rva)];
/// A region's table.
pub(super) const REGION_VTABLE: u32 = region::global::VTABLE.rva;
/// A field's place for its turn in its table.
pub(super) const TURN_SLOT: usize = 0x40;

/// Where X4's three turns of a field are: none, a damage field's, an influence field's.
pub(super) fn turn_code() -> [Address; 3] {
    [region::pin::FIELD_NO_TURN, damage_field::proposed::function::PASS, region::pin::INFLUENCE_TURN]
        .map(|turn| image::address(turn.rva))
}

/// The attention from which a region makes its objects.
pub(super) const ATTENTION: i32 = 3;
/// A component: its animation timelines, NULL none.
pub(super) const TIMELINES: usize = 0x208;
/// A list of children: how many (u32).
pub(super) const CHILDREN_COUNT: usize = 0x20;
/// A region: its object list's end.
pub(super) const OBJECTS_END: usize = 0x2a8;
/// A damage or influence field: NULL when it does nothing.
pub(super) const EFFECT: usize = 0x10e0;
/// An influence field: when its next turn is (f64).
pub(super) const INFLUENCE_DUE: usize = 0x1118;
/// A region's bytes that its Move could change: all of the class but the references, which any thread takes, and the
/// view cache, which the picture's threads write.
pub(super) const REGION_BYTES: [(usize, usize); 2] = [(0x48, 0xd0), (0x1e0, 0x2b8)];
/// The bytes of a field with a turn that the turn writes, from `EFFECT` on.
pub(super) const FIELD_BYTES: usize = 0x40;
