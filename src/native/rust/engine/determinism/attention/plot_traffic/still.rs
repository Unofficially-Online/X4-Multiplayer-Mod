//! A build plot that gets another size while its build storage stays where it is (frame thread, in a step).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, thread_state, zone};
use x4::{Address, Cell, Row, gate, image, lockstep, tls};

use super::{PLACE, STILL, in_step, mode};

/// X4's `PLACE`: puts a station's build storage behind the near side of its plot, and says so to everybody.
pub(super) type Place = extern "C" fn(Address);
/// X4's build storage of a station, into the second; it answers that one's address.
type StorageOf = extern "C" fn(Address, Address) -> Address;
/// X4's place of a component in one above it at a time, on top of what is in the matrix.
type PlaceIn = extern "C" fn(Address, Address, f64, Address, i32);

/// The build storage of a station (a plain pointer; 0: none).
const STORAGE_OF: u32 = 0x007f_efa0;
/// [zone]: at its next move the zone gets a new traffic object (a byte).
const NEW_TRAFFIC: usize = 0x520;
/// Components up from a storage to its zone, at most.
const HEIGHT: usize = 16;
/// Metres on each axis below which the storage has not moved. A plot's sizes go by whole metres; a client that has just
/// loaded has its places from the save's numbers, the others from their own: a thousandth of a metre apart at most.
const NEAR: f32 = 0.5;
/// The same for each number of its turn.
const TURNED: f32 = 0.001;

/// A place as X4 writes it: the point, then three rows of a turn, four numbers each.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Pose([f32; 16]);

impl Pose {
    /// Where X4 begins.
    const ZERO: Self = Self([0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);

    /// The same place. X4's fourth number of each row says nothing.
    fn is(&self, other: &Self) -> bool {
        (0..16).filter(|at| at % 4 != 3).all(|at| {
            let most = if at < 4 { NEAR } else { TURNED };
            (self.0[at] - other.0[at]).abs() < most
        })
    }
}

/// What happened (the status row): `COUNT_NAMES`.
static COUNTS: [AtomicU64; COUNT_NAMES.len()] = [const { AtomicU64::new(0) }; COUNT_NAMES.len()];
/// Their names: sizes of a plot; those that left the storage where it is; zones that kept their traffic for it; the step
/// of the last of these.
const COUNT_NAMES: [&str; 4] = ["pt_sizes", "pt_still", "pt_kept", "pt_kept_step"];
/// Sizes.
const SIZES: usize = 0;
/// The storage stayed.
const STAYED: usize = 1;
/// The zone kept its traffic.
const KEPT: usize = 2;
/// The last step with one.
const STEP: usize = 3;
/// Every size and whether the storage stayed, in one number: the same on every client.
static HASH: Cell<u64> = Cell::new(0);

/// A build storage where it stands.
#[derive(Clone, Copy)]
struct Stand {
    /// It.
    storage: Address,
    /// Its zone.
    zone: Address,
    /// Its place there.
    pose: Pose,
}

/// The zone above `object`.
fn zone_of(object: Address) -> Option<Address> {
    let mut above = object.component()?.parent()?;
    for _ in 0..HEIGHT {
        if above.is_class_live(zone::CLASS_ID) == Some(true) {
            return Some(above.address());
        }
        above = above.parent()?;
    }
    None
}

impl Stand {
    /// `storage` as it stands now.
    fn of(storage: Address) -> Option<Self> {
        let zone = zone_of(storage)?;
        let now = tls::block_load::<f64>(thread_state::GAME_TIME)?;
        let place_in = image::address(component::function::TRANSFORM_RELATIVE_TO.rva).as_c_fn::<PlaceIn>()?;
        let mut pose = Pose::ZERO;
        place_in(storage, Address::new(core::ptr::from_mut(&mut pose) as usize), now, zone, 0);
        Some(Self { storage, zone, pose })
    }

