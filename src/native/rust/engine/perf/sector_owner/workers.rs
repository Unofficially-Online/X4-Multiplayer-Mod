//! HOW THE WORKERS OF A STATION GROW, in a sector with an owner.
//! X4 lets the people of a station grow or go when it renews the station's offers, and every PC does that in the same step
//! (`stock`). How many there may be goes by how much hull the station's dwellings have left, of each race the average
//! (READING: 0x430d40). In a sector with an owner a shot, and the drone that mends it, change that hull on the owner's PC at
//! once and on the others with its next turn. So the same renewal gave each PC another number of people: near27-save (0527),
//! station 7e6ef, 1,814 | 1,811 in the two saves, all of the same second (MEASURED). They eat other amounts, so from step 14,986
//! to the end the station had other wares, other prices and other wishes on each PC, and the sector would have opened so. No
//! check of the game's own said a word: what is in a sector with an owner is not compared.
//!
//! So while X4 works that out for such a station, each dwelling has the hull every PC was told last (`hurt`), the owner too, and
//! a dwelling nothing is told of is whole. Behind it this PC's own hulls are back.
//!
//! `sown_hm_asked`, how often, and `sown_hm_sum`, made of the hulls it went by, are the same on every PC, the first above 0 says
//! that this stands. `sown_hm_otherwise` is each PC's own: dwellings whose hull was another one here. `sown_hm_full` stays 0:
//! dwellings of one station there was no room for.
//! Not covered: the station's menu shows how the people will grow by this PC's own hulls. A dwelling that broke for good on its
//! owner's PC counts there no longer, and on the others until they are told.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, destructible};
use x4::{Address, Row, gate, guard, lockstep};

use super::events::count;
use super::wanted::x4s;
use super::{Decides, built, decides, hurt, leave, local};

/// X4 works out how many people of each race a station has from now on: the station, where the answer goes. Whether they are
/// others than before.
pub(super) type GrowsFn = extern "C" fn(Address, Address) -> u32;

/// See `GrowsFn`. X4 calls it where it renews the offers, at one place, and `trade::sites` stands there.
pub(super) const GROWS: u32 = 0x43_0d40;
/// X4's class of a module people live in.
const DWELLING: i32 = 0x31;
/// Dwellings of one station whose hull this PC has otherwise, at most.
const DWELLINGS: usize = 128;

/// A dwelling: where it is, the hull it has on this PC and the one every PC was told.
type Dwelling = (Address, [f64; 2]);

/// Stations whose people grew by what was told: the same on every PC.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Which hulls their dwellings had for that, in no order: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Dwellings that had another one on this PC.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Dwellings there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The hull of `own` is another one here than told: what is to be put there meanwhile.
pub(super) fn is_otherwise(&[own, told]: &[f64; 2]) -> bool {
    own.to_bits() != told.to_bits()
}

/// X4 renews the offers of `station` and works out how its people grow.
pub(super) extern "C" fn on_grows(station: Address, answer: Address) -> u32 {
    let grows = || x4s::<GrowsFn>(GROWS)(station, answer);
    let is_owned = super::requested()
        && gate::on_frame_thread()
        && !station.is_null()
        && decides(local::sector_key(station.value())) != Decides::Everyone;
    if !is_owned {
        return grows();
    }
    count(&ASKED);
    let mut others: [Dwelling; DWELLINGS] = [(Address::new(0), [0.0; 2]); DWELLINGS];
    let mut found = 0;
    for own in dwellings(station).filter(|(_, hulls)| is_otherwise(hulls)) {
        match others.get_mut(found) {
            Some(place) => {
                *place = own;
                found += 1;
            }
            None => count(&FULL),
        }
    }
    let others = &others[..found];
    OTHERWISE.fetch_add(found as u64, Relaxed);
    let put = |which: usize| {
        let hulls = others.iter().map(|&(own, hulls)| (own.offset(destructible::HULL), hulls[which]));
        hulls.for_each(|(at, hull)| at.store_plain::<f64>(hull));
    };
    put(1);
    guard::finally(grows, || put(0))
}

/// The dwellings of the live `station` in a sector with an owner; what they were told goes into the sum.
fn dwellings(station: Address) -> impl Iterator<Item = Dwelling> {
    let lived_in = |own: &Address| own.component().and_then(|own| own.is_class(DWELLING)) == Some(true);
    built::children(station).filter(lived_in).filter_map(|own| {
        let told = hurt::hull_for_all(own)?;
        let key = leave::key_of(own.offset(component::RUNTIME_ID.offset).load_plain::<u64>()).unwrap_or(0);
        SUM.fetch_add(lockstep::seed(0, gate::tick(), key, told.to_bits(), 0, 0), Relaxed);
        Some((own, [own.offset(destructible::HULL).load_plain::<f64>(), told]))
    })
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_hm_asked", ASKED.load(Relaxed));
    row.hex64("sown_hm_sum", SUM.load(Relaxed));
    row.u64("sown_hm_otherwise", OTHERWISE.load(Relaxed));
    row.u64("sown_hm_full", FULL.load(Relaxed));
}
