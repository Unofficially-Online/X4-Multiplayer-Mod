//! HOW LONG THE WAY OF A TRADE'S DRONES IS, the same on every PC.
//! A deal that is not over when a sector opens goes on with drones. Where no player is near X4 shows none: it works out once how
//! long their way is, and the goods are there when that time is over (READING). Are the ship and the station in one zone, the way
//! is what lies between them, else a flat 6,000 m. And which zone they are in it asks the copy it keeps of everything for the
//! picture. Of what is far from every player that copy is written anew only where something comes, goes or docks, and in a sector
//! with an owner that comes about in another way on each PC.
//! MEASURED: without owners the copies are the same on every PC (8 games of up to 24,500 steps, PATH_PARALLEL, `vc_hash`), with
//! owners they were not in any of 6.
//! MEASURED (test-asks-0516; 0515 and 0514 the same): a ship docked at a station of a sector with an owner, and eight steps later
//! the copy of one PC alone had it in the zone it came from. The sector opened 190 steps behind that, the deal of the two went on
//! in the same step on both PCs, and one had its goods 9.1 seconds later, the other not in the 90 seconds to its end: the worlds
//! were apart. That the copy was still the old one when the deal went on is INFERENCE: no row said it.
//! So where sectors can have owners the zone such a thing is in answers, not its copy. The two places the way lies between come
//! from the simulation already (determinism/attention/region_camera). What is seen stays as it was.
//! `sown_zq_asked`: how often that was for a thing in a sector every PC works out, `sown_zq_sum`: one number made of the
//! answers. These two are the same on every PC. Each PC's own: `sown_zq_apart`, how often the copy had another zone; above 0 on
//! one PC alone, and the hole was there.
//! Not covered: a way X4 had worked out before the sector opened; it keeps that one.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, zone};
use x4::{Address, Row, lockstep};

use super::events::count;
use super::wanted::x4s;
use super::{Decides, decides, hangs, leave, local, stepped};
use crate::determinism::attention::region_camera::{add_reference, cached_ancestor};

/// X4's question which zone a thing is in: the thing, where the answer goes, and whether the thing may be that zone itself.
pub(super) type ZoneFn = extern "C" fn(Address, Address, u8) -> Address;
/// This (9.00).
pub(super) const ZONE: u32 = 0x48_73e0;

/// Such questions in sectors every PC works out,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and one number made of the answers.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Times the copy had another zone.
static APART: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &SUM, &APART].iter().for_each(|own| own.store(0, Relaxed));
}

/// X4 works out the way between two things in its pass over the small traffic (see `pictures`): which zone is the `thing` in?
pub(super) extern "C" fn on_zone(thing: Address, to: Address, itself: u8) -> Address {
    if !super::requested() || itself != 0 || thing.is_null() {
        return x4s::<ZoneFn>(ZONE)(thing, to, itself);
    }
    let own = stepped::zone_around(hangs::parent_of(thing));
    let is_all = decides(local::sector_key(thing.value())) == Decides::Everyone;
    answered(is_all, [thing, own].map(name_of), cached_ancestor(thing, zone::CLASS_ZONE, false) != own);
    // X4 gives the answer back when it is done with it.
    if !own.is_null() {
        add_reference(own);
    }
    to.store_plain(own);
    to
}

/// The name of the thing at `own` on every PC, or that of its place, as for a zone the traffic comes to (`pictures`); 0: none.
fn name_of(own: Address) -> u64 {
    if own.is_null() {
        return 0;
    }
    let runtime = own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    leave::key_by_all(runtime).or_else(|| super::zone_place(runtime)).unwrap_or(0)
}

/// The thing and its zone have these `names`. `is_all`: every PC works out its sector; `is_apart`: its copy had another zone.
pub(super) fn answered(is_all: bool, names: [u64; 2], is_apart: bool) {
    if is_apart {
        count(&APART);
    }
    if is_all {
        count(&ASKED);
        SUM.fetch_add(lockstep::seed(names[0], names[1], 0, 0, 0, 0), Relaxed);
    }
}

/// `sown_zq_asked`, `_sum` and `_apart`.
pub(super) fn counts() -> [u64; 3] {
    [&ASKED, &SUM, &APART].map(|own| own.load(Relaxed))
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    let [asked, sum, apart] = counts();
    row.u64("sown_zq_asked", asked);
    row.hex_u64("sown_zq_sum", sum);
    row.u64("sown_zq_apart", apart);
}