    /// The build storage of `station`.
    fn of_station(station: Address) -> Option<Self> {
        let storage_of = image::address(STORAGE_OF).as_c_fn::<StorageOf>()?;
        let mut storage = 0usize;
        storage_of(station, Address::new(core::ptr::from_mut(&mut storage) as usize));
        if storage == 0 { None } else { Self::of(Address::new(storage)) }
    }

    /// It stands in the same zone at the same place.
    fn is(&self, other: &Self) -> bool {
        self.zone == other.zone && self.pose.is(&other.pose)
    }

    /// The zone gets a new traffic object at its next move.
    fn renews(&self) -> bool {
        self.zone.offset(NEW_TRAFFIC).load_plain::<u8>() != 0
    }
}

/// In the place of X4's call when a plot got a size: X4 does all it does. When the storage stands where it stood, and
/// only then, the zone's wish for a new traffic object that came with it is gone again. A wish from before stays.
pub(super) extern "C" fn place(station: Address) {
    let Some(own) = image::address(PLACE).as_c_fn::<Place>() else { return };
    let before = if in_step() { Stand::of_station(station) } else { None };
    let renewed = before.is_some_and(|stand| stand.renews());
    own(station);
    let Some(before) = before else { return };
    let still = Stand::of(before.storage).is_some_and(|after| after.is(&before));
    let now = gate::tick();
    COUNTS[SIZES].fetch_add(1, Relaxed);
    HASH.set(lockstep::mix(HASH.get() ^ lockstep::mix(now) ^ u64::from(still)));
    if !still {
        return;
    }
    COUNTS[STAYED].fetch_add(1, Relaxed);
    if !renewed && before.renews() {
        COUNTS[KEPT].fetch_add(1, Relaxed);
        COUNTS[STEP].store(now, Relaxed);
        if mode() >= STILL {
            before.zone.offset(NEW_TRAFFIC).store_plain(0u8);
        }
    }
}

/// Nothing happened yet (a session begins).
pub(super) fn forget() {
    HASH.set(0);
    COUNTS.iter().for_each(|count| count.store(0, Relaxed));
}

/// The status row's fields.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, count) in COUNT_NAMES.into_iter().zip(&COUNTS) {
        row.u64(name, count.load(Relaxed));
    }
    row.hex64("pt_place_hash", HASH.get());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place with number `at` put to `value`.
    fn with(at: usize, value: f32) -> Pose {
        let mut pose = Pose::ZERO;
        pose.0[at] = value;
        pose
    }

    /// Rounding is no move; a metre, a turn and a number that is none are.
    #[test]
    fn what_is_the_same_place() {
        let far = with(2, -6683.945);
        assert!(far.is(&with(2, -6683.946)));
        assert!(!far.is(&with(2, -6684.945)));
        assert!(!far.is(&with(2, -5683.945)));
        assert!((0..3).all(|at| !Pose::ZERO.is(&with(at, 1.0))));
        assert!(!Pose::ZERO.is(&with(6, 0.01)));
        assert!(!Pose::ZERO.is(&with(1, f32::NAN)));
        // the fourth numbers say nothing
        assert!([3, 7, 11, 15].into_iter().all(|at| Pose::ZERO.is(&with(at, 9.0))));
    }

    /// The same place in another zone is another place.
    #[test]
    fn the_zone_counts() {
        let stand = |zone| Stand { storage: Address::new(8), zone: Address::new(zone), pose: Pose::ZERO };
        assert!(stand(16).is(&stand(16)));
        assert!(!stand(16).is(&stand(24)));
    }

    /// The wish is a byte of the zone.
    #[test]
    fn the_zones_wish() {
        let mut zone = [0u8; NEW_TRAFFIC + 1];
        let at = Address::new(zone.as_mut_ptr() as usize);
        let stand = Stand { storage: Address::new(8), zone: at, pose: Pose::ZERO };
        assert!(!stand.renews());
        at.offset(NEW_TRAFFIC).store_plain(1u8);
        assert!(stand.renews());
    }
}
