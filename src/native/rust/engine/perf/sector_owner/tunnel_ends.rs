//! A SHIP X4 MADE FOR A HIGHWAY'S TUNNEL ENDS IN THE STEP X4 WANTS IT TO (row 511), where no other PC has it.
//! X4 fills the tunnel around its rider with small ships of its own, and takes each away again by itself: when it is more than
//! 10,050 m from the rider and going, and at the end of some highways (READING, 0x5ef820). In that call it also gives the ship's
//! place free, and makes the next ship for it. In a sector with an owner only the owner's PC has these ships, but their ends went by
//! a record as any other (`leave::hold_death`): the ship flew on until that was done, beside the one that had its place by then.
//! MEASURED (a player's log of 31 Dec, kit 0595, their PC the owner): in the sectors they rode through, the ends told by record rose
//! about one for one with the ships X4 was asked for (168 and 156, 172 and 172, 153 and 152 in 240 steps), and where every PC worked
//! the sector out they did not (2 and 125). At five rows the ends told were 65 to 110 ahead of the ends done.
//! At the end of a highway such a ship also asked for the next sector, was held at the border (`over_border`), for nobody had been
//! told of it, and X4 wrote that it was stuck. That its end was told already by then is INFERENCE: `sown_te_held_over` counts it.
//!
//! So the owner's PC notes each ship X4 makes for a tunnel while the work is its own and no other player is in that sector
//! (`is_ours`, `made`). Only a PC that shows a tunnel makes ships for it, so no other PC makes one like it in that step. When X4
//! takes a noted ship away it does so at once, if all of this holds (`why_not`): it is in the highway it was made for, no player has
//! it, neither a crossing nor an end of it is kept or told, and no other PC may have it from a turn or a record. Its record as a new
//! ship (`newborn`) counts as that from the moment it is told until some PC says that it has none. In every other case the end goes
//! by a record, as before. X4 makes and ends as many as it wants, and the rule at the borders is what it was.
//! NO MISSION SCRIPT HEARS OF IT (`is_its_end`), for the scripts run on every PC and the end is on this one alone: neither of the
//! ship's, nor of that of its pilot. `sown_te_unheard`: how often one was to. By the record only the owner's could hear it (READING).
//!
//! In `PERF_NEXT`, EACH PC'S OWN, for only the rider's PC has these ships. `sown_te_made`: ships noted. `sown_te_at_once`: ended at
//! once; above 0 says that this stands. Ends X4 wanted that went by a record all the same: `sown_te_moved`, the ship was not in its
//! highway any more; `sown_te_players`, it was a player's; `sown_te_on_way`, a crossing or an end was kept or told; `sown_te_told`,
//! another PC may have it. `sown_te_not_noted`: the same of tunnel ships nobody had noted, those all PCs have among them.
//! `sown_te_most`: so many noted ships waited for such a record at one time. `sown_te_held`: asks of noted ships that were held at a
//! border, and `sown_te_held_over`, those of a ship whose end was told already. `sown_te_near`: of all ends put off and asks held,
//! those within 5 km of a ship with a player in it. `sown_te_full`: notes that took the place of the oldest one, whose ship ends by a
//! record then. `sown_te_last` names the last ends put off and asks held: `step:ship:why:made in step:metres to the nearest ship with
//! a player` (ffffffff: none there), all but the first in hexadecimal; why is 1 moved, 2 a player's, 3 on its way, 4 told, 5 held at
//! a border, 6 held there though its end was told. `X4MP_TUNNEL_ENDS=0`: none is noted, so each end goes by a record as before, for
//! the red twin of a test; the same on every PC.
//! Not covered: a ship X4 lets out at the end of a highway flies on with an order that names the player's sector, which is player
//! 1's (READING); and ships that stay in a highway whose scene is gone.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, script_event_handler, script_event_record};
use x4::math::sqrtf;
use x4::{Address, Cell, Row, gate, net, registry};

use super::events::{self, count};
use super::lasts::Lasts;
use super::{Decides, craft, decides, equal, laid_out, leave, local, pilot, script_ends, share, turns};
use crate::determinism::attention::view_points;

