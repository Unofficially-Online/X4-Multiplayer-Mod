//! WHICH MODEL FLIES THE SHIP OF A PLAYER is X4's own choice (0xd8dc60): none while the player flies by hand, a spline or steering
//! while their autopilot is on or they have let go, the highway's in one. It is made of the player's own flags, which every PC
//! has, and of a byte of the ship that says that it is flown by steering, which an order to fly and the end of a start from a dock
//! write, and only the PC that works the ship out has those.
//! A ship is told some steps before it crosses, and by then its player may have switched the autopilot on.
//! MEASURED (docks19-start1 and -own1, 0519): player 1 took off in a sector of their own PC, which gave the ship that byte there
//! alone; in 2,071 the autopilot went on, in 2,072 the ship went into the next sector, told as flown by hand. X4 had chosen
//! steering for it on the one PC and a spline on the other, each kept its own, and in 2,075 the ship was at two places.
//! So the byte goes with the ship's record, and in the step of a crossing every PC asks X4 for its choice, here in the scope of that
//! player. The work is done in session/own_snap (stores_of.h, steers_of.h, which has the rule).
//! The same on every PC: `sown_pm_asked`, ships asked for; `sown_pm_anew`, those where X4 chooses another model than was told,
//! so that they got a new one everywhere; `sown_pm_sum`, a number of all that. `sown_pm_strange`: X4 could not be asked, or said
//! what it never says; the goal is 0. Each PC's own: `sown_pm_made`, models made here; `sown_pm_steered`, ships, those of X4's
//! pilots too, whose byte was the other way round here.
//! A PLAYER WHO IS ABOARD AND NOT AT THE HELM: X4's pilot flies the ship, and nobody asks for a player's choice. It gets the model that
//! was told, as any other ship (session/own_snap/steers_of.h, where the fault is MEASURED). `sown_pm_crew`: ships that got one so, each
//! PC's own, above 0 THE CASE CAME AND THIS STANDS. `X4MP_CREW_MODEL=0`, the same on every PC: they keep their own, as before.
//! THAT IS ASKED OF WHAT STEERS THE SHIP (`who`), and not of whose it is. `level::pilot_of` names the player whose ship it is as long as they
//! are in the game, in the chair or out of it. The first mend took that for the helm and never acted. MEASURED (row 627,
//! pilotfoot605-0595w28c-red, both logs, share-audit): five puts refused, 2,456 to 2,839, `sown_pm_crew` 0, parted in 2,889.
//! THE LOOKS BEFORE A SECTOR OPENS COMPARE THAT BYTE, TOO, of every ship (session/own_snap/sums.h, `own_snap_forced_of`, where the
//! fault is told). A ship that is otherwise in it is put again as the others are, and its record has it. `sown_pm_looked`, each PC's
//! own: ships whose byte was the other way round here when a look had them put. `X4MP_LOOK_STEERED=0`: no look compares it, as
//! before; the same on every PC, for a counter-proof.
//! `X4MP_TEST_STEERED_GAP` (test only, on one PC): in the step a sector is handed over, before the first look, that byte is
//! turned round here, of its laser towers (1) or of every ship in it that X4's own pilots fly (2), as if an order or the end of a
//! launch had come on one PC alone behind the reading of the last turn. `sown_pm_gap`: how many ships that were. It was 0 in
//! lays72-gap, lays72-gap-old (0581sr) and lays75-turn (0582sr), for the switch never reached player 2's PC: it stood in no list of
//! the launcher until 0586 (READING of hostswitches.py, `take`). So those three say nothing of it.
use core::ffi::{CStr, c_void};
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::player_controller;
use x4::{Address, Cell, Row, gate, lockstep, net, registry};

use super::events::count;
use super::{level, lone, pilot};
use crate::players::missions::mission_owners;

/// X4's choice for a player's controller. The facts' name of the entry, after one of its callers: how the ship docks.
type ChoiceFn = extern "C" fn(*mut c_void) -> i32;

