//! A SHIP IN A HIGHWAY THROUGH WHICH A PLAYER FLIES IS TOLD AS ANY OTHER, AND LEAVES THE HIGHWAY AS ANY OTHER.
//! While a player flies through a highway X4 makes a scene in it and hands every other ship there to that scene, which puts a
//! controller of its own in front of the ship's. Only the PCs with such a player near have the scene. What a record tells of a
//! ship is read from its controller, so nothing was told of the place, the way and the flight of a ship in a scene, and nothing
//! of it was taken in on a PC with the scene; and a ship that left the highway was turned into its new sector twice there.
//! MEASURED (kits 0510 and 0511): of 17 ships that crossed out of or into such a scene 12 were not the same on every PC behind
//! it, 6e24e and 94868 in hl11-near and 911cf in hl10-near among them, and flew apart from there.
//! So a record looks behind the scene's controller, and a ship that crosses, or is told in another zone, leaves the scene
//! first, by X4's own function (session/own_snap/scene_of.h). Nobody sees less by it: a ship that crosses out of a highway
//! leaves the scene in that step anyway, and who stays in the highway stays in the scene.
//! All counters are each PC's own, for only some have a scene. `sown_tn_told` and `_taken`: how often a ship was looked behind to
//! tell it, or look at it, and to take in what was told; `_moved` and `_crossed`: ships that left a scene. `sown_tn_crossed` above
//! 0 on one PC: this was needed. `_lost` must be 0.
//! A SHIP IN A SCENE THAT IS GONE. X4 takes a highway's scene down when nobody is near on this PC any longer, and lets the ships
//! out. By our own rule (determinism/navigation/highway_players) a player flew in the highway still, for another PC works out that
//! sector, and so each ship went straight back into the scene, which had no highway from then on: the ship was nowhere, nothing
//! that was told of it was taken in, and it crossed without a word to the scripts. MEASURED (hl40-loop, kit 0540, 2,735, and the
//! worlds parted in 2,742). Now nobody rides in a scene that is taken down. `sown_tn_ended`: ships that were let out so while a
//! player flew there still, each PC's own; above 0 says that it stands. `sown_tn_gone`: how often a ship was met in a scene without
//! a highway. MUST STAY 0.
//! A SHIP THAT IS HUNG INTO SUCH A HIGHWAY IS HANDED TO THE SCENE AT ONCE. One that crosses had left its scene, and was then hung
//! where its owner told it. Where that was the highway with the scene, and the ship had been in another zone on this PC, it went
//! over in the scene after all. MEASURED (three ring games of three, ship 83628 at 1,046 in loop2-0550h-asks): X4 told the
//! scripts on the owner's PC alone that it had left the highway, and on the others it stood still in the next one from then on.
//! So it leaves the scene once more, before its state goes in. `sown_tn_again`: how often, each PC's own; above 0 on some PC that
//! does not work the sector out says that this was needed.
//! Not covered: a late join tells nothing of such a ship either. X4's scripts see a ship in a scene where its player sees it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

/// What can be done with a ship in a scene, in the order of C's `OWN_SNAP_SCENE_TOLD` and those behind it, with its counter.
const NAMES: [&str; 8] = [
    "sown_tn_told",
    "sown_tn_taken",
    "sown_tn_moved",
    "sown_tn_crossed",
    "sown_tn_lost",
    "sown_tn_gone",
    "sown_tn_ended",
    "sown_tn_again",
];
/// The first ones are in the `PERF_HANDS` row, the others in `PERF_NEWEST`.
const FIRST: usize = 5;
/// The one that C does not count.
const ENDED: i32 = 6;

static DID: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];

/// Another session begins.
pub(super) fn forget() {
    DID.iter().for_each(|own| own.store(0, Relaxed));
}

/// `what` was done with a ship in a scene.
pub(super) fn did(what: i32) {
    if let Some(own) = usize::try_from(what).ok().and_then(|at| DID.get(at)) {
        own.fetch_add(1, Relaxed);
    }
}

/// Any thread: X4 lets a ship out of a scene it takes down, and asks whether somebody rides there, who `is_there` still.
pub(super) fn ends(is_there: bool) {
    if is_there {
        did(ENDED);
    }
}

/// The counters, for a test.
#[cfg(test)]
pub(super) fn all() -> [u64; NAMES.len()] {
    core::array::from_fn(|at| DID[at].load(Relaxed))
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, own) in NAMES.iter().zip(&DID).take(FIRST) {
        row.u64(name, own.load(Relaxed));
    }
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    for (name, own) in NAMES.iter().zip(&DID).skip(FIRST) {
        row.u64(name, own.load(Relaxed));
    }
}

mod to_c {
    x4::c_api_function! { [] x4sown tunnel(what: i32) = super::did(what) }
}