/// 0: no ship is noted.
const SWITCH: &CStr = c"X4MP_TUNNEL_ENDS";
/// Ships noted at one time. A local highway has places for some dozen, and a ship stayed in one for 1,300 steps at most in that log.
const ROOM: usize = 512;
/// More ships than X4 ends in one step.
const GONE_ROOM: usize = 256;
/// So near to a player's ship one is counted in `NEAR`, in metres.
const BESIDE: u64 = 5_000;
/// Nobody is in that sector.
const NOBODY: u64 = u32::MAX as u64;

/// Why the end of a noted ship goes by a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// It is not in the highway it was made for.
    Moved = 1,
    /// A player has it.
    Players,
    /// A crossing or an end of it is kept or told.
    OnItsWay,
    /// Another PC may have it.
    Told,
}

/// In `LAST`: an ask held at a border, and one of a ship whose end was told already.
const HELD: [u64; 2] = [5, 6];

/// A ship X4 made for a tunnel, on this PC alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Made {
    /// Its runtime ID; 0: this place is free.
    pub(super) ship: u64,
    /// The highway's.
    pub(super) road: u64,
    /// The step it was made in.
    pub(super) since: u64,
    /// Its record as a new ship is out, and no PC has said that it has none like it.
    pub(super) is_told: bool,
    /// X4 wanted its end, and that goes by a record.
    pub(super) is_over: bool,
}

impl Made {
    /// A free place.
    const NONE: Self = Self { ship: 0, road: 0, since: 0, is_told: false, is_over: false };

    /// The ship `ship`, made for the tunnel of `road` in step `since`.
    pub(super) const fn new(ship: u64, road: u64, since: u64) -> Self {
        Self { ship, road, since, ..Self::NONE }
    }
}

/// At most `N` such ships.
pub(super) struct All<const N: usize>([Cell<Made>; N]);

impl<const N: usize> All<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(Made::NONE) }; N])
    }

    /// Another session begins.
    pub(super) fn clear(&self) {
        self.0.iter().for_each(|own| own.set(Made::NONE));
    }

    /// One more. False: it took the place of the oldest.
    pub(super) fn add(&self, made: Made) -> bool {
        let free = self.0.iter().find(|own| own.get().ship == 0);
        if let Some(own) = free.or_else(|| self.0.iter().min_by_key(|own| own.get().since)) {
            own.set(made);
        }
        free.is_some()
    }

    /// Where the ship with the runtime ID `ship` is noted.
    pub(super) fn of(&self, ship: u64) -> Option<&Cell<Made>> {
        self.0.iter().find(|own| ship != 0 && own.get().ship == ship)
    }

    /// The ship `ship` is told as a new one now (`is_told`), or a PC has said that it has none like it.
    pub(super) fn tells(&self, ship: u64, is_told: bool) {
        if let Some(own) = self.of(ship) {
            own.set(Made { is_told, ..own.get() });
        }
    }

    /// How many wait for the record of their end and are there still (`is_there`, by runtime ID). The others are forgotten.
    pub(super) fn waiting(&self, is_there: impl Fn(u64) -> bool) -> u64 {
        let mut many = 0;
        for own in self.0.iter().filter(|own| own.get().is_over) {
            if is_there(own.get().ship) {
                many += 1;
            } else {
                own.set(Made::NONE);
            }
        }
        many
    }
}

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// Those of this session. On the frame thread alone.
static MADE: All<ROOM> = All::new();
/// The last ones that ended at once, by runtime ID: X4 takes them out a little later.
static GONE: [Cell<u64>; GONE_ROOM] = [const { Cell::new(0) }; GONE_ROOM];
/// Ships noted,
static NOTED: AtomicU64 = AtomicU64::new(0);
/// those of them X4 ended at once: the next place in `GONE`, too,
static AT_ONCE: AtomicU64 = AtomicU64::new(0);
/// and those whose end went by a record, by `Why`.
static BY_RECORD: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// The same of tunnel ships that were not noted.
static NOT_NOTED: AtomicU64 = AtomicU64::new(0);
/// The most noted ships that waited for such a record at one time.
static MOST: AtomicU64 = AtomicU64::new(0);
/// Asks of noted ships that were held at a border,
static AT_BORDER: AtomicU64 = AtomicU64::new(0);
/// and those of them whose end was told already.
static AT_BORDER_OVER: AtomicU64 = AtomicU64::new(0);
/// Ends put off and asks held near a player's ship.
static NEAR: AtomicU64 = AtomicU64::new(0);
/// Times a mission script was to hear of an end that came at once.
static UNHEARD: AtomicU64 = AtomicU64::new(0);
/// Notes that took the place of the oldest one.
static FULL: AtomicU64 = AtomicU64::new(0);
/// The last ends put off and asks held: the step, the ship, why, the step it was made in, how far from a player.
static LAST: Lasts<5, 4> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    MADE.clear();
    GONE.iter().for_each(|own| own.set(0));
    let all = [&NOTED, &AT_ONCE, &NOT_NOTED, &MOST, &AT_BORDER, &AT_BORDER_OVER, &NEAR, &UNHEARD, &FULL];
    all.into_iter().chain(&BY_RECORD).for_each(|own| own.store(0, Relaxed));
    LAST.clear();
    let mut text = [0u8; 4];
    IS_ON.store(net::environment_variable(SWITCH, &mut text) == 0 || text[0] != b'0', Relaxed);
}

