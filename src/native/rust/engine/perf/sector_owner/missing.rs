//! Since when a build that waits in a yard lacks its wares. X4 keeps that second at the build's task (a save has it as
//! `insufficient`), and the longer ago it is, the more the yard pays for them. Whoever looks first writes it: X4 works
//! out what a waiting build lacks each time a price or a station's shortages are asked for, or what that build needs
//! (`build.shiptrader`), and notes what is new. So does the script of an owned sector, a yard's manager or a trader, on
//! its owner's PC alone, and a player's screen on that player's PC alone. A yard paid 40351 on one PC and 40349 on the
//! other (MEASURED, s65-fly: its build lacked its wares since 4713 on the owner's PC, since 4725 on the other; in
//! m65q-host the same yard's price was apart, too).
//! Now only what every PC does in the same step writes it: a station's renewal (`stock`), a record, a script every PC
//! runs. Any other look sees what is noted. A station is renewed once in 60 to 69 s, so the note comes that much later.
//! Not covered: the same screens in a session without owners, where these calls are X4's.
//!
//! A station or a building place keeps such seconds, too, and a faction's economy, a script every PC runs, reads them. X4
//! takes which wares they are from what the slots of its modules have noted, whenever it brings its wares up to date. A
//! slot notes it when X4 looks whether it can go on, and in an owned sector its owner alone looks (`built`): a ware that
//! had come while the slot waited for another was forgotten there only, then at the station, and one PC sent a freighter
//! (MEASURED, s78-long, step 5,325: six building places, each forgotten on its owner's PC). So before X4 takes it, on
//! every PC in the same step, the slots note anew what they lack (`slots`): it follows from wares all PCs have alike. So
//! they do where nobody owns the sector, too: it may have had an owner a moment ago, who forgot a ware the others did not.
//!
//! That did not take back what the owner's look had noted before: X4 keeps the second of a ware that is noted already. A dock
//! that waited for its wares lacked energy cells, too, from then on: the owner's look found that at 4,762 and the others with
//! the next renewal, at 4,810. One PC paid by the one second and the other by the other to the end of the
//! game, 17,000 steps later (MEASURED, near24-save, in both saves; the game's own checks do not compare such a sector). So the
//! look whether a slot can go on, which is the owner's alone, notes nothing (`on_look`, `sown_ms_unnoted`): the next renewal
//! does, on every PC. What only this PC knows of is noted as X4 has it: no renewal comes to it.
//!
//! A station also notes a ware without any slot: when it has less of it than it is to have (READING: 0x43ed20, for whatever
//! 0x2348 of its table says yes to, stations and ships). It takes the second of that look, so a look on one PC alone is enough.
//! What a record has every PC do as the work of the sector that told it (`leave::as_owner`) was one: its owner's looks were held
//! back, as in all its work, those of the others were not, but where the end of a script is muted (`trade::ending`). Such work is
//! a ship's way from one sector of an owner's into another, X4's whole event of it (`leave::follow`), and the making of the copies
//! of a ship's orders (`order_lists`; their deals and builds are taken off before, so X4 gives up none of those).
//! So a look in such work moves no station, on no PC (`holds`). By READING: no game has shown this one. It was found while looking
//! for why two stations of recorded games have other seconds on each PC (kits 0533 and 0534). Those have the same two at each of
//! their renewals, so they may be older than the sector's opening, and this may not be their cause.
//! `sown_ms_held`: how many there were, each PC's own; above 0 it stands. `sown_ms_held_key`: the last such station.
//!
//! A SUPPLY SHIP keeps the same notes of what its drones and missiles are made of, and its offers are renewed as a station's are,
//! but it was taken for a ship like any other: its owner's own work brought it up to date whenever that looked, and its targets were
//! not worked out before a common look, as a station's are. MEASURED (row130-0557-20, both saves of 15,228): 42 supply ships had
//! such notes and no other ship had; 20 of them had other seconds on each PC, and no station had. Four were so in the log from
//! their first renewal on: one PC had forgotten all wares and noted them anew with that renewal's second, the other still had those
//! of the world's beginning. That it was the sector's owner who had looked is INFERENCE, from the order of the sectors. So the
//! owner's look at a supply ship moves nothing either (`passes_supplier`), and before a common look its targets are worked out,
//! too (`slots`). `sown_ms_ships`: such looks, each PC's own; above 0 this stands. Not covered: a mod's ship that makes wares.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, container};
use x4::{Address, Row, gate, guard, lockstep};

