//! A STATE THAT AN EVENT NAMES BEGINS WITH THAT EVENT, also when the part has played the same one last.
//! An animated part (a docking bay, a door, a fence) goes from state to state, and each has a stage it plays. An event names
//! the next one and X4 goes on to it at once, but not while a stage of that very state is still in the part's list. There it is
//! also when it ended long ago, for nothing takes it out before the next one begins. Then the part goes on when somebody looks
//! at it next, and it does so at the time its last stage ended (our rule, presentation/render/anim_clock). That is right for a
//! state that follows by itself, and wrong for one that an event names: it is over before it has begun.
//! MEASURED (near23-fly-shot, near23-fly, kit 0523): in an open sector X4 began to put a mining drone away, in 2,813 on both PCs. On one
//! PC its bay had played something else last: it began to store it then, and the drone went when that had ended, in 3,079. On the
//! other the bay had stored something last: the end of that was taken for the beginning, the drone went at once, its ship flew
//! on 75 steps sooner, and the game parted. In plain20-none, without owners, two of 17 drones went so, 19 and 88 seconds in the
//! past, alike on both PCs. (Found by share-audit.)
//! What a part has played last is each PC's own wherever its sector had an owner. So when X4 names a state whose stage is in the
//! list, and all in it has ended before now, the list is emptied first, as X4 does itself before any other state (0x1165930).
//! X4 then goes on with the event, on every PC at the same time, whatever the part has played before.
//! What just ended, or lasts no time at all, stays: a state that follows by itself is not named by an event and begins as before.
//! NOT COVERED: a stage that still runs when a sector opens, and a part that is in another state on one PC, where the event may
//! find no way. Both show in the sum below.
//!
//! `sown_ag_afresh`: states that would have begun in the past, and `sown_ag_behind_ms`, how far at most: each PC's own; above 0 they
//! say that this stands. `sown_ag_bays`: states named for docking bays where every PC works them out, and `sown_ag_sum`: which bay,
//! which state, and from when: the same on every PC. `sown_ag_runs`: those that wait for a stage that still ran: the same.
//! SOMEBODY WHO GOES ON BY ONE PC'S WORD (`underway`) opens a bay's door on that PC alone. MEASURED (11 games of kits 0562 and
//! 0563, all in step, all logs): in 9 of them one PC had named more states than another, from 3 in all to 632. In each of the six
//! of 0562 in which the parts of bodies were unlike behind an opening (`sown_po_shapes`) that began or jumped in the very same
//! row, and in five of them somebody held began to walk in it. That their doors are what is more is INFERENCE. So states of a bay
//! in the same ship or station as one of them are in none of these three numbers: `sown_ag_aside`, how many here, each PC's own.
//! IN THE LOG OF A TEST (check=true) each step in which it names some has a line of `asks`, `Y5`, with each such bay's key and
//! what `word` says: 8000 X4 had nothing in that part's list, as when it has just made it; 4000 it waits; 2000 it is one of
//! those left out; the rest is the state. A line on one PC alone without 2000 is a cause nobody knows yet.
//! A UNIT THAT IS SWITCHED ON is such a cause, known since: an event names two states for that, on its way and there, and names
//! neither where the unit is on already. MEASURED (crates2-0592, 4,892, and seated-0593, 7,571, both logs): the bays 9aee7 and
//! 1e545 had 137 states on PC 2 and 129 on PC 1, the eight more were these two for four units, and all that was named for both
//! bays from then on came in the same steps on both PCs. A unit may have come on on one PC alone while the sector had an owner,
//! so these two are in none of the three numbers either: `sown_ag_lit`, in `PERF_NOW`, how many here, each PC's own.
//! NOR ARE THE LAMPS THAT SAY WHETHER A SHIP IS EXPECTED, four states more (`LAMPS`). MEASURED (153 games on the 0595 kits):
//! `sown_ag_sum` was unlike in 53, in 24 of them before a parting or without one; in yardwork522-0595w3-yard-red and
//! yard535-0595w8-4 each bay named two states more on one PC, and they were these. In X4's files 15 parts of bays have them, light
//! cones and lamps, all without collision, and of what waits for the state of a part nothing waits for these (READING). A lamp may
//! be lit on one PC alone. What is unlike in the sum from now on is something else.
//! NOR ARE THE LEAVES ABOVE THE LIFT OF A BAY PEOPLE WALK IN (row 592): they open and shut as a ship comes up or goes down, nobody
//! settles them at an opening (`fences` has the lift and the fence), and no ship can strike them. MEASURED (yardstill-0595w18-on, both
//! logs to 9,407): a small dock of a wharf had seven of its ten leaves open on PC 1 and shut on PC 2, whose sector it had been, as
//! that opened in 7,495. In 7,499 the body of the module that holds the dock was posed with every part alike on both, so the leaves are
//! no part of it; in 7,500 all were shut, by 14 states on PC 1 more, in 7,501 they opened, on PC 1 behind that motion, and every ship
//! there, every dock and every event was alike for the 1,900 steps to the end. `sown_ag_leaves`, in `PERF_NOW`: states named for such
//! leaves here, each PC's own. Those of a launch tube, which are solid, stay in the three numbers.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::named_animation_state::proposed as of_state;
use x4::data::{
    animation_stage, animation_timeline, docking_bay, named_animation_unit, sequence_control_unit,
};
use x4::{Address, Row, gate, lockstep, registry};

