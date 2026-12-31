//! WHAT TURNS BY ITSELF ON A SHIP HAS A NUMBER OF ITS OWN where the cure for it is off (`X4MP_TURNING=0`). A few kinds of ships
//! have a solid part that turns for ever: two large and one very large fighting ship, a large miner, a flagship, a supply ship
//! and two corvettes (MEASURED: the 2,055 files of X4 and its extensions that say what a thing is made of, 30 Dec). Where such
//! a part stands hangs on when a PC has built the ship, and `loops` puts it right. With that off it is each PC's own, and one
//! such ship made the number of all shapes (`poses`, `sown_po_shapes`) unlike to the end of a game, which then said nothing of
//! any other part. So there such parts of ships, and all that they carry, are in `sown_po_turning` and in no other number of
//! `poses`. On a part of a station `loops` puts them right in any case: they stay in `sown_po_shapes`. HOW HARD SUCH A SHIP IS
//! TO TURN and where its middle is hang on them all the same: `sown_ie_sum` and `sown_pb_places` are then unlike by it, and
//! rightly, for the next hit is another one.
//!
//! WHICH PARTS OF A THING ARE SOLID, or carry something that is (`Movers`): `loops` has all others turn as they do. MEASURED
//! (crowd174-0564): what jumped for a player there, by up to half a round, were the lights and the flames of four ships, moved
//! pictures that nothing hits. In all of X4's files two factories, a radar dish, some landmarks and the ships above have a solid
//! part that repeats itself (the same count). A THING WITHOUT A BODY here, far or just coming near, says nothing of that, and no
//! posing asks again when its body comes. Nobody sees it closely, so all its parts count then, as before.
use x4::data::component;
use x4::data::x_phys_child_shape::proposed::PHYSICS_CHILD_SHAPE_PART;
use x4::{Address, Cell, registry};

use super::doorways::{self, PART_PLACE};
use super::{built, loops, pilot, poses};
use crate::session::join::join_body::{BODIES_PER_OBJECT, find_body};

/// Which part of its thing a shape stands for, as the thing's kind has it (READING, 0xc6580); null: the thing as a whole.
const OF_PART: usize = 0x30;
/// Where something is in X4's files: the part of its thing that it is on (READING, 0x74be30); null: on none.
const ON_PART: usize = 0x40;
/// So many parts and things may carry one another.
const DEEP: usize = 64;

/// The thing asked for last, by its runtime ID: all parts of one stand together.
struct Last(Cell<(u64, Address)>);

impl Last {
    /// Nothing yet.
    const fn new() -> Self {
        Self(Cell::new((0, Address::NULL)))
    }

    /// The live thing that the part with this `shape` is of, and which part of it; None: that is gone.
    fn part_of(&self, shape: Address) -> Option<[Address; 2]> {
        let of = shape.offset(PHYSICS_CHILD_SHAPE_PART).load_plain::<u64>();
        if self.0.get().0 != of {
            self.0.set((of, registry::find(of).map_or(Address::NULL, Address::of)));
        }
        let thing = self.0.get().1;
        (!thing.is_null()).then(|| [thing, shape.offset(OF_PART).load_plain::<Address>()])
    }
}

/// What moves a solid part of a thing, or something that carries one, by its number: a bit of each.
pub(super) struct Movers([u64; 8]);

impl Movers {
    /// None,
    pub(super) const NONE: Self = Self([0; 8]);
    /// and all there can be.
    pub(super) const ALL: Self = Self([!0; 8]);

    /// Those of the live thing `own`, by the bodies it has here and what hangs on it. None: it has no body here.
    pub(super) fn of(own: Address) -> Option<Self> {
        let (mut all, last, mut has_body) = (Self::NONE, Last::new(), false);
        for body in (0..BODIES_PER_OBJECT).filter_map(|which| find_body(own, which)) {
            has_body = true;
            for part in poses::shapes(body.record).filter_map(|shape| last.part_of(shape)) {
                all.adds(part, own);
            }
        }
        // What hangs on it may have a body of its own.
        built::children(own).for_each(|child| all.adds([child, Address::NULL], own));
        has_body.then_some(all)
    }

    /// Those that carry the `part` of a thing in the body of `own`, too.
    pub(super) fn adds(&mut self, part: [Address; 2], own: Address) {
        is_carried(part, own, |thing, at| {
            if thing == own
                && let Some(word) = self.0.get_mut(at / 64)
            {
                *word |= 1 << (at % 64);
            }
            false
        });
    }

    /// The one with this number does; there is no room to know it of the last ones, which count as if they did.
    pub(super) fn has(&self, at: usize) -> bool {
        self.0.get(at / 64).is_none_or(|word| word >> (at % 64) & 1 != 0)
    }

    /// There is one.
    pub(super) fn is_any(&self) -> bool {
        self.0 != [0; 8]
    }
}

/// A live ship whose body may have parts that turn by themselves.
pub(super) struct Ship(Address, Last);

impl Ship {
    /// The live thing `owner`, if it is one.
    pub(super) fn of(owner: Address) -> Option<Self> {
        (!loops::is_whole() && pilot::is_ship(owner)).then(|| Self(owner, Last::new()))
    }

    /// Where the part with this `shape`, one of its bodies', stands is each PC's own: see above.
    pub(super) fn is_own(&self, shape: Address) -> bool {
        self.1.part_of(shape).is_some_and(|part| is_carried(part, self.0, loops::repeats))
    }
}

/// The `part` of `thing`, or something that carries it up to the whole of `owner`, turns for ever: what `turns` says of a thing and
/// the number of what moves a part of it.
pub(super) fn is_carried(
    [mut thing, mut part]: [Address; 2],
    owner: Address,
    mut turns: impl FnMut(Address, usize) -> bool,
) -> bool {
    for _ in 0..DEEP {
        let place = if part.is_null() {
            if thing == owner {
                return false;
            }
            let on = thing.offset(component::PARENT_CONNECTION).load_plain::<Address>();
            thing = thing.offset(component::PARENT.offset).load_plain::<Address>();
            on
        } else {
            if doorways::moved_by(part).is_some_and(|at| turns(thing, at)) {
                return true;
            }
            part.offset(PART_PLACE).load_plain::<Address>()
        };
        if thing.is_null() || place.is_null() {
            return false;
        }
        part = place.offset(ON_PART).load_plain::<Address>();
    }
    false
}
