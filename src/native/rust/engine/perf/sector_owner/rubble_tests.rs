//! Which rocks the census leaves out.
use x4::Address;
use x4::data::{
    asteroid, component, effect_object, galaxy, lock, lockbox, object, recyclable, sector, ship_small, zone,
};

use super::rubble::{Strewn, is_left_out, is_of_the_picture, is_own_crystal};
use crate::determinism::creation::world_created::by_place;

/// Where the functions of a rock stand in these tests, which have no X4;
const ROCKS: usize = 0x1000;
/// and those of a sector.
const SECTORS: usize = 0x2000;

/// Words of an object up to its parent.
const WORDS: usize = component::PARENT.offset / size_of::<usize>() + 1;
/// The word of its runtime ID.
const RUNTIME: usize = component::RUNTIME_ID.offset / size_of::<usize>();
/// The runtime ID of what a field made and `strewn` named;
const NAMED: usize = 7;
/// and of what lies in X4's store with another number.
const KEPT: usize = 8;

/// An object with X4's functions `kind` and the runtime ID `runtime`, on nothing.
fn thing(kind: u32, runtime: usize) -> [usize; WORDS] {
    let mut own = [0; WORDS];
    own[0] = kind as usize; // here: which they are, and not where they stand
    own[RUNTIME] = runtime;
    own
}

/// The object `own` hangs on `above` from now on.
fn hang(own: &mut [usize; WORDS], above: &[usize; WORDS]) {
    own[WORDS - 1] = above.as_ptr() as usize;
}

/// See `Strewn::of`.
fn strewn(own: &[usize; WORDS]) -> Option<Strewn> {
    let key_of = |runtime| if runtime == NAMED as u64 { by_place(5) } else { runtime };
    let is_kept = |thing: Address| thing.offset(component::RUNTIME_ID.offset).read::<usize>() == Some(KEPT);
    Strewn::of(own.as_ptr() as usize, |functions| functions.value() as u32, key_of, is_kept)
}

/// An effect of the picture is left out wherever it is, and nothing is read of it; no other kind is for that.
#[test]
fn an_effect_of_the_picture_is_left_out() {
    let effect = effect_object::global::VTABLE.rva;
    assert!(is_left_out(0, effect, false) && is_left_out(0, effect, true) && is_of_the_picture(effect));
    let others = [asteroid::global::VTABLE.rva, sector::global::VTABLE.rva, zone::global::VTABLE.rva, 0];
    assert!(!others.iter().any(|&kind| is_of_the_picture(kind)));
}

/// THE FAULT: a wreck a new world begins with, with everybody's number, went into X4's store on the PC whose player is far, and the
/// census counted it there. A rock and a wreck are out of a field whatever they are named; in a zone they count.
#[test]
fn a_rock_and_a_wreck_are_left_out_without_a_parent_alone() {
    let its_zone = thing(zone::global::VTABLE.rva, 1);
    let kinds =
        [(asteroid::global::VTABLE.rva, Strewn::Rock), (recyclable::global::VTABLE.rva, Strewn::Wreck)];
    for (kind, is_so) in kinds {
        let mut own = thing(kind, 2);
        assert_eq!(strewn(&own), Some(is_so));
        hang(&mut own, &its_zone);
        assert_eq!(strewn(&own), None, "it lies in a zone");
    }
}

/// THE FAULT: two PCs of three had made a lock box round another PC's player and laid it into X4's store, and the census counted it
/// there. Whatever its class, what has its name from its place is out of a field, and so is what lies in the store.
#[test]
fn all_a_field_makes_is_left_out() {
    let its_zone = thing(zone::global::VTABLE.rva, 1);
    for kind in [lockbox::global::VTABLE.rva, object::global::VTABLE.rva, 0x1234] {
        for runtime in [NAMED, KEPT] {
            let mut own = thing(kind, runtime);
            assert_eq!(strewn(&own), Some(Strewn::Other));
            hang(&mut own, &its_zone);
            assert_eq!(strewn(&own), None, "it lies in a zone");
        }
    }
}