/// The runtime ID of the thing at `own`; 0: it can not be read, as with one that has just ended (`is_its_end`).
pub(super) fn runtime_of(own: Address) -> u64 {
    own.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)
}

/// X4 is about to make a ship for the tunnel of the live `highway` (highway_players/tunnel_fills). True: this PC alone will have it,
/// for it works the sector there out, and no other player is in it.
pub(crate) fn is_ours(highway: Address) -> bool {
    if !IS_ON.load(Relaxed) || !super::requested() || !gate::on_frame_thread() || !local::is_own_now() {
        return false;
    }
    let sector = local::sector_key(highway.value());
    decides(sector) == Decides::Here && !view_points::other_player_in(sector, view_points::local_slot_now())
}

/// X4 has made the live `ship` for the tunnel of the live `highway`, for which `is_ours` was true.
pub(crate) fn made(highway: Address, ship: Address) {
    let (runtime, road) = (runtime_of(ship), runtime_of(highway));
    if runtime == 0 || road == 0 || !leave::only_here(runtime) {
        return;
    }
    count(&NOTED);
    if !MADE.add(Made::new(runtime, road, gate::tick())) {
        count(&FULL);
    }
}

/// This PC tells the ship with the runtime ID `ship` as a new one now (`newborn`).
pub(super) fn told(ship: u64) {
    MADE.tells(ship, true);
}

/// Some PC has none like the ship with the runtime ID `ship`, 0: nor has this one.
pub(super) fn lacked(ship: u64) {
    MADE.tells(ship, false);
}

/// The ship with the runtime ID `ship` has just ended at once: nobody is to hear of it any more.
pub(super) fn has_gone(ship: u64) -> bool {
    ship != 0 && GONE.iter().any(|own| own.get() == ship)
}

/// The mission script `script` is to hear of the end of a ship that ended at once, or of who was in it: it must not, for that is on
/// this PC alone.
pub(super) fn is_its_end(script: Address) -> bool {
    let keyword = script.offset(script_event_handler::EVENT_ID).read::<u32>();
    let went_along =
        |(_, victim): (u64, Address)| script_ends::above(victim).any(|own| has_gone(runtime_of(own)));
    let is_so = keyword == Some(script_event_record::proposed::DESTROYED)
        && (events::thing(script).is_some_and(has_gone) || events::about(script).is_some_and(went_along));
    UNHEARD.fetch_add(is_so.into(), Relaxed);
    is_so
}