/// Said to C: X4's choice is not known.
const UNKNOWN: i32 = -1;
/// The numbers X4 can choose: none, the highway's, a spline, steering.
const CHOICES: [i32; 4] = [0, 2, 5, 6];
/// The random word's domain of `SUM`, "X4LHMODL".
const DOMAIN: u64 = 0x5834_4c48_4d4f_444c;

/// See above: `sown_pm_asked`,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// `sown_pm_anew`,
static ANEW: AtomicU64 = AtomicU64::new(0);
/// `sown_pm_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_pm_strange`,
static STRANGE: AtomicU64 = AtomicU64::new(0);
/// `sown_pm_made`
static MADE: AtomicU64 = AtomicU64::new(0);
/// `sown_pm_steered`
static STEERED: AtomicU64 = AtomicU64::new(0);
/// `sown_pm_crew`
static CREW: AtomicU64 = AtomicU64::new(0);
/// and `sown_pm_looked`.
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// See the head.
const CREW_SWITCH: &CStr = c"X4MP_CREW_MODEL";
/// See `CREW_SWITCH`.
static BY_CREW: AtomicBool = AtomicBool::new(true);

/// See the head.
const SWITCH: &CStr = c"X4MP_LOOK_STEERED";
/// See `SWITCH`.
static LOOKS: AtomicBool = AtomicBool::new(true);
/// See the head.
const TEST: &CStr = c"X4MP_TEST_STEERED_GAP";
/// See `TEST`,
static TESTS: AtomicU64 = AtomicU64::new(0);
/// every ship of X4's pilots,
const ALL: u64 = 2;
/// and `sown_pm_gap`.
static GAP: AtomicU64 = AtomicU64::new(0);
/// Where a ship has that byte (session/own_snap/stores_of.h, `OWN_SNAP_SHIP_STEERED_AT`).
const STEERS: usize = 0xaf9;

/// Another session begins.
pub(super) fn forget() {
    let says = |switch| {
        let mut text = [0; 4];
        if net::environment_variable(switch, &mut text) == 1 { text[0] } else { 0 }
    };
    LOOKS.store(says(SWITCH) != b'0', Relaxed);
    BY_CREW.store(says(CREW_SWITCH) != b'0', Relaxed);
    let whose = match says(TEST) {
        b'1' => 1,
        b'2' => ALL,
        _ => 0,
    };
    TESTS.store(whose, Relaxed);
    let all = [&ASKED, &ANEW, &SUM, &STRANGE, &MADE, &STEERED, &CREW, &LOOKED, &GAP];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// X4 can have said this.
pub(super) fn is_choice(own: i32) -> bool {
    CHOICES.contains(&own)
}

/// Who flies a ship that a player is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flies {
    /// The player in this slot, or their autopilot with them in the chair.
    Player(u32),
    /// X4's own pilot.
    Crew,
    /// Nobody the controls know.
    Nobody,
}

/// See `Flies`. `has_controls`: what steers the ship is a player's controls (`level::hands_of`), and X4 takes those away when they get up (READING).
/// `slot`: who is at its helm, else whose ship it is, wherever they are (`level::pilot_of`), 0: nobody's. So that one alone says nothing.
pub(super) const fn who(has_controls: bool, slot: u32) -> Flies {
    match (has_controls, slot) {
        (false, _) => Flies::Crew,
        (true, 0) => Flies::Nobody,
        (true, slot) => Flies::Player(slot),
    }
}

/// See `Flies`, of the live `ship`.
pub(super) fn flown(ship: Address) -> Flies {
    who(level::hands_of(ship).is_some(), level::pilot_of(ship))
}