/// What lies nowhere and is no field's counts: a ship, a plain object, a lock box, and what a script made and has not placed.
#[test]
fn what_is_no_fields_counts_without_a_parent() {
    let kinds = [
        ship_small::global::VTABLE.rva,
        object::global::VTABLE.rva,
        lockbox::global::VTABLE.rva,
        sector::global::VTABLE.rva,
        zone::global::VTABLE.rva,
        galaxy::global::VTABLE.rva,
        0,
    ];
    assert!(!kinds.iter().any(|&kind| strewn(&thing(kind, 2)).is_some()));
}

/// All that hangs on it goes with it, at any depth: the locks of a box, and what is in one of its crates. On a box in a zone it
/// counts, and so does what a ship that lies nowhere has with it, a field's or not.
#[test]
fn what_hangs_on_it_goes_with_it() {
    let its_zone = thing(zone::global::VTABLE.rva, 1);
    let ship = thing(ship_small::global::VTABLE.rva, 2);
    let mut its_box = thing(lockbox::global::VTABLE.rva, NAMED);
    let mut its_lock = thing(lock::global::VTABLE.rva, 3);
    let mut deeper = thing(object::global::VTABLE.rva, 4);
    hang(&mut its_lock, &its_box);
    hang(&mut deeper, &its_lock);
    assert_eq!([strewn(&its_lock), strewn(&deeper)], [Some(Strewn::Other); 2]);
    for above in [&its_zone, &ship] {
        hang(&mut its_box, above);
        assert_eq!([strewn(&its_box), strewn(&its_lock), strewn(&deeper)], [None; 3]);
    }
}

/// Whoever hangs on himself is no field's, and is not looked at for ever.
#[test]
fn a_ring_of_parents_ends() {
    let mut own = thing(asteroid::global::VTABLE.rva, NAMED);
    own[WORDS - 1] = own.as_ptr() as usize;
    assert_eq!(strewn(&own), None);
}

/// THE FAULT: a crystal went into X4's store with its rock, and the census counted it on the PCs whose store had it. What hangs
/// on a rock in a zone counts, and so does what hangs on anything else without a parent.
#[test]
fn a_crystal_goes_with_its_rock() {
    let its_zone = thing(zone::global::VTABLE.rva, 1);
    let mut rock = thing(asteroid::global::VTABLE.rva, 2);
    let mut crystal = thing(object::global::VTABLE.rva, 3);
    hang(&mut crystal, &rock);
    assert_eq!(strewn(&crystal), Some(Strewn::Rock));
    hang(&mut rock, &its_zone);
    assert_eq!(strewn(&crystal), None);
    let other = thing(sector::global::VTABLE.rva, 2);
    hang(&mut crystal, &other);
    assert_eq!(strewn(&crystal), None);
}

/// THE FAULT: with numbers of each PC's own a crystal is on the PC alone whose player is near its rock, and the census counted it
/// there. One with everybody's number counts, and so does what hangs on anything but a rock, or on nothing.
#[test]
fn a_crystal_of_this_pcs_own_is_left_out() {
    let zone_of_it = [0usize; WORDS];
    let mut rock = [0usize; WORDS];
    let mut crystal = [0usize; WORDS];
    rock[0] = ROCKS;
    rock[WORDS - 1] = zone_of_it.as_ptr() as usize;
    crystal[RUNTIME] = 7;
    crystal[WORDS - 1] = rock.as_ptr() as usize;
    let is_out = |own: &[usize; WORDS], number: u64| {
        is_own_crystal(own.as_ptr() as usize, || Address::new(ROCKS), |runtime| runtime == number)
    };
    assert!(is_out(&crystal, 7));
    assert!(!is_out(&crystal, 8), "everybody has it");
    assert!(!is_out(&rock, 0), "a rock in a zone");
    rock[0] = SECTORS;
    assert!(!is_out(&crystal, 7));
    crystal[WORDS - 1] = 0;
    assert!(!is_out(&crystal, 7));
}