use super::events::count;
use super::{asks, fences, has_owner, laid_out, leave, underway};

/// What `animation_timeline::STAGE_STORAGE` says when the stages are in the sequence itself.
const INSIDE: usize = 4;
/// Stages one list may have.
const MOST: usize = 256;

/// Whether what runs now only draws a picture (anim_clock's `animc_context`): not 0.
type DrawsFn = extern "C" fn() -> u32;

/// States that would have begun in the past here,
static AFRESH: AtomicU64 = AtomicU64::new(0);
/// and how far, in thousandths of a second.
static BEHIND: AtomicU64 = AtomicU64::new(0);
/// States named for docking bays that every PC works out,
static BAYS: AtomicU64 = AtomicU64::new(0);
/// what they were,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and those of them that wait for another stage.
static RUNS: AtomicU64 = AtomicU64::new(0);
/// States named here for bays that somebody goes by whom one PC speaks for.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// States named here that switch a unit of a bay on.
static LIT: AtomicU64 = AtomicU64::new(0);
/// States named here for the leaves of a bay people walk in.
static LEAVES: AtomicU64 = AtomicU64::new(0);
/// X4's numbers of these: they open, are open, shut and are shut.
const LEAF: [u64; 4] = [
    fences::state(b"dockingbay_opening"),
    fences::state(b"dockingbay_open"),
    fences::state(b"dockingbay_closing"),
    fences::state(b"dockingbay_closed"),
];
/// X4's numbers of the names of these: it comes on, and it is on.
const COMES_ON: [u64; 2] = [0xec6e_0d24_39a4_2fef, 0xd84f_062d_0377_207b];
/// The same of the lamps of a bay: a ship is expected, on the way there and there, and it is no longer, the same two.
const LAMPS: [u64; 4] =
    [0x3e17_740c_65cc_af88, 0xa785_a686_ae4d_fbeb, 0x765c_bf40_a3da_c08b, 0x6259_54a3_b081_6bc2];

/// Another session begins.
pub(super) fn forget() {
    [&AFRESH, &BEHIND, &BAYS, &SUM, &RUNS, &ASIDE, &LIT, &LEAVES]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// What a sequence has in its list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Played {
    /// When the last of it ends, or ended,
    pub(super) ends: f64,
    /// and whether the state that is asked for is in it.
    pub(super) has_it: bool,
}

/// See `Played`, for the state with the name `state`. None: there is nothing in the list.
pub(super) fn played(sequence: Address, state: u64) -> Option<Played> {
    let count = sequence.offset(animation_timeline::proposed::STAGE_COUNT).read::<usize>()?;
    if count == 0 || count > MOST {
        return None;
    }
    let stages = sequence.offset(animation_timeline::proposed::STAGES);
    let is_inside = sequence.offset(animation_timeline::STAGE_STORAGE).read::<usize>()? == INSIDE;
    let first = if is_inside { stages } else { stages.read::<Address>()? };
    let mut all = Played { ends: sequence.offset(animation_timeline::START).read::<f64>()?, has_it: false };
    for at in 0..count {
        let stage = first.offset(at * 8).read::<Address>().filter(|own| !own.is_null())?;
        all.ends += f64::from(stage.offset(animation_stage::proposed::LENGTH).read::<f32>()?);
        all.has_it |= stage.read::<u64>()? == state;
    }
    Some(all)
}

/// X4 has named the state `next` for `sequence` at the game time `now`, and `had` is in its list. If X4 would not go on to it for a stage
/// that has ended, the list is empty from here on. How long ago that was, in seconds.
pub(super) fn frees(sequence: Address, next: Address, had: Played, now: f64) -> Option<f64> {
    let goes_anyway = next.offset(of_state::AGAIN).read::<u8>()? != 0;
    let plays = next.offset(of_state::STAGE).read::<usize>()? != 0;
    let behind = now - had.ends;
    if goes_anyway || !plays || !had.has_it || behind.partial_cmp(&0.0)?.is_le() {
        return None;
    }
    sequence.offset(animation_timeline::proposed::STAGE_COUNT).store_plain(0usize);
    Some(behind)
}

/// X4 picks once more behind the state `next`: it answers no event, and others follow it (0x1169edb).
pub(super) fn is_passed_over(next: Address) -> bool {
    let is_empty =
        |begin: usize, end: usize| next.offset(begin).read::<usize>() == next.offset(end).read::<usize>();
    is_empty(of_state::RESPONSES, of_state::RESPONSES_END)
        && !is_empty(of_state::TRANSITIONS, of_state::TRANSITIONS_END)
}

