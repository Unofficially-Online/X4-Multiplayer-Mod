//! WHICH STATIONS A COMPANY KNOWS THE PRICES OF (row 544). A trader's search passes over a station whose offers its player does not
//! know, and says no more than that there is no matching offer. X4 lets a player know them in two ways (READING, 0x726670): a radar
//! has the station in sight now, or the player remembers it. X4 notes that for five hours of the game (`subscriptiondurations`) in
//! the moment the station leaves the radar's sight (0x3f6870 and 0x7f9480), when a trade with it is done (0x705aa0), and when the
//! player's own ship docks there (0x704c60).
//! THE FIRST OF THESE THREE X4 NOTES FOR ITS ONE PLAYER: the player of the universe, which is player 1 outside every scope. So the
//! companies of players 2 to 8 forgot a station as soon as no radar had it in sight. MEASURED (a game of players on 0.29.9.3): the
//! company of player 1 remembered 2,714 stations, that of player 2 none for 49,000 steps (`known=` in COMPANY_ACCOUNTS). Six of
//! its traders were to buy the same ware at one station again and again, which had 848,000 of it below their price: 1,112 times
//! such an order failed, and all six bought within 171 steps when a ship of the company had come near. Who was to go on without
//! being watched, a trader with repeated orders above all, stood.
//!
//! So every company from 2 on remembers what its own radars had in sight, for as long as X4 has it for its player. Company vision
//! knows which radar of whose saw what, and when (`faction_present::out_of_sight`): a station or a build storage that has left the
//! sight of a company's radars is noted by X4's own memory in the scope of each player of that company, and of no other. Not by
//! 0x726bb0, which X4 calls: that also makes the station and each of its parts known to X4's player faction, player 1's company in
//! every scope (READING, share-audit). The memory alone is what a trader is asked for, and nobody learns anything by it. A station
//! that is in sight needs no memory. Once a second is enough, for sight itself is as old as three.
//! ALIKE ON EVERY PC. Without sharing all radars say the same on every PC, and each notes it in the same step. Where sectors have
//! owners they do not, for a ship flies right on its owner's PC alone: so that PC tells it by a record (`scans`), and in a sector all
//! PCs work out the one of the first player who is there. In the record's step every PC notes it: whoever works out a trader of that
//! company, wherever it is, has the same memory.
//! BEHIND A LOAD X4 has player 1's memory back from the save. Players 2 to 8 get new player objects there, and with them an empty
//! one. MEASURED (far180-0585, a Resync): company 2 remembered 6 stations before it and none behind it, company 1 2,809 and 2,809.
//! So every save notes each player's list beside it, as it does the blueprints (the probe's SAVE_SLOT_PRICES rows,
//! `known_sum::list`), and the session that loads it hands it back to them, on every PC in the same step (`give_back`). A player
//! who joins a running world gets all lists with the join's package.
//! A SAVE FROM BEFORE HAS NO SUCH LIST. Then the company remembers every station it knows, once, for X4's five hours from then on.
//! X4 itself knows a station for ever and its prices for five hours from the last sight; when that was nobody noted. So this gives
//! somewhat more than X4 would have left, once, and traders with repeated orders go on from there.
//! `X4MP_COMPANY_REMEMBERS=0`, the host's: as before. In the row COMPANY_VISION: `remembers`, 1: this is on; `remembered`, stations
//! noted for a player, and `remembered_sum`, made of them: the same on every PC, above 0 this was needed and stands. Each PC's own:
//! `remembered_told`, what it told; goal 0: `remembered_lost`, no room, no scope, or no such station here.
//! `remembered_back`, stations handed back behind a load: the same on every PC.
//! Not covered: ships, which X4 remembers, too, but which have nothing to sell to a trader; a station that one of the company's
//! satellites still had in sight when a PC joined and that leaves it in the same three seconds.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, game_parameters};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, registry};

use super::events::count;
use super::known::Finds;
use super::wanted::x4s;
use super::{Decides, built, decides, is_shared, known, leave, local, pilot, records, scans, travel, turns};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::players::factions::{company_accounts, faction_present};
use crate::players::slots::pilot_slots;

