//! THE ZONE AND THE STATION A PLAYER IS IN, as X4's own words for a script have them: `player.zone`, `player.station`.
//! X4 answers those by climbing from the player as they hang on this PC. `hangs` answers the same questions about a thing by
//! what was told, and does not hear of these words: they are none of a thing's properties, X4 has a reader of its own for each.
//! So in a sector with an owner a script every PC runs heard the owner's zone on that PC and another one elsewhere, where X4's
//! own pathing hangs the ship a player flies back into the old zone, turn after turn. MEASURED (recorded game I, 0533, step
//! 5,131): all scripts had heard in 5,061 that player 1's ship is in the zone c0dd8ad, and `player.zone` was c0dd8ad on PC 1 and
//! 3e28a on PC 2. That script only shows a picture there. READING: X4's scripts ask for `player.zone` in 181 places and for
//! `player.station` in 58, and some make ships in what they hear: these would be in two places.
//! So such a script gets what the player's ship was told to hang on, on the owner's PC too, by the way `hangs` goes. A player on
//! foot has been taken to the room they were told in by then (`afoot::on_word`), and from there it is the same way.
//! The words for the ship, the room and the sector need nothing: a crossing is in the same step everywhere, the room is told.
//!
//! `sown_pz_asked`: such words asked for in a sector with an owner, the same on every PC. `sown_pz_other`, each PC's own: those
//! X4 would have answered otherwise here; above 0 on some PC it says that this stands. What was answered is in `sown_hg_sum`,
//! and in the log of a test as `=256e` and `=24d0`.
//! `sown_pz_none`, the same on every PC: scripts that heard of no zone at all, which is what all PCs were told then (a wish of
//! share-audit's: X4 gives that answer itself, but a script that makes something there would make nothing).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::script_property_number::proposed as property;
use x4::data::{class_id, zone};
use x4::{Address, Row, image};

use super::events::count;
use super::hangs::{self, parent_of};
use super::{Decides, decides, local, scans, told};

/// X4's reader of such a word: X4's game, where the answer goes. The latter.
pub(super) type SpaceFn = extern "C" fn(usize, Address) -> Address;

/// Where the one for `player.zone` is,
pub(super) const ZONE: u32 = 0x9f_95f0;
/// and the one for `player.station`.
pub(super) const STATION: u32 = 0x9f_9500;
/// Things between a player and their sector, at most.
const LINKS: usize = 32;

/// See the head: `sown_pz_asked`
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and `sown_pz_other`.
static OTHER: AtomicU64 = AtomicU64::new(0);
/// See the head: `sown_pz_none`.
static NONE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &OTHER, &NONE].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The first thing that `is_one`, from `from` on up; `over` says what each hangs on.
pub(super) fn first_from<T: Copy>(
    from: Option<T>,
    over: impl Fn(T) -> Option<T>,
    is_one: impl Fn(T) -> bool,
) -> Option<T> {
    core::iter::successors(from, |&at| over(at)).take(LINKS).find(|&at| is_one(at))
}

/// What the player X4 has as its own at the moment is in for a script from outside: the first of the class `class` on the way up
/// from what was told, asked for by the property `number`. None: X4's own answer holds.
fn as_told(number: u32, class: u32) -> Option<Address> {
    let player = Some(scans::x4s_player()).filter(|own| !own.is_null() && told::is_outside())?;
    if !super::may_decide() || decides(local::sector_key(player.value())) == Decides::Everyone {
        return None;
    }
    if told::is_common() {
        count(&ASKED);
    }
    let read = hangs::seen(player.value(), number);
    if read == player.value() {
        return None;
    }
    let up = |own: Address| Some(parent_of(own)).filter(|up| !up.is_null());
    let is_one = |own: Address| own.component().and_then(|own| own.is_class(class as i32)) == Some(true);
    let found = first_from(up(Address::new(read)), up, is_one);
    if found.is_none() && class == zone::CLASS_ZONE && told::is_common() {
        count(&NONE);
    }
    Some(found.unwrap_or(Address::NULL))
}

/// X4's reader at `reader` answers for a script; see `as_told`.
fn answer(reader: u32, game: usize, to: Address, number: u32, class: u32) -> Address {
    let read = image::address(reader).as_c_fn::<SpaceFn>().expect("player_spaces: what the player is in");
    let own = read(game, to);
    if let Some(told) = as_told(number, class) {
        OTHER.fetch_add((to.load_plain::<Address>() != told).into(), Relaxed);
        to.store_plain::<Address>(told);
    }
    own
}

/// `player.zone`.
pub(super) extern "C" fn on_zone(game: usize, to: Address) -> Address {
    answer(ZONE, game, to, property::ZONE, zone::CLASS_ZONE)
}

/// `player.station`.
pub(super) extern "C" fn on_station(game: usize, to: Address) -> Address {
    answer(STATION, game, to, hangs::STATION, class_id::proposed::STATION)
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_pz_asked", ASKED.load(Relaxed));
    row.u64("sown_pz_other", OTHER.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_pz_none", NONE.load(Relaxed));
}