use super::events::count;
use super::{built, leave, local, since, stock, targets, trade, wanted};
use crate::determinism::navigation::tempzone_local;

/// X4's own: notes at a build's task which of its wares are missing now, and forgets those that are not.
pub(super) const NOTE: u32 = 0x3a_d660;
/// The task, a list of the wares that are missing now, the time in whole seconds.
pub(super) type NoteFn = extern "C" fn(Address, Address, f64);
/// How many wares are in such a list.
const WARES: usize = 0x28;

/// Notes every PC took in the same step: the same number on every PC.
static ALL: AtomicU64 = AtomicU64::new(0);
/// Made of their steps and of how many wares were missing, the same.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Looks of this PC's own work, which noted nothing.
static OWN: AtomicU64 = AtomicU64::new(0);
/// Those whether a slot can go on.
static UNNOTED: AtomicU64 = AtomicU64::new(0);
/// Looks at a station in what this PC does after another sector's owner, which moved nothing,
static HELD: AtomicU64 = AtomicU64::new(0);
/// and the key of the last such station.
static HELD_KEY: AtomicU64 = AtomicU64::new(0);
/// This PC's own looks at a supply ship, which moved nothing.
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// Those of its screen.
static SCREEN: AtomicU64 = AtomicU64::new(0);

/// Slots that noted anew what they lack, on every PC the same,
static SLOTS: AtomicU64 = AtomicU64::new(0);
/// with their steps and how many wares it was, as one number that does not know their order: the same.
static SLOTS_SUM: AtomicU64 = AtomicU64::new(0);
/// A slot does so now: X4 brings the wares of its station up to date for that, which waits until all have.
static NOTING: AtomicBool = AtomicBool::new(false);

/// Who looks at what a waiting build lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    /// Every PC, in the same step.
    All,
    /// This PC's own work.
    Own,
    /// Its screen.
    Screen,
}

/// Whose look it is: `works` for an owned sector, in what every PC does in the same step (`same`), or for a screen.
pub(super) fn whose(works: bool, same: bool, screen: impl Fn() -> bool) -> Look {
    match works && !same {
        true => Look::Own,
        false if screen() => Look::Screen,
        false => Look::All,
    }
}

/// Another session begins.
pub(super) fn forget() {
    [&ALL, &SUM, &SLOTS, &SLOTS_SUM].iter().for_each(|count| count.store(0, Relaxed));
}

/// What X4 brings up to date now, it does for a slot that notes what it lacks (`slots`): not yet.
pub(crate) fn is_noting() -> bool {
    NOTING.load(Relaxed)
}

/// `work` asks what a station has before X4 looks what it lacks: X4 brings its wares up to date behind that.
pub(super) fn before_the_look<R: Default>(work: impl FnOnce() -> R) -> R {
    let outer = NOTING.swap(true, Relaxed);
    guard::finally(work, || NOTING.store(outer, Relaxed))
}

/// X4 brings the wares of `station` up to `time`, on every PC in this step; `is_forced`: also when it has done that for
/// this time.
pub(crate) fn slots(station: Address, time: f64, is_forced: bool) {
    since::looks(station);
    if !super::requested() || !gate::on_frame_thread() || gate::boot_phase() != 3 {
        return;
    }
    let is_new = is_forced || station.offset(container::LAST_UPDATE_TIME).load_plain::<f64>() < time;
    let keeps_lacks = || stock::is_common(station) || stock::is_common_supplier(station);
    if is_new && keeps_lacks() && !tempzone_local::is_interface() {
        targets::anew(station);
        built::waiting_slots(station).for_each(|(slot, key)| note(slot, key));
    }
}

/// Every PC, in the same step: the live `slot` with this `key`, which looks for its wares, notes what it lacks.
pub(super) fn note(slot: Address, key: u64) {
    let Some(now) = built::now() else {
        return;
    };
    let lacks = before_the_look(|| built::note_lacks(slot, now));
    count(&SLOTS);
    SLOTS_SUM.fetch_add(lockstep::seed(0, gate::tick(), key, lacks, 0, 0), Relaxed);
}