/// X4 has picked for `unit` what is at `picked`, and asks the unit to go on to it next. For X4's second pick, which may find nothing, the
/// first one stands. `picks_again`: a second one may follow this first.
fn named(unit: Address, picked: Address, [is_second, picks_again]: [bool; 2], now: f64, draws: DrawsFn) {
    let at = match (picked.is_null(), is_second) {
        (false, _) => picked,
        (true, true) => unit.offset(sequence_control_unit::NEXT),
        (true, false) => return,
    };
    let known = |at: Address| at.read::<Address>().filter(|own| !own.is_null());
    let sequence = known(unit.offset(named_animation_unit::proposed::SEQUENCE));
    let (Some(next), Some(sequence)) = (known(at), sequence) else { return };
    if picks_again && is_passed_over(next) {
        return;
    }
    let Some(state) = next.read::<u64>() else { return };
    let had = played(sequence, state);
    if let Some(behind) = had.and_then(|had| frees(sequence, next, had, now)) {
        count(&AFRESH);
        BEHIND.fetch_max((behind * 1000.0) as u64, Relaxed);
    }
    let from = had.map_or(now, |had| had.ends.max(now));
    if let Some((key, is_aside, is_walked)) = bay_for_all(sequence).filter(|_| draws() == 0) {
        let waits = from > now;
        if is_aside {
            count(&ASIDE);
        } else if is_light(state) {
            count(&LIT);
        } else if is_walked && LEAF.contains(&state) {
            count(&LEAVES);
        } else {
            count(&BAYS);
            RUNS.fetch_add(waits.into(), Relaxed);
            SUM.fetch_add(sum(key, state, from, gate::tick()), Relaxed);
        }
        if asks::wanted() && gate::on_frame_thread() {
            let word = word(state, [had.is_none(), waits, is_aside]);
            asks::of_things(LETTER, NAMED, |write| write(key, word.into()));
        }
    }
}

/// The state with the name `state` is one of the two that switch a unit on, or one of a lamp. See the head.
pub(super) fn is_light(state: u64) -> bool {
    COMES_ON.contains(&state) || LAMPS.contains(&state)
}

/// The letter of a test's lines about states named for bays,
const LETTER: u8 = b'Y';
/// and their group (`turned` has 1 to 3, `adrift` 4).
const NAMED: u64 = 5;

/// What such a line says of the state with the name `state`: whether there was nothing in the list, whether it waits, whether it
/// is in no number, and 13 bits of the name.
pub(super) const fn word(state: u64, [is_first, waits, is_aside]: [bool; 3]) -> u16 {
    (is_first as u16) << 15 | (waits as u16) << 14 | (is_aside as u16) << 13 | (state & 0x1fff) as u16
}

/// The docking bay with the key `key` goes on to `state` at `from`, named in the step `tick`.
pub(super) fn sum(key: u64, state: u64, from: f64, tick: u64) -> u64 {
    lockstep::mix(lockstep::mix(lockstep::mix(key ^ tick) ^ state) ^ from.to_bits())
}

/// The key of the docking bay `sequence` belongs to, if it is one and every PC works it out, whether somebody goes by it whom
/// one PC speaks for, and whether people walk in it.
fn bay_for_all(sequence: Address) -> Option<(u64, bool, bool)> {
    let runtime =
        sequence.offset(animation_timeline::proposed::OWNER_ID).read::<u64>().filter(|&own| own != 0)?;
    let owner = registry::find(runtime).map(Address::of)?;
    let is_bay = laid_out::is(owner, docking_bay::proposed::CLASS_DOCKING_BAY as i32);
    if !is_bay || has_owner(owner) {
        return None;
    }
    let is_aside = gate::on_frame_thread() && underway::is_by(owner);
    leave::key_by_all(runtime).map(|key| (key, is_aside, fences::is_walked(owner)))
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ag_afresh", AFRESH.load(Relaxed));
    row.u64("sown_ag_behind_ms", BEHIND.load(Relaxed));
    row.u64("sown_ag_bays", BAYS.load(Relaxed));
    row.hex_u64("sown_ag_sum", SUM.load(Relaxed));
    row.u64("sown_ag_runs", RUNS.load(Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    row.u64("sown_ag_aside", ASIDE.load(Relaxed));
}

/// The part of the `PERF_NOW` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_ag_lit", LIT.load(Relaxed)).u64("sown_ag_leaves", LEAVES.load(Relaxed));
}

/// What C calls (presentation/render/anim_clock/c_kept_advance.h).
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown state_named(unit: Address, picked: Address, which: u32, now: f64,
    draws: super::DrawsFn) = super::named(unit, picked, [which & 1 != 0, which & 2 != 0], now, draws) }
}
