//! A DRONE GOES OVER A BORDER. What was made while its sector had an owner has a number of each PC's own list, for good, also when
//! every PC has it by now (`launched`). `leave` took such a ship for one that only its owner has: between two sectors of one owner
//! X4 took it over at once, on that PC alone, and no record said so; into anybody else's sector it did not go at all, and stood at
//! the border until its own sector opened.
//! MEASURED (row104-0555f-20): a fighting drone was made on both PCs in 2,765 and 2,793, in a sector of PC 2. The turns of the next
//! sector, PC 2's too, told of it there from 10,613 on, and PC 1 had it in the first one still: a turn moves nobody from one
//! sector into another. When the first one opened the drone was in it on PC 1 alone, crossed out of it there in 13,140, and
//! the game parted. That it had crossed at its owner without a record is READING.
//! So a ship that all PCs have goes over a border with a record as any other ship does (`Border::Goes`), by the name its owner
//! gave it. One that is not told yet waits the step or two until it is (`Border::Waits`): X4 asks again. The small traffic's
//! ships are on their owner's PC alone, and it stays as it was with them (`Border::AsEver`).
//! A SHIP NO TURN HAS TOLD YET STAYS ON ITS SIDE (`Border::Untold`, row 137), also between two sectors of its owner. Its number is
//! of the PC's own list, and until its sector's next turn no PC knows whether the others have one like it. MEASURED (the logs of
//! loop3-0557b-asks): seven small civil ships were made in 4,314 on all three PCs. One of them flew through a gate in 4,592, between
//! two sectors of PC 1, on that PC alone. The sector it came into had been read for the last time in 4,563 and was opened as proved
//! in 4,595; the ship's end took numbers of everybody's there, and the worlds parted in 4,597. That it went as one without a name is
//! read from the counters (`sown_ob_strange` rose, `sown_ob_alone` did not). What in X4 made the seven is not found.
//! What it does meanwhile is what it did at another owner's border: its ask is dropped, after ten of its updates X4 calls it stuck,
//! and its pilot looks for a way anew and asks again (`waits`). That lasts until the next turn of its sector, 1,500 to 1,900 steps
//! in the middle and 5,650 at most in three games, or until the sector is everybody's. A ship just made is told by a record of its own now (`newborn`), so that it has
//! a name some 130 steps behind its making.
//! WHAT HANGS ON A TUG'S ROPE GOES WITH THE TUG AND NEVER BY ITSELF (`Border::Stays`), and only what has a name for the record gets
//! one. What all PCs have and no record can name, a wreck that drifts, stays on its side on every PC (`Border::Stays`, too):
//! between two sectors of one owner it went over on his PC alone, and nobody was told (READING). A wreck of the save has a
//! number that is alike on all PCs, thus a name, and asks as any ship does, on a rope or not.
//! MEASURED (loop3-0557x-asks, 7,018): a wreck with a number of a PC's own went along with its tug in 7,017 on all three PCs,
//! and one step later its owner's PC alone put it into yet another space and said that it had lost it: all had it, so it was to
//! go with a record, but only ships had a name for that. X4 had asked for that in the step the tug crossed in. Such an ask is
//! heard by nobody, but a wreck's number was not noted when it went along (`leave::holds`): now it is.
//!
//! `sown_ob_went` counts the records of such crossings that were done, `sown_ob_sum` is made of them: both the same on every PC, and
//! the first above 0 says that the case has come and this stands. `sown_ob_last` names the last: `step:ship:where to`. Each PC's
//! own: `sown_ob_waited`, asks of one that was not told yet; `sown_ob_alone`, ships of the small traffic that went over between
//! two sectors of this PC; `sown_ob_roped`, asks of what hangs on a rope, and `sown_ob_drifts`, of what else no record can name.
//! `sown_ob_strange`, asks of a thing that is none of these and not told yet; `sown_ob_untold`, those of them between two sectors of
//! this PC, where it went over before: above 0 it stands, and the case has come. `sown_ob_ships`:
//! how many ships those of `sown_ob_strange` were, and `sown_ob_longest`: the most steps from a ship's first such ask to the one it
//! went over by; one that turned round meanwhile counts, too, and one that never went is in no number. `sown_ob_kept` names the last of the last three:
//! `step:thing:1` for a rope, 2 for one that drifts, 3 for one that is not told.
//! Not covered: the ways into a highway of its own sector and out of it (`chased`), which a turn puts right (one between two
//! sectors is in neither of them, so that way is a border); and a drone whose mother ship went over a
//! border between the drone's start and its record: the others make it where the mother ship is then.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::count;
use super::lasts::Lasts;
use super::{craft, known, launched, leave, tows, tunnel_ends};

/// The sum's domain, "X4OVERBO".
const DOMAIN: u64 = 0x5834_4f56_4552_424f;

/// Records done of a ship with a number of this PC's own,
static WENT: AtomicU64 = AtomicU64::new(0);
/// one number made of them,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and the last: the step, the ship, where to.
static LAST: Lasts<3, 4> = Lasts::new();
/// Asks of a drone whose record is still to come.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// Ships of the small traffic that went over on this PC alone.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Asks of a ship nobody was told of,
static STRANGE: AtomicU64 = AtomicU64::new(0);
/// and those between two sectors of this PC.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// The ships that asked so and are not gone over: the key, the step of the first ask.
static HELD: [Cell<(u64, u64)>; 256] = [const { Cell::new((0, 0)) }; 256];
/// How many there were,
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// and the most steps one stood.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Asks of what hangs on a rope,
static ROPED: AtomicU64 = AtomicU64::new(0);
/// and of what else all PCs have and no record can name.
static DRIFTS: AtomicU64 = AtomicU64::new(0);
/// The last of these and of the strange ones: the step, the thing, which of the three.
static KEPT: Lasts<3, 4> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    let all = [&WENT, &SUM, &WAITED, &ALONE, &STRANGE, &UNTOLD, &SHIPS, &LONGEST, &ROPED, &DRIFTS];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    HELD.iter().for_each(|own| own.set((0, 0)));
    LAST.clear();
    KEPT.clear();
}

