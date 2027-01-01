//! What two factions think of each other belongs to the whole galaxy, and what happens in one sector changes it: a
//! trade that a player's ship ends makes the two a little better friends, boarding makes them worse ones. In an owned
//! sector that happens on the owner's PC alone. There the two got on differently from then on, and every search for
//! friends or enemies on that PC found something else.
//! X4 has one function that adds to what a faction thinks of another; the action of a script, boarding and a kill all go
//! through it. (A ship of an owned sector dies in a record, `leave`: every PC kills it, and X4 changes this at once.)
//! So X4 does not do it there and the owner tells it (`records`): the names of both, how much, and why. In
//! the step of the record every PC adds it, the owner's too, one after the other in the same order, and X4 tells all who
//! listen. What works on every PC (a mission's script, a sector without an owner) X4 does at once, as ever.
//! IN WHOSE NAME. X4 tells the player of a standing that changed only when it is that of the player's own faction (READING: the
//! change asks for that one before it posts the player's event). Where each player has a company the scripts of company 2's
//! ships run in the name of player 2, so there that faction is company 2. A record is done in nobody's name, and then it is
//! player 1's company for every change: player 2 never heard of one of their own out of an owned sector. So the record says who
//! had the name (`SCOPE`), and it is done in it, as `purse` does. `sown_re_named` counts these, and `sown_re_unnamed` those for a
//! player who was gone by then, done in nobody's name: both the same on every PC.
//! A KILL IS TOLD ONCE (row 567). Who of the player's faction destroys a ship, a turret or a part of a station is thought less of by
//! whose it was: X4 does that inside the victim's own event, one step behind the kill (READING: 0x3e5730, 0x3e5490, 0x5207d0). In a
//! sector with an owner every PC kills, for the record says so, and such an event is an owned sector's work on every PC
//! (`local::here`): each would tell it, and one kill would cost as often as there are players. No log has shown it yet. So an event
//! X4 works out by itself is the work of who owns the sector its thing lies in (`of_event`): that PC tells it, the others leave it.
//! `X4MP_KILLS_ONCE=0`: as before, and counted all the same, for the red twin of a test; the same on every PC. `sown_re_events`, in
//! `PERF_NEXT`, each PC's own: how often it came. Above 0 on two PCs for one kill says that this is needed, and `sown_re_left`
//! above 0 that it stands.
//! Setting it to a value is left to missions: no script of a ship or a station does that.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, gate, lockstep, net};

use super::events::count;
use super::known::{named, whose};
use super::purse::once;
use super::records::{self, Numbers};
use super::trade::sites::{self, Site};
use super::{Decides, decides, leave, local, values};
use crate::determinism::scripts::md::script_rng;
use crate::players::missions::mission_owners;

/// X4's addition: a faction, what it thinks of whom, how much more, the reason a mission can ask for.
pub(super) type AddFn = extern "C" fn(Address, Address, f32, u32) -> usize;

/// Records that stay free for the ships and the sectors themselves.
const SPARE: usize = 256;
/// Which number of a record is the player in whose name it is; 0: nobody's.
const SCOPE: usize = 4;
/// The random word's domain of `SUM`, "X4LFRIEN".
const DOMAIN: u64 = 0x5834_4c46_5249_454e;

/// Changes this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Left to the owner of the sector.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// No room among the records, or a faction without a name: no PC does it.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and of these, those whose factions are not both here.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Records done in a player's name,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// and those that should have been: the same on every PC.
static UNNAMED: AtomicU64 = AtomicU64::new(0);
/// Made of every record done: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Changes X4 made by itself inside an event of something in a sector with an owner (`of_event`),
static EVENTS: AtomicU64 = AtomicU64::new(0);
/// and the switch of that: on, if it does not say 0.
const SWITCH: &CStr = c"X4MP_KILLS_ONCE";
static IS_ON: AtomicBool = AtomicBool::new(true);

/// Another session begins.
pub(super) fn forget() {
    SUM.store(0, Relaxed);
    EVENTS.store(0, Relaxed);
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
}

/// Whose work runs now, an event of a ship in an owner's sector too; None: a mission's script.
pub(super) fn work() -> Option<Decides> {
    match whose() {
        Some(Decides::Everyone) if local::here() => Some(Decides::Here),
        whose => whose,
    }
}