/// Whether what runs now is one PC's own work, or what the others do after it (`leave::as_owner`): no common look.
fn is_lone() -> bool {
    local::passes(leave::is_everybodys(), trade::muted())
}

/// This PC does the work of another one's sector after it (`is_again`), and that looks at a container: whether that moves
/// nothing. So it is at that owner's for a station every PC has (`is_common`), but while its offers are renewed (`renews`). A
/// ship is brought up to date there and here.
pub(super) fn holds_back(is_again: bool, renews: bool, is_common: impl Fn() -> bool) -> bool {
    is_again && !renews && is_common()
}

/// See `holds_back`, for the live `container`, which is counted.
pub(super) fn holds(container: Address) -> bool {
    let holds = holds_back(leave::is_again(), stock::renews(), || stock::is_common(container));
    if holds {
        count(&HELD);
        let runtime = container.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        HELD_KEY.store(leave::key_of(runtime).unwrap_or(0), Relaxed);
    }
    holds
}

/// This PC's own work, or what it does after another sector's owner (`is_again`), looks at a supply ship every PC has
/// (`is_supplier`): whether that moves nothing. The next renewal does, on every PC.
pub(super) fn moves_no_supplier(
    is_own: bool,
    is_again: bool,
    renews: bool,
    is_supplier: impl Fn() -> bool,
) -> bool {
    (is_own || is_again) && !renews && is_supplier()
}

/// See `moves_no_supplier`, for the live `container`, whose wares X4 is about to bring up to date; it is counted.
pub(crate) fn passes_supplier(container: Address) -> bool {
    if !local::here() {
        return false;
    }
    let is_own = local::passes(leave::is_as_is(), trade::muted());
    let is_supplier = || stock::is_common_supplier(container);
    let passes = moves_no_supplier(is_own, leave::is_again(), stock::renews(), is_supplier);
    SHIPS.fetch_add(passes.into(), Relaxed);
    passes
}

/// X4 has worked out what the build with this `task` lacks `now`, and notes it.
pub(super) extern "C" fn on_note(task: Address, wares: Address, now: f64) {
    let same = stock::renews() || !is_lone();
    match whose(local::here(), same, || gate::boot_phase() == 3 && tempzone_local::is_interface()) {
        Look::Own => return count(&OWN),
        Look::Screen => return count(&SCREEN),
        Look::All => {}
    }
    count(&ALL);
    let lacks = wares.offset(WARES).load_plain::<u64>();
    SUM.store(more(SUM.load(Relaxed), gate::tick(), lacks), Relaxed);
    wanted::x4s::<NoteFn>(NOTE)(task, wares, now);
}

/// X4 has looked whether the live `slot` can go on, and it can not: it is about to note what the slot lacks since `time`.
pub(super) extern "C" fn on_look(slot: Address, time: f64) {
    let look = whose(local::here(), !is_lone(), || false);
    if notes_nothing(look, || built::is_known(slot)) {
        return count(&UNNOTED);
    }
    built::note_lacks(slot, time);
}

/// One PC's own `look` at a slot notes nothing where a renewal comes to it: every PC knows what it builds (`is_known`).
pub(super) fn notes_nothing(look: Look, is_known: impl Fn() -> bool) -> bool {
    look == Look::Own && is_known()
}

/// `sum` with one more note, taken in the step `tick` with `lacks` wares missing.
pub(super) fn more(sum: u64, tick: u64, lacks: u64) -> u64 {
    (sum ^ (tick << 16) ^ lacks).wrapping_mul(0x100_0000_01b3).rotate_left(23)
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ms_all", ALL.load(Relaxed));
    row.hex_u64("sown_ms_sum", SUM.load(Relaxed));
    row.u64("sown_ms_own", OWN.load(Relaxed));
    row.u64("sown_ms_screen", SCREEN.load(Relaxed));
    row.u64("sown_ms_slots", SLOTS.load(Relaxed));
    row.hex_u64("sown_ms_slots_sum", SLOTS_SUM.load(Relaxed));
}

/// Its part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ms_unnoted", UNNOTED.load(Relaxed));
    row.u64("sown_ms_held", HELD.load(Relaxed));
    row.hex_u64("sown_ms_held_key", HELD_KEY.load(Relaxed));
}

/// Its part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_ms_ships", SHIPS.load(Relaxed));
}