/// The switch.
const SWITCH: &CStr = c"X4MP_COMPANY_REMEMBERS";
/// In a player: the memory of stations, an object of X4's.
const MEMORY: usize = 0x7410;
/// Its function in the first slot behind its end: the station with this runtime ID is remembered for so many seconds from now on,
/// or for longer if it was already. It puts the universe's player down as who hears of the station's end, so it runs in the scope
/// of the player whose memory it is.
pub(super) const REMEMBER: u32 = 0x72_5510;
/// See `REMEMBER`. 0: nothing came of it.
pub(super) type RememberFn = extern "C" fn(Address, u64, f64) -> u64;
/// In X4's settings: for how many seconds, when a station leaves the radar's sight.
const SECONDS: usize = 0x5178;
/// Looked for every so many steps.
const EVERY: u64 = 20;
/// Stations of all companies in one look, at most: more than a world has.
const ROOM: usize = 4096;
/// Records that must have room left for others.
const SPARE: usize = 256;
/// Told in one step, at most.
const EACH: usize = 4;
/// X4's time limit for what is remembered for ever.
const FOR_EVER: f64 = -1.0;
/// The domain of `SUM`, "X4LPRICE".
const DOMAIN: u64 = 0x5834_4c50_5249_4345;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// What a look found: the key, the runtime ID and the company.
static FOUND: Cell<[(u64, u64, u32); ROOM]> = Cell::new([(0, 0, 0); ROOM]);
/// What `give_back` wrote: the station's runtime ID and the second's bits.
static GIVEN: Cell<[(u64, u64); ROOM]> = Cell::new([(0, 0); ROOM]);
/// What this PC has to tell: the station's runtime ID and the company.
static TO_TELL: Finds<ROOM> = Finds::new();
/// Stations noted for a player,
static NOTED: AtomicU64 = AtomicU64::new(0);
/// handed back behind a load,
static BACK: AtomicU64 = AtomicU64::new(0);
/// and made of them: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// What this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and what was lost.
static LOST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    IS_ON.store(turns::number(SWITCH) != Some(0), Relaxed);
    while TO_TELL.take().is_some() {}
    [&NOTED, &BACK, &SUM, &TOLD, &LOST].iter().for_each(|own| own.store(0, Relaxed));
}

/// Who says that a station has left a company's sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Says {
    /// Every PC notes it now.
    All,
    /// This PC tells it.
    This,
    /// Another one does.
    Another,
}

/// See `Says`: sectors have owners (`is_shared`), `who` works out the station's place, players are in the slots `there` (bit slot
/// - 1), and this PC's is `own`.
pub(super) const fn says(is_shared: bool, who: Decides, there: u32, own: u32) -> Says {
    match who {
        _ if !is_shared => Says::All,
        Decides::Here => Says::This,
        Decides::Everyone if there.trailing_zeros() + 1 == own => Says::This,
        _ => Says::Another,
    }
}

/// The live station or build storage with the runtime ID `runtime`.
fn station(runtime: u64) -> Option<Address> {
    let own = registry::find(runtime)?;
    let is_container = own.is_class(class_id::proposed::CONTAINER as i32) == Some(true);
    let own = Address::of(own);
    let is_there = own.offset(component::IN_UNIVERSE.offset).load_plain::<u8>() != 0;
    (is_container && is_there && !pilot::is_ship(own)).then_some(own)
}

/// For how long X4 lets its player remember one. None: its settings are not what we know.
fn seconds() -> Option<f64> {
    let settings = image::load_global(&game_parameters::global::INSTANCE);
    let seconds = (!settings.is_null()).then(|| settings.offset(SECONDS).load_plain::<f64>())?;
    is_a_time(seconds).then_some(seconds)
}

/// The player at `player`, in its own scope, remembers the station with the runtime ID `runtime`. False: X4 has another function
/// there than the one we know.
fn remember(player: Address, runtime: u64, seconds: f64) -> bool {
    let memory = player.offset(MEMORY);
    let functions = memory.load_plain::<Address>();
    let of_x4 = if functions.is_null() { functions } else { functions.offset(8).load_plain::<Address>() };
    let is_known = of_x4 == image::address(REMEMBER);
    if is_known {
        x4s::<RememberFn>(REMEMBER)(memory, runtime, seconds);
    }
    is_known
}

/// X4 may be set to remember for a second or a hundred hours.
pub(super) fn is_a_time(seconds: f64) -> bool {
    (1.0..=360_000.0).contains(&seconds)
}

/// Every PC at the start of every step with players in their slots, on the frame thread, no scope open: where each player's memories
/// are looked through (`player_timer::memory_pass`). Not where a step begins on X4's main thread (`perf::step_begin`): no player's
/// scope opens there. MEASURED (loop544-0595w9): the two stations that left the sight before the sectors had owners were lost so,
/// on both PCs (`remembered_lost` 2), and without sharing it would have been every one.
pub(crate) fn pass(tick: u64) {
    if !tick.is_multiple_of(EVERY) || !IS_ON.load(Relaxed) || gate::boot_phase() != 3 {
        return;
    }
    FOUND.with_mut(look);
}

/// See `pass`.
fn look(found: &mut [(u64, u64, u32)]) {
    let mut many = 0;
    faction_present::out_of_sight(|runtime, company| {
        if station(runtime).is_none() {
            return;
        }
        let Some(free) = found.get_mut(many) else { return count(&LOST) };
        *free = (leave::key_by_all(runtime).unwrap_or(0), runtime, company);
        many += 1;
    });
    if many == 0 {
        return;
    }
    // The table of what is seen has an order of its own on each PC.
    found[..many].sort_unstable();
    let (there, own) = (travel::there(), view_points::local_slot_now());
    for &(key, runtime, company) in &found[..many] {
        let Some(at) = station(runtime) else { continue };
        let who = if is_shared() { decides(local::sector_key(at.value())) } else { Decides::Everyone };
        match says(is_shared(), who, there, own) {
            Says::All => note(at, key, company),
            Says::This if TO_TELL.add(runtime, company.into()) => {}
            Says::This => count(&LOST),
            Says::Another => {}
        }
    }
}

