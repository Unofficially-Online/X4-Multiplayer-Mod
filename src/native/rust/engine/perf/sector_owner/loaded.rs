//! What a launcher has loaded. X4 keeps in each gun the macro of what it shoots with: its own bullet, nothing when it is laid
//! up, and in a launcher one of the missiles its ship carries. A launcher goes on to another kind when the last one of a kind
//! is gone, where it launches: on the PC of the sector's owner alone. The others are told what the ship has left (`stores`),
//! but their launcher stayed at a kind of which there is none. READING of X4 (0x609670 and 0x60b200 go on to the next kind,
//! 0x4e1e30 takes from the stock and touches no launcher), seen in no game yet.
//! So with the stock the owner tells the missile as the one thing the launcher has, by its name, and every PC, the owner too,
//! sets it. Its own bullet and nothing at all are told with the gun's record (`own_snap/drives_of.h`), which has its magazine
//! and its last shot as well.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row, registry};

use super::stores::{self, Thing};
use super::{leave, level};

/// In a gun: the macro of what it shoots with.
const LOADED: usize = 0x2e0;
/// In a gun's macro what all of its kind have, and in that their own bullet's macro.
const KIND: usize = 0x18;
/// See `KIND`.
const BULLET: usize = 0x790;

/// Launchers told of by this PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// or set to what an owner told, on every PC the same,
static SET: AtomicU64 = AtomicU64::new(0);
/// and those of them that had something else loaded.
static CHANGED: AtomicU64 = AtomicU64::new(0);
/// Told missiles without a macro of that name here. The launcher keeps what it has.
static STRANGE: AtomicU64 = AtomicU64::new(0);

/// One more.
fn count(counter: &AtomicU64) {
    counter.fetch_add(1, Relaxed);
}

/// The macro that the gun at `gun` has loaded besides its own bullet; None: that, or nothing.
pub(super) fn other_than_its_own(gun: Address) -> Option<Address> {
    let held = |at: Address, offset: usize| at.offset(offset).load_plain::<Address>();
    let there = |at: &Address| !at.is_null();
    let kind = Some(held(gun, component::MACRO)).filter(there).map(|own| held(own, KIND)).filter(there)?;
    Some(held(gun, LOADED)).filter(there).filter(|&own| own != held(kind, BULLET))
}

/// The gun at `gun` has the macro `missile` loaded from now on. True: it had something else.
pub(super) fn load(gun: Address, missile: Address) -> bool {
    let at = gun.offset(LOADED);
    let is_new = at.load_plain::<Address>() != missile;
    if is_new {
        at.store_plain::<Address>(missile);
    }
    is_new
}

/// The owner: what the launchers among the objects `runtimes` have loaded, into `out`, each as `stores::write_one`; the bytes,
/// None when `out` is too small.
pub(super) fn write(runtimes: &[u64], out: &mut [u8]) -> Option<usize> {
    let mut used = 0;
    for &runtime in runtimes {
        let gun = registry::find(runtime).map(Address::of).filter(|&own| level::is_gun(own));
        let Some(name) = gun.and_then(other_than_its_own).and_then(stores::name_of) else {
            continue;
        };
        let Some(key) = leave::key_of(runtime) else { continue };
        used += stores::write_one(key, &[Thing { name, all: 1, out: 0 }], out.get_mut(used..)?)?;
        count(&TOLD);
    }
    Some(used)
}

/// The live `object` is a gun, and what `told` names is what it has loaded; `counts`: every PC does it. False: it is no gun.
pub(super) fn put(object: Address, told: &[Thing], counts: bool) -> bool {
    if !level::is_gun(object) {
        return false;
    }
    let is_new = told.first().and_then(|own| stores::macro_of(own.name)).map(|missile| load(object, missile));
    if counts {
        count(&SET);
        match is_new {
            Some(true) => count(&CHANGED),
            Some(false) => (),
            None => count(&STRANGE),
        }
    }
    true
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_gn_told", TOLD.load(Relaxed));
    row.u64("sown_gn_set", SET.load(Relaxed));
    row.u64("sown_gn_changed", CHANGED.load(Relaxed));
    row.u64("sown_gn_strange", STRANGE.load(Relaxed));
}