/// The same where X4 works out an event by itself (no script: `has_script`), which several PCs may do in one step: `source` says who
/// decides where the thing of the event lies, if that has an owner.
pub(super) fn of_event(
    work: Option<Decides>,
    has_script: bool,
    source: impl FnOnce() -> Option<Decides>,
) -> Option<Decides> {
    match work {
        Some(Decides::Here) if !has_script => source().or(work),
        _ => work,
    }
}

/// The same, now.
fn whose_work() -> Option<Decides> {
    of_event(work(), script_rng::running().is_some(), || {
        let is_event = local::source() != 0 && !local::in_sector();
        let owner = is_event.then(|| decides(local::source_sector())).filter(|&own| own != Decides::Everyone);
        if owner.is_some() {
            count(&EVENTS);
        }
        owner.filter(|_| IS_ON.load(Relaxed))
    })
}

/// Who does what the work of a PC does to all of them, by `whose` work it is: X4 at once on every PC (None), or a record
/// that this PC tells (true) or another one (false).
pub(super) fn is_told(whose: Option<Decides>) -> Option<bool> {
    match whose {
        None | Some(Decides::Everyone) => None,
        Some(Decides::Here) => Some(true),
        Some(Decides::Elsewhere) => Some(false),
    }
}

/// The record that the faction named `first` thinks `more` of `second`, for `reason`, in the name of the player in `scope`,
/// told in step `tick`.
pub(super) fn numbers([first, second]: [u64; 2], more: f32, reason: u32, scope: u32, tick: u64) -> Numbers {
    [first, second, u64::from(more.to_bits()), u64::from(reason), u64::from(scope), 0, 0, tick]
}

/// In whose name a record is; 0: nobody's.
pub(super) fn scope_of(numbers: &Numbers) -> u32 {
    numbers[SCOPE] as u32
}

/// How much more, and why, a record says.
pub(super) fn change_of(numbers: &Numbers) -> (f32, u32) {
    (f32::from_bits(numbers[2] as u32), numbers[3] as u32)
}

/// X4 adds to what `first` thinks of `second`.
pub(super) extern "C" fn on_add(first: Address, second: Address, more: f32, reason: u32) -> usize {
    if is_held(first, second, more, reason) {
        return 0;
    }
    x4s(first, second, more, reason)
}

/// X4's own.
fn x4s(first: Address, second: Address, more: f32, reason: u32) -> usize {
    sites::original::<AddFn>(Site::Relation)(first, second, more, reason)
}

/// True: X4 does nothing now.
fn is_held(first: Address, second: Address, more: f32, reason: u32) -> bool {
    let is_work = super::requested()
        && gate::on_frame_thread()
        && gate::boot_phase() == 3
        && !leave::is_everybodys()
        && !first.is_null()
        && first != second;
    match is_told(Some(()).filter(|()| is_work).and_then(|()| whose_work())) {
        None => return false,
        Some(false) => count(&LEFT),
        Some(true) => count(if tell(first, second, more, reason) { &TOLD } else { &UNSENT }),
    }
    true
}

/// Every PC is to do it.
fn tell(first: Address, second: Address, more: f32, reason: u32) -> bool {
    let names = values::name_hash(first).zip(values::name_hash(second));
    names.filter(|_| records::free() > SPARE).is_some_and(|(first, second)| {
        let own = numbers([first, second], more, reason, mission_owners::open_scope(), gate::tick());
        records::tell(records::RELATION, &own)
    })
}

/// Every PC: do the record.
pub(super) fn go(_: u32, _: u8, numbers: &Numbers) {
    let [first, second, more, ..] = *numbers;
    count(&DONE);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), first, second, more, 0), Relaxed);
    match named(first).zip(named(second)) {
        Some((first, second)) => {
            let (more, reason) = change_of(numbers);
            let scope = scope_of(numbers);
            let in_name = |run: &dyn Fn()| {
                if scope != 0 {
                    count(if mission_owners::as_player(scope, run).is_some() { &NAMED } else { &UNNAMED });
                }
            };
            once(in_name, || x4s(first, second, more, reason));
        }
        None => count(&MISSING),
    }
}

/// The part of the `PERF_REST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_re_told", &TOLD),
        ("sown_re_left", &LEFT),
        ("sown_re_unsent", &UNSENT),
        ("sown_re_done", &DONE),
        ("sown_re_missing", &MISSING),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_re_sum", SUM.load(Relaxed));
}

/// The part of the newest row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_re_named", NAMED.load(Relaxed));
    row.u64("sown_re_unnamed", UNNAMED.load(Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_re_events", EVENTS.load(Relaxed));
}