/// This PC, after a step: what it has to tell goes, a few at a time.
pub(super) fn say() {
    for _ in 0..EACH {
        if records::free() <= SPARE {
            return;
        }
        let Some((runtime, company)) = TO_TELL.take() else { return };
        let Some(key) = leave::key_told(runtime) else {
            count(&LOST);
            continue;
        };
        count(if scans::tells_sight(key, company as u32) { &TOLD } else { &LOST });
    }
}

/// Every PC in the record's step: the station with the key `key` has left the sight of the `company`.
pub(super) fn go(key: u64, company: u32) {
    match leave::here(key) {
        Some(at) => note(at, key, company),
        None => count(&LOST),
    }
}

/// Every PC in the same step: each player of the `company` remembers the live station `at`, which all know by `key`.
fn note(at: Address, key: u64, company: u32) {
    let (Some(seconds), runtime) = (seconds(), at.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
    else {
        return count(&LOST);
    };
    let of = |slot: u32| faction_present::slot_faction(slot).value();
    for slot in (2..=PLAYERS_MAX as u32).filter(|&slot| of(slot) != 0 && of(slot) == of(company)) {
        let player = pilot_slots::slot_player(slot);
        if player.is_null() {
            continue;
        }
        if !pilot_slots::scope_enter(slot) {
            count(&LOST);
            continue;
        }
        let note = || {
            if !remember(player, runtime, seconds) {
                count(&LOST);
            }
        };
        guard::finally(note, || {
            if !pilot_slots::scope_leave(slot) {
                count(&LOST);
            }
        });
        count(&NOTED);
        SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, slot.into(), 0, 0), Relaxed);
    }
}

/// An entry of a player's list, "station:until" in hex: the station's key and the second by its bits.
pub(super) fn entry(text: &[u8]) -> Option<(u64, f64)> {
    let mut parts = text.splitn(2, |&letter| letter == b':').map(hex);
    Some((parts.next()??, f64::from_bits(parts.next()??)))
}

/// The number that `digits` say in hex.
fn hex(digits: &[u8]) -> Option<u64> {
    let digits = core::str::from_utf8(digits).ok().filter(|digits| digits.len() <= 16)?;
    u64::from_str_radix(digits, 16).ok()
}

/// For how many seconds from `now` on what ends at `until` is remembered. None: not any longer.
pub(super) fn rest(until: f64, now: f64) -> Option<f64> {
    if until <= FOR_EVER {
        return Some(FOR_EVER);
    }
    Some(until - now).filter(|&rest| rest > 0.0 && is_a_time(rest.max(1.0)))
}

/// Every PC in the same step behind a load, in the scope of the player in `slot`: that player remembers again what stands in
/// `list` (`known_sum::list`); None: there is no list, and it is every station the company knows. How many; None: refused.
pub(crate) fn give_back(slot: u32, list: Option<&[u8]>) -> Option<u32> {
    if !IS_ON.load(Relaxed) {
        return Some(0); // as before: no fault, so nothing loud
    }
    let player = pilot_slots::slot_player(slot);
    let (now, seconds) = (built::now()?, seconds()?);
    if player.is_null() || scans::x4s_player() != player {
        return None;
    }
    let (mut many, mut sum) = (0, 0u64);
    let mut give = |at: Address, seconds: f64| {
        let runtime = at.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        if !remember(player, runtime, seconds) {
            return count(&LOST);
        }
        // In whatever order they come.
        let key = leave::key_by_all(runtime).unwrap_or(0);
        sum = sum.wrapping_add(lockstep::seed(DOMAIN, 0, key, slot.into(), seconds.to_bits(), 0));
        many += 1;
    };
    if let Some(list) = list {
        GIVEN.with_mut(|given| {
            let mut many = 0;
            for (key, until) in list.split(|&letter| letter == b' ').filter_map(entry) {
                // One that has gone since X4 would have let go of as well.
                let Some((at, rest)) = leave::here(key).zip(rest(until, now)) else { continue };
                give(at, rest);
                if let Some(free) = given.get_mut(many) {
                    *free = (at.offset(component::RUNTIME_ID.offset).load_plain::<u64>(), until.to_bits());
                    many += 1;
                }
            }
            given[..many].sort_unstable();
            company_accounts::end_as_given(player, &given[..many]);
        });
    } else {
        let company = faction_present::slot_faction(slot);
        company_accounts::each_station(|at| {
            if !company.is_null() && known::knows(at, company) {
                give(at, seconds);
            }
        });
    }
    BACK.fetch_add(many.into(), Relaxed);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), sum, slot.into(), 1, 0), Relaxed);
    Some(many)
}

/// The part of the COMPANY_VISION row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("remembers", IS_ON.load(Relaxed).into());
    row.u64("remembered", NOTED.load(Relaxed)).hex_u64("remembered_sum", SUM.load(Relaxed));
    row.u64("remembered_back", BACK.load(Relaxed));
    row.u64("remembered_told", TOLD.load(Relaxed)).u64("remembered_lost", LOST.load(Relaxed));
}
