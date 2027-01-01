//! THE ROCKS OF A SECTOR IN ITS ROW OF THE LOG (row 589). What X4 makes out of a field has a name made of its place
//! (`world_created::by_place`), and nothing named so is in any sum: not in a census, not in a look, not in the parts of
//! `SECTOR_OWNER_SUMS`, which go by the objects a join carries (MEASURED by v3-slots: 0 of 3,101 rows of a census). So a rock one PC
//! alone had showed only where something else parted by it: rows 463, 476, 581 and 585.
//! So the row says it, too, in the steps in which it is written anyway and for the sectors that are everybody's then, as all of it:
//! `rocks=`, how many rocks there are; `rname=`, a sum of their names; `rheld=`, of how many hold each (row 585: the number was told
//! nowhere, and a rock went on one PC and stayed on another); `rmuch=`, of how much is in each. The same on every PC in a
//! sector nobody works out: a reader compares them as all the others, and no game stops on them.
//! A number that is unlike says which kind it is: with `rocks` alike and `rname` unlike each PC has one the other lacks.
//! NOT IN IT: crystals. One that comes by the name of its rock hangs on each PC when the rock has a body there, and is no difference
//! (`last_word`); what one PC alone hung shows by `sown_sl_crystals_sum`. And what has no name of its place: a piece broken off a rock has
//! one of its step, and is in the other sums.
//! It costs one more walk over what hangs under the sector, in the steps of such a row alone; the row's `us=` has it in it.
use x4::{Address, lockstep, registry};

use super::region_things;
use crate::determinism::creation::world_created;

/// How many numbers there are: how many rocks, and the sums of their names, holders and wares.
pub(super) const NUMBERS: usize = 4;

/// A rock: its name, how many hold it, how much is in it.
pub(super) type Rock = [u64; 3];

/// The live rock with the runtime ID `runtime` that is named by its place; None: it is something else.
fn rock(runtime: u64) -> Option<Rock> {
    let name = Some(world_created::lookup(runtime)).filter(|&name| world_created::is_by_place(name))?;
    let own = registry::find(runtime).map(Address::of).filter(|&own| region_things::is_rock(own))?;
    Some([name, region_things::held(own).into(), region_things::much_in(own).into()])
}

/// See `NUMBERS`. X4 keeps its children in an order of each PC's own: these do not depend on it.
pub(super) fn of(rocks: impl Iterator<Item = Rock>) -> [u64; NUMBERS] {
    rocks.fold([0; NUMBERS], |[many, names, held, much], [name, holders, wares]| {
        let with = |what: u64| lockstep::mix(name ^ lockstep::mix(what + 1));
        [
            many + 1,
            names.wrapping_add(lockstep::mix(name)),
            held.wrapping_add(with(holders)),
            much.wrapping_add(with(wares)),
        ]
    })
}

/// The same of the rocks among the objects with these `runtimes`.
pub(super) fn of_all(runtimes: &[u64]) -> [u64; NUMBERS] {
    of(runtimes.iter().filter_map(|&own| rock(own)))
}