/// Every PC in the step in which the ship at `object` with the key `key` crosses, or is put as it was told: the number of the
/// model X4 gives it now. `told`: the one it had when it was told. `UNKNOWN`: no player is at its helm, or X4 cannot be asked.
fn chosen(object: usize, key: u64, told: i32) -> i32 {
    let ship = Address::new(object);
    let hands = level::hands_of(ship);
    let Flies::Player(player) = who(hands.is_some(), level::pilot_of(ship)) else { return UNKNOWN };
    let Some(hands) = hands.map(|hands| hands.as_c().cast::<c_void>()) else { return UNKNOWN };
    let ask = || vtable_entry_of_live::<ChoiceFn>(hands, player_controller::slot::DOCK_MODE)(hands);
    let Some(own) = mission_owners::as_player(player, ask).filter(|&own| is_choice(own)) else {
        count(&STRANGE);
        return UNKNOWN;
    };
    count(&ASKED);
    ANEW.fetch_add((own != told).into(), Relaxed);
    let what = [key, player.into(), told as u64, own as u64];
    SUM.store(
        lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), what[0], what[1], what[2], what[3]),
        Relaxed,
    );
    own
}

/// X4's pilot flies the ship at `object`, which a player is in and whose model is another one than was told: it gets the told one.
fn by_crew(object: usize) -> bool {
    let is_one = BY_CREW.load(Relaxed) && flown(Address::new(object)) == Flies::Crew;
    CREW.fetch_add(is_one.into(), Relaxed);
    is_one
}

/// What one state found otherwise here.
fn put(made: u64, steered: u64) {
    MADE.fetch_add(made, Relaxed);
    STEERED.fetch_add(steered, Relaxed);
}

/// So many ships had their byte the other way round here so far, for `looked`.
pub(super) fn steered() -> u64 {
    STEERED.load(Relaxed)
}

/// The ships of a look were put, with so many `before`.
pub(super) fn looked(before: u64) {
    LOOKED.fetch_add(steered().saturating_sub(before), Relaxed);
}

/// Every PC in the step in which the sector with these `objects` (their runtime IDs) is handed over; see `TEST`.
pub(super) fn handed(objects: &[Cell<u64>]) {
    let whose = TESTS.load(Relaxed);
    if whose == 0 {
        return;
    }
    let is_flown = |own: Address| pilot::is_ship(own) && level::pilot_of(own) == 0;
    let is_meant = |own: Address| if whose == ALL { is_flown(own) } else { lone::is_tower(own) };
    let things = objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    for steers in things.filter(|&own| is_meant(own)).map(|own| own.offset(STEERS)) {
        steers.store_plain(u8::from(steers.load_plain::<u8>() == 0));
        count(&GAP);
    }
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_pm_looked", LOOKED.load(Relaxed)).u64("sown_pm_gap", GAP.load(Relaxed));
}

/// The part of the `PERF_HANDS` row.
pub(super) fn player_fields(row: &mut Row<'_>) {
    row.u64("sown_pm_asked", ASKED.load(Relaxed));
    row.u64("sown_pm_anew", ANEW.load(Relaxed));
    row.hex_u64("sown_pm_sum", SUM.load(Relaxed));
    row.u64("sown_pm_strange", STRANGE.load(Relaxed));
    row.u64("sown_pm_made", MADE.load(Relaxed));
    row.u64("sown_pm_steered", STEERED.load(Relaxed)).u64("sown_pm_crew", CREW.load(Relaxed));
}

/// For session/own_snap/steers_of.h, drives_of.h and sums.h.
mod to_c {
    x4::c_api_function! {
        [] x4sown hands_model(object: usize, key: u64, told: i32) -> i32 = super::chosen(object, key, told)
    }
    x4::c_api_function! { [] x4sown hands_none(object: usize) -> i32 = i32::from(super::by_crew(object)) }
    x4::c_api_function! { [] x4sown hands_put(models: u64, steered: u64) = super::put(models, steered) }
    x4::c_api_function! { [] x4sown hands_look() -> i32 = i32::from(super::LOOKS.load(super::Relaxed)) }
}
