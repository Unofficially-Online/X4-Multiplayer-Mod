//! WHETHER X4 HAS A SHIP AWAKE GOES WITH THE SHIP. X4 flies a ship near a player in full and one far from all of them in a
//! simple way, and keeps in a byte of the ship which it is. A ship is told some steps before it crosses, and that byte was the
//! only thing of it that stayed as it was here: so a ship that woke at its owner in between woke once more on the other PCs
//! alone, as it came into its new zone, and got another flight model there. The work is done in session/own_snap/awake_of.h
//! and steers_of.h, which have the measurements; here is what they say of it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, lockstep};

/// Ships on their autopilot that crossed or were put once more, on every PC the same;
static ASKED: AtomicU64 = AtomicU64::new(0);
/// of these, those that were awake here and told asleep, or the other way round: this PC's own number, and what the fault was
/// made of.
static PUT: AtomicU64 = AtomicU64::new(0);
/// Those that still were behind it: 0.
static APART: AtomicU64 = AtomicU64::new(0);
/// A number for what was told and the steps, on every PC the same.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Flight models of a highway made as told: each PC's own number.
static HIGHWAYS: AtomicU64 = AtomicU64::new(0);
/// Models that were told at a crossing, are of another kind here and could not be made: 0.
static UNMADE: AtomicU64 = AtomicU64::new(0);
/// The same of ships players are in, which keep theirs: each PC's own number.
static PLAYERS: AtomicU64 = AtomicU64::new(0);
/// What a ship on its autopilot does was made or ended as told (session/own_snap/does_of.h): each PC's own number.
static DOES: AtomicU64 = AtomicU64::new(0);
/// Ships that do something else than was told all the same: 0.
static DOES_ELSE: AtomicU64 = AtomicU64::new(0);
/// Ways into a dock or out of it whose state was told and not taken in: 0.
static DOCK_WAYS: AtomicU64 = AtomicU64::new(0);
/// Numbers ships took in the line of a dock's way as told (session/join/join_world/lines.h): each PC's own number.
static LINES: AtomicU64 = AtomicU64::new(0);
/// Those another ship had here, or X4 did not give: each PC's own number, and no fault above 0. The ship keeps the number it was told
/// and flies as told: X4 goes by whether a ship has a number there, never by which (READING, 0xed2fb0, 0xed3860 and 0xed4320), and
/// one that is not in the list is taken out of it without harm (0xed2b50). MEASURED: 3 in mine2-0595t and 5 in seated-0595t, on one
/// PC each.
static LINES_ELSE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &PUT, &APART, &SUM, &HIGHWAYS, &UNMADE, &PLAYERS, &DOES, &DOES_ELSE, &DOCK_WAYS]
        .into_iter()
        .chain([&LINES, &LINES_ELSE])
        .for_each(|own| own.store(0, Relaxed));
}

/// `before` with one state more, whose `asked` ships have the number `told`, in step `tick`; one without a ship counts for
/// nothing.
pub(super) const fn sum(before: u64, asked: u64, told: u64, tick: u64) -> u64 {
    if asked == 0 { before } else { before.wrapping_add(lockstep::mix(lockstep::mix(told) ^ tick)) }
}

/// The ships of one state were told awake or asleep, with the number `told`.
fn awake(asked: u64, put: u64, apart: u64, told: u64) {
    ASKED.fetch_add(asked, Relaxed);
    PUT.fetch_add(put, Relaxed);
    APART.fetch_add(apart, Relaxed);
    SUM.store(sum(SUM.load(Relaxed), asked, told, gate::tick()), Relaxed);
}

/// The flight models of one crossing.
fn models(highways: u64, unmade: u64, players: u64) {
    HIGHWAYS.fetch_add(highways, Relaxed);
    UNMADE.fetch_add(unmade, Relaxed);
    PLAYERS.fetch_add(players, Relaxed);
}

/// What the ships of one state do.
fn does(made: u64, left: u64, refused: u64) {
    DOES.fetch_add(made, Relaxed);
    DOES_ELSE.fetch_add(left, Relaxed);
    DOCK_WAYS.fetch_add(refused, Relaxed);
}

/// The numbers the ships of one state have in the lines of their docks.
fn lines(taken: u64, left: u64) {
    LINES.fetch_add(taken, Relaxed);
    LINES_ELSE.fetch_add(left, Relaxed);
}

/// The part of the `PERF_HANDS` row.
pub(super) fn line_fields(row: &mut Row<'_>) {
    row.u64("sown_up_lines", LINES.load(Relaxed));
    row.u64("sown_up_lines_else", LINES_ELSE.load(Relaxed));
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_up_asked", ASKED.load(Relaxed));
    row.u64("sown_up_put", PUT.load(Relaxed));
    row.u64("sown_up_apart", APART.load(Relaxed));
    row.hex_u64("sown_up_sum", SUM.load(Relaxed));
    row.u64("sown_up_highways", HIGHWAYS.load(Relaxed));
    row.u64("sown_up_unmade", UNMADE.load(Relaxed));
    row.u64("sown_up_players", PLAYERS.load(Relaxed));
    row.u64("sown_up_does", DOES.load(Relaxed));
    row.u64("sown_up_does_else", DOES_ELSE.load(Relaxed));
    row.u64("sown_up_dock_ways", DOCK_WAYS.load(Relaxed));
}

/// Behind a state that was taken in (session/own_snap/awake_of.h, steers_of.h, solvers_of.h).
mod to_c {
    x4::c_api_function! {
        [] x4sown awake_put(asked: u64, put: u64, apart: u64, sum: u64) = super::awake(asked, put, apart, sum)
    }
    x4::c_api_function! {
        [] x4sown models_put(highways: u64, unmade: u64, players: u64) = super::models(highways, unmade, players)
    }
    x4::c_api_function! {
        [] x4sown does_put(made: u64, left: u64, refused: u64) = super::does(made, left, refused)
    }
    x4::c_api_function! {
        [] x4sown lines_put(taken: u64, left: u64) = super::lines(taken, left)
    }
}