/// Why the end of a noted ship goes by a record; None: it ends at once. `is_there`: it is in the highway it was made for;
/// `is_players`: a player has it; `is_on_its_way`: a crossing or an end of it is kept or told; `others_may`: another PC may have it.
pub(super) fn why_not(
    is_there: bool,
    is_players: impl FnOnce() -> bool,
    is_on_its_way: impl FnOnce() -> bool,
    others_may: impl FnOnce() -> bool,
) -> Option<Why> {
    if !is_there {
        Some(Why::Moved)
    } else if is_players() {
        Some(Why::Players)
    } else if is_on_its_way() {
        Some(Why::OnItsWay)
    } else if others_may() {
        Some(Why::Told)
    } else {
        None
    }
}

/// X4 takes the live thing at `ship`, whose key is `key`, away now and by itself, in the sector `sector`, which is this PC's. True:
/// it ends at once, by X4's own hand, for it was made for a tunnel and no other PC has it. False: by a record, as any other. So does
/// the wreck of such a ship, which has its number: its end is the owner's to tell (`wreck_ends`).
pub(super) fn goes_at_once(ship: Address, key: u64, sector: u64) -> bool {
    let runtime = runtime_of(ship);
    let Some(own) = MADE.of(runtime).filter(|_| pilot::is_ship(ship)) else {
        NOT_NOTED.fetch_add((pilot::is_ship(ship) && craft::is_tunnels(ship)).into(), Relaxed);
        return false;
    };
    let made = own.get();
    let why = why_not(
        laid_out::highway_of(ship).map(runtime_of) == Some(made.road),
        || craft::is_a_players(ship),
        || leave::is_on_its_way(key),
        || made.is_told || turns::others_have(sector, key),
    );
    let Some(why) = why else {
        own.set(Made::NONE);
        GONE[AT_ONCE.fetch_add(1, Relaxed) as usize % GONE_ROOM].set(runtime);
        return true;
    };
    own.set(Made { is_over: true, ..made });
    count(&BY_RECORD[why as usize - 1]);
    let is_there =
        |ship: u64| registry::find(ship).map(Address::of).is_some_and(|own| !registry::is_dead(own));
    MOST.fetch_max(MADE.waiting(is_there), Relaxed);
    note(ship, key, why as u64, made.since);
    false
}

/// The live `ship`, whose key is `key`, asks for another sector and is held at the border (`over_border`).
pub(super) fn held(ship: Address, key: u64) {
    let Some(made) = MADE.of(runtime_of(ship)).map(Cell::get) else { return };
    count(&AT_BORDER);
    AT_BORDER_OVER.fetch_add(made.is_over.into(), Relaxed);
    note(ship, key, HELD[usize::from(made.is_over)], made.since);
}

/// The live `ship` with the key `key`, made in step `since`, stays for now: `why`, as in `sown_te_last`.
fn note(ship: Address, key: u64, why: u64, since: u64) {
    let metres = metres(ship);
    NEAR.fetch_add((metres < BESIDE).into(), Relaxed);
    LAST.add([gate::tick(), key, why, since, metres]);
}

/// From the live `ship` to the nearest ship with a player in it in that sector, in metres; `NOBODY`: there is none.
fn metres(ship: Address) -> u64 {
    let Some(sector) = local::sector_of(ship.value()) else { return NOBODY };
    let Some(here) = share::place_in(ship, sector) else { return NOBODY };
    let theirs = equal::with_players().filter(|own| local::sector_of(own.value()) == Some(sector));
    let squares = theirs.filter_map(|own| share::place_in(own, sector)).map(|at| share::distance(here, at));
    squares.min_by(f64::total_cmp).map_or(NOBODY, |square| sqrtf(square as f32) as u64)
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    let [moved, players, on_way, told] = &BY_RECORD;
    for (name, value) in [
        ("sown_te_made", &NOTED),
        ("sown_te_at_once", &AT_ONCE),
        ("sown_te_moved", moved),
        ("sown_te_players", players),
        ("sown_te_on_way", on_way),
        ("sown_te_told", told),
        ("sown_te_not_noted", &NOT_NOTED),
        ("sown_te_most", &MOST),
        ("sown_te_held", &AT_BORDER),
        ("sown_te_held_over", &AT_BORDER_OVER),
        ("sown_te_near", &NEAR),
        ("sown_te_unheard", &UNHEARD),
        ("sown_te_full", &FULL),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    LAST.field(row, "sown_te_last");
}
