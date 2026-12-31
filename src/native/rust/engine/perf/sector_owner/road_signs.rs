//! The signs X4 puts up beside a highway. When a highway comes near enough to somebody and has none, X4 puts one up five
//! kilometres before each station that stands within some 30 km of it (0x5fcdd0; READING), and none is ever taken down by it.
//! While the PCs share the sectors out each has those of the highways its own player came near to, without a portable ID.
//!
//! A sign hangs in a zone: the one X4 finds at its place, and that may be one X4 made for ships; where there is none X4 makes one
//! for the sign. A zone made for ships goes when nothing is in it: with such a sign in it it stays, on the PCs that have the sign
//! alone. MEASURED (ring3slow-0565-loud and -111, three PCs): the zone 80096fc2f9257d0d was told as gone at 3,772, 4,099 and
//! 4,204, and PCs 1 and 3 kept it for a sign without a key that stood in it; the sector opened at 4,286 with one thing more there
//! than on PC 2. And a zone made for the sign is on this PC alone and reaches 50 km: a ship that flies there finds it (READING).
//!
//! So here a sign hangs in the zone of the map next to it (`moves::fixed_zones`), which is on every PC and never goes. It stands
//! where X4 would put it: its place in a zone is worked out from its place in the sector behind this. X4 shows what is in a zone
//! to somebody within 50 km of that zone's edge (docs/native/history/view_points.md), and the station the sign is for stands in
//! such a zone, at most some 35 km from the sign: whoever is near enough to see the sign has it there (READING).
//! Nor does X4's search run: it would keep a zone made for ships a minute longer, on this PC alone (`safe::does_not_keep`).
//! A sector without a zone of the map: X4's own way, `sown_hw_none` counts it, goal 0.
//! Not covered: a sign that hung in such a zone before the session began. It is in the save, so every PC has it.
//!
//! In `PERF_SINCE`, each PC's own: `sown_hw_signs`, signs whose zone was looked for; `sown_hw_ships`, those X4 would have hung in
//! a zone it made for ships, and `sown_hw_made`, those it would have made one for: above 0 the case has come up.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, sector, zone};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, image};

use super::events::count;
use super::safe::FindFn;
use super::wanted::x4s;
use super::{built, moves, share};

/// X4 looks for the zone at a sign's place.
static FINDS: facts::Site =
    facts::Site::new(0x5f_d5c2, &[], None, sector::function::FIND_ZONE_AT.rva, SiteKind::Call, 0);
/// Whether a place in the sector lies in a zone: (the zone, the place). X4's search asks this of each.
type LiesInFn = extern "C" fn(zone: Address, place: usize) -> u8;
/// See `LiesInFn`.
const LIES_IN: u32 = 0x83_b710;

/// See `sown_hw_signs`,
static SIGNS: AtomicU64 = AtomicU64::new(0);
/// `sown_hw_ships`,
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// `sown_hw_made`
static MADE: AtomicU64 = AtomicU64::new(0);
/// and `sown_hw_none`.
static NONE: AtomicU64 = AtomicU64::new(0);

/// What X4 would have done with a sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum X4Would {
    /// Hang it in a zone of the map,
    Map,
    /// in one it made for ships,
    Ships,
    /// or in one it makes for the sign.
    Make,
}

/// From the zones around its place, each made for ships or not. X4 ranks one of the map before one made.
pub(super) fn x4_would(around: impl Iterator<Item = bool>) -> X4Would {
    around.fold(X4Would::Make, |so_far, is_made| match (so_far, is_made) {
        (X4Would::Map, _) | (_, false) => X4Would::Map,
        (_, true) => X4Would::Ships,
    })
}

/// The zones of `sector` around `place`, each made for ships or not.
fn around(sector: Address, place: usize) -> impl Iterator<Item = bool> {
    let is =
        |own: Address, class: u32| own.component().and_then(|own| own.is_class(class as i32)) == Some(true);
    built::children(sector)
        .filter(move |&own| is(own, zone::CLASS_ID as u32) && !is(own, class_id::proposed::HIGHWAY))
        .filter(move |&own| x4s::<LiesInFn>(LIES_IN)(own, place) != 0)
        .map(|own| own.offset(zone::proposed::IS_TEMPORARY).read::<u8>() != Some(0))
}

/// X4 looks for the zone at the place `at` of the sector `space`, to hang a sign of a highway in.
extern "C" fn on_find(space: usize, to: Address, at: usize) -> usize {
    let x4s_own = || sector::function::FIND_ZONE_AT.as_c_fn::<FindFn>()(space, to, at);
    if !super::requested() {
        return x4s_own();
    }
    count(&SIGNS);
    let sector = Address::new(space);
    let place = Address::new(at).load_plain::<[f32; 3]>();
    let zones = moves::fixed_zones(sector);
    let Some(next) =
        moves::nearest(zones.filter_map(|own| Some((own, 0, share::place_in(own, sector)?))), place)
    else {
        count(&NONE);
        return x4s_own();
    };
    match x4_would(around(sector, at)) {
        X4Would::Map => {}
        X4Would::Ships => count(&SHIPS),
        X4Would::Make => count(&MADE),
    }
    to.store_plain::<Address>(next);
    to.value()
}

/// The owner of the call.
const NAME: &CStr = c"sector_owner_road_signs";
/// X4's call,
static SITE: Site = Site::new();
/// and the way to `on_find`, kept for good.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The call is ours.
const OURS: u32 = 1;
/// It could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// The call is ours.
fn install() -> bool {
    if !image::mapped(FINDS.rva) || !image::mapped(LIES_IN) {
        return false;
    }
    SITE.aim_call(&FINDS, NAME, None);
    let near = || Stub::near(&FINDS, Code::of(on_find as FindFn), |code| SITE.reaches(code));
    let Some(stub) = STUB.get().or_else(near) else { return false };
    STUB.set(Some(stub));
    SITE.aim_call(&FINDS, NAME, Some(stub.code()));
    SITE.install()
}

/// At the start of a step, on the frame thread: the call is ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || SITE.restore()
}

/// Signs of highways may keep zones on this PC alone, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    [&SIGNS, &SHIPS, &MADE, &NONE].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_hw_signs", SIGNS.load(Relaxed)).u64("sown_hw_ships", SHIPS.load(Relaxed));
    row.u64("sown_hw_made", MADE.load(Relaxed)).u64("sown_hw_none", NONE.load(Relaxed));
}