/// What becomes of a ship that asks its owner's PC for a crossing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Border {
    /// Every PC has it: it crosses with a record.
    Goes,
    /// Every PC will have it soon: it asks again.
    Waits,
    /// It hangs on a rope and goes with whoever tows it, or every PC has it and no record can name it.
    Stays,
    /// No turn has told it yet, so nobody knows who has it: it stays, too, until one has.
    Untold,
    /// It is one of the small traffic.
    AsEver,
}

/// See `Border`: of a ship that has a number of this PC's own. `is_roped`: somebody tows it, `is_traffics`: it is one of the small
/// traffic, `is_new`: its record is still to come, `has_name`: that or a turn told it, and it has a name for a record,
/// `all_have`: it was told.
pub(super) fn border(
    is_roped: bool,
    is_traffics: bool,
    is_new: bool,
    has_name: impl FnOnce() -> bool,
    all_have: impl FnOnce() -> bool,
) -> Border {
    if is_roped {
        return Border::Stays;
    }
    match (is_traffics, is_new) {
        (true, _) => Border::AsEver,
        (false, true) => Border::Waits,
        (false, false) if has_name() => Border::Goes,
        (false, false) if all_have() => Border::Stays,
        (false, false) => Border::Untold,
    }
}

/// The owner: the ship at `ship`, whose runtime ID is `runtime`, asks for a crossing, between two of its sectors
/// (`one_owner`) or into another one.
pub(super) fn asks(ship: Address, runtime: u64, one_owner: bool) -> Border {
    if !leave::only_here(runtime) {
        return Border::Goes;
    }
    let is_traffics = craft::ends_here(ship);
    let has_name = || name_of(runtime).is_some();
    let all_have = || known::key_for_all(ship).is_some();
    let is_roped = tows::is_on_a_rope(ship);
    let own = border(is_roped, is_traffics, launched::is_new(runtime), has_name, all_have);
    let key = leave::key_by_all(runtime).unwrap_or(0);
    let kept = |of: &AtomicU64, which: u64| {
        count(of);
        KEPT.add([gate::tick(), key, which]);
    };
    match own {
        Border::Goes => goes_now(key, gate::tick()),
        Border::Stays if is_roped => kept(&ROPED, 1),
        Border::Stays => kept(&DRIFTS, 2),
        Border::Waits => count(&WAITED),
        Border::Untold => {
            kept(&STRANGE, 3);
            UNTOLD.fetch_add(one_owner.into(), Relaxed);
            stands(key, gate::tick());
            tunnel_ends::held(ship, key);
        }
        Border::AsEver => {
            ALONE.fetch_add(one_owner.into(), Relaxed);
        }
    }
    own
}

/// The ship with the key `key` asks in step `tick` and is held, for nobody was told of it. Without a key it is not counted.
fn stands(key: u64, tick: u64) {
    if HELD.iter().all(|own| own.get().0 != key) {
        let at = SHIPS.fetch_add(1, Relaxed) as usize % HELD.len();
        HELD[at].set((key, tick));
    }
}

/// It may go over in step `tick`.
fn goes_now(key: u64, tick: u64) {
    if let Some(own) = HELD.iter().find(|own| own.get().0 == key && key != 0) {
        LONGEST.fetch_max(tick.saturating_sub(own.get().1), Relaxed);
        own.set((0, 0));
    }
}

/// The name the ship with the runtime ID `runtime` crosses by; None: the others do not have it.
pub(super) fn name_of(runtime: u64) -> Option<u64> {
    leave::key_of(runtime).or_else(|| {
        let key = leave::key_with_drones(runtime)?;
        let ship = registry::find(runtime).map(Address::of)?;
        known::key_for_all(ship).map(|_| key)
    })
}

/// Every PC in the record's step: the ship at `ship`, with the key `key`, has crossed into the space with the key `target`.
pub(super) fn went(ship: Address, key: u64, target: u64) {
    if !leave::only_here(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>()) {
        return;
    }
    count(&WENT);
    launched::all_have(key); // it may go on over the next border before a turn of this sector has told it
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, target, 0, 0), Relaxed);
    LAST.add([gate::tick(), key, target]);
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_ob_went", WENT.load(Relaxed));
    row.hex_u64("sown_ob_sum", SUM.load(Relaxed));
    LAST.field(row, "sown_ob_last");
    row.u64("sown_ob_waited", WAITED.load(Relaxed));
    row.u64("sown_ob_alone", ALONE.load(Relaxed));
    row.u64("sown_ob_strange", STRANGE.load(Relaxed));
    row.u64("sown_ob_untold", UNTOLD.load(Relaxed));
    row.u64("sown_ob_ships", SHIPS.load(Relaxed));
    row.u64("sown_ob_longest", LONGEST.load(Relaxed));
    row.u64("sown_ob_roped", ROPED.load(Relaxed));
    row.u64("sown_ob_drifts", DRIFTS.load(Relaxed));
    KEPT.field(row, "sown_ob_kept");
}
