//! THAT PEOPLE CAN WALK IN A ROOM IS HEARD ON ALL PCs IN ONE STEP. X4 makes the plan people walk by in an interior when somebody
//! comes near, one plan at a time, and says when it is there (event_npc_slots_validated). The missions' scripts run on every PC:
//! they wait for that word, put people into the room and take shared numbers for it. While a sector has an owner his PC tells
//! such a word to all (`happened`). Where a sector is everybody's each PC's scripts heard its own X4, and nav_mesh lets a plan
//! out in one step on every PC, but only where every PC has the same plans waiting in the same order.
//! They are not always the same behind an opening. MEASURED (s2-0552h-09-gate-ap, kit 0552h): 4fa79 was handed over in 1,148 and
//! opened in 1,233, after a look that had found no plan under way on either PC. Behind that look PC 2 asked for the plan of a
//! hall PC 1 had made in 1,185, and three rooms of the same station were made on both. Their plans came out in 1,229, 1,245 and
//! 1,258 on PC 1 and in 1,258, 1,268 and 1,282 on PC 2; in 1,246 the scripts heard of one on PC 1 alone, took a number for it, and
//! the worlds parted. READING of nav_mesh/agreed.h: a PC that has no plan in hand says it is through with the step, also while
//! the very plan the other one has made still waits behind another here.
//! So where a sector is everybody's, or handed over and not open yet, X4's word is kept back on each PC, whenever its plan came.
//! Each PC tells that it has it, and in the step in which the last one's word is there all of them let X4 say it, wherever their
//! other plans stand. No single PC can say it for all: a script looks for free places in this PC's own plan.
//!
//! WHO HAS SAID IT LONG AGO SAYS IT NO MORE. When a sector is handed over the others make the plans of rooms its owner has had
//! all the time, and nobody is to hear of these once more. Their word waits for the owner's, which does not come, and lapses
//! after `LAPSES` steps. If the sector gets an owner while a word waits, that PC tells it as any other of its events, when it has
//! it and it is no older than `FRESH` steps; else it goes.
//! While somebody joins nothing is kept back, and what waits goes: that game loads its world anew.
//!
//! A ROOM THAT WAS TAKEN OUT AGAIN IS GONE, ALSO WHERE X4 STILL KEEPS IT. When nobody is near a ship any more its crew quarters and
//! its brig are taken out on every PC in one step, and X4 may keep some of it on the PCs whose player was near (`attention`). Such
//! a room is in no sector, and so it was taken for one of everybody's. MEASURED (s4-0557b-07-battle3, three logs): the two nav
//! contexts of 6121e were made in 7,513, their plans came out on all PCs in 7,534 and 7,537, and in 7,539 the rooms were taken
//! out. PC 1 had them no more and let both words lapse; PCs 2 and 3, whose players were near, let X4 say them in 7,542 and
//! 7,543, their scripts took a shared number for each, and the worlds parted in 7,544. INFERENCE: that they hung in no world
//! there; no log has X4's mark. A ship on its way between two sectors is in none either, so that mark is what is asked.
//!
//! A PLAN THAT WAS MADE ANEW IS SAID THROUGH A DOOR OF ITS OWN. X4 makes this event in three places, and until kit 0566 the one for
//! a rebuilt plan of a room or ship (0x6b86d0) was not kept back: each PC's scripts heard it in the step of their own plan, and one
//! PC's alone where only that PC had a plan to rebuild. MEASURED (seen-0565-granted, both logs): between 3,620 and 3,680 `floors`
//! asked for five plans of player 1's ship anew on PC 1 and for four on PC 2, which was still making the first plan of the
//! fifth, and the scripts of PC 1 heard one word more. INFERENCE: that this one was it. Now it waits like the others, under a name
//! of its own (`Name::again`): who has made a first plan meanwhile has not said it, and then nobody hears it.
//!
//! The same on every PC: `sown_ry_said`, rooms all heard of so; `_anew`, those of them whose plan was made anew: above 0 says that
//! this was needed and stands; `_sum`, a number of which and when; `_apart`, those of them X4 had ready in another step on some
//! PC: above 0 says that this was needed and stands; `_longest`, steps from the first plan to that word; `_owners` and `_lapsed`,
//! see above; `_lapsed_room` and `_lapsed_who`, the last room nobody heard of and the slots whose PCs had the word (a bit each
//! from slot 1 on; 256: its plan was made anew). Each PC's own: `_kept`, words of X4's kept back. Goal 0: `_missed`, this PC did
//! not have the word all were to hear; `_full`, no room; `_nameless`, a room the others have no name for: heard at once, as
//! before. `_nowhere`, each PC's own too: words about a room that was taken out and is still here. Above 0 this was needed and
//! stands.
//! Not covered: what X4 does by itself in the room when the plan comes, as it moves who is there already; each PC does it in the
//! step of its own plan. A room the owner had said a word about, and which is made ready there anew while another PC's late word
//! still waits: then all hear in one step, but that PC may still be making its new plan. And one a player waits for: people
//! come into it as much later as a word takes from PC to PC, as they do where a sector has an owner.
use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::call::{function, vtable_entry_of_live};
use x4::data::component;
use x4::data::event_source::function::POST_EVENT;
use x4::facts::Slot;
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::count;
use super::values::Reader;
use super::{PLAN, ahead, attention, equal, leave, local, news, owner_now, travel};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// The first word of such news, where that for a script has its `news::Ear`.
pub(super) const CODE: u32 = 23;
/// So many steps a word waits for those of the others, a minute. MEASURED: a PC makes a plan in 6 to 16 steps, and once 88 of them
/// waited in one row.
pub(super) const LAPSES: u64 = 1_800;
/// An owner tells a word that waited no longer than this when his sector became his.
pub(super) const FRESH: u64 = 120;
/// Rooms that wait at one time, at most: twice as many as plans can wait in nav_mesh.
const ROOM: usize = 512;
/// Every so many steps it is looked whether a room has lapsed, has gone or has an owner. The words of who comes late wait for a
/// minute, and at a hand-over they can be a hundred.
const LOOKS: u64 = 30;
/// In X4's event: the runtime ID of the interior,
const INTERIOR: usize = 0x18;
/// and whether its plan was made once more, a byte.
const AGAIN: usize = 0x20;
/// The entry of an event's table that ends and frees it.
const END: Slot = Slot(0);
/// See `Said::who`: above the bits of all slots.
pub(super) const ANEW_BIT: u64 = 0x100;
const _: () = assert!(PLAYERS_MAX <= 8, "a slot's bit is not the one of a plan made once more");
/// The random word's domain of `SUM`, "X4LREADY".
const DOMAIN: u64 = 0x5834_4c52_4541_4459;

/// X4 hands an event to all who listen to an object: the object, the event, the game time, whether at once.
type PostFn = extern "C" fn(Address, Address, f64, u8) -> u64;
/// See `END`; 1: it is freed, too.
type EndFn = extern "C" fn(*mut c_void, u32) -> *mut c_void;

/// What X4 says: the interior by its portable key, and whether its plan is there again after it was made once more. Scripts wait
/// for the one or the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Name {
    /// The interior.
    pub(super) key: u64,
    /// Its plan was made once more.
    pub(super) again: bool,
}

/// Who has told that a room is ready: the same on every PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Said {
    /// The room.
    pub(super) name: Name,
    /// The step in which the first one was heard.
    pub(super) since: u64,
    /// The step in which X4 said it on the PC of each slot, the last time; 0: it has not.
    pub(super) steps: [u32; PLAYERS_MAX],
}

/// Who says what happens in a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whose {
    /// Every PC works it out, or is about to.
    Everybodys,
    /// The PC in this slot.
    Owners(u32),
    /// It is no more, or hangs in no world.
    Gone,
}

/// What becomes of a word that waited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fate {
    /// All PCs let X4 say it now.
    Heard,
    /// The PC in this slot tells it as its own.
    Told(u32),
    /// Nobody hears it.
    Lapsed,
}

impl Said {
    /// X4 said it on the PCs of all who are `there`.
    pub(super) fn is_whole(&self, there: u32) -> bool {
        let has = |slot: usize| there >> slot & 1 == 0 || self.steps[slot] != 0;
        there != 0 && (0..PLAYERS_MAX).all(has)
    }

    /// What becomes of it in step `tick`, with somebody in the slots `there`; None: it waits.
    pub(super) fn fate(&self, tick: u64, there: u32, whose: Whose) -> Option<Fate> {
        let has = |slot: u32| self.steps.get((slot as usize).wrapping_sub(1)).is_some_and(|&step| step != 0);
        match whose {
            Whose::Gone => Some(Fate::Lapsed),
            Whose::Owners(slot) if has(slot) && tick <= self.since + FRESH => Some(Fate::Told(slot)),
            Whose::Owners(_) => Some(Fate::Lapsed),
            Whose::Everybodys if self.is_whole(there) => Some(Fate::Heard),
            Whose::Everybodys => (tick >= self.since + LAPSES).then_some(Fate::Lapsed),
        }
    }

    /// The first and the last step in which X4 said it on one of the PCs that did.
    pub(super) fn between(&self) -> (u32, u32) {
        let steps = || self.steps.into_iter().filter(|&step| step != 0);
        (steps().min().unwrap_or(0), steps().max().unwrap_or(0))
    }

    /// The slots on whose PCs X4 said it, a bit each from slot 1 on; `ANEW_BIT` where the plan was made once more.
    pub(super) fn who(&self) -> u64 {
        let slots = self.steps.iter().enumerate().filter(|(_, step)| **step != 0);
        slots.map(|(slot, _)| 1 << slot).sum::<u64>() | if self.name.again { ANEW_BIT } else { 0 }
    }
}

/// The rooms some PC has told of.
pub(super) struct Rooms<const N: usize>([Cell<Option<Said>>; N]);

impl<const N: usize> Rooms<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(None) }; N])
    }

    /// In step `tick` it is heard that X4 said `name` in step `step` on the PC in `slot`. False: there is no room.
    pub(super) fn hears(&self, slot: u32, name: Name, step: u32, tick: u64) -> bool {
        let known = self.0.iter().find(|at| at.get().is_some_and(|own| own.name == name));
        let Some(at) = known.or_else(|| self.0.iter().find(|at| at.get().is_none())) else {
            return false;
        };
        let mut own = at.get().unwrap_or(Said { name, since: tick, steps: [0; PLAYERS_MAX] });
        if let Some(own) = own.steps.get_mut((slot as usize).wrapping_sub(1)) {
            *own = step;
        }
        at.set(Some(own));
        true
    }

    /// Those whose `fate` is known are taken out and handed to `goes`. True: some wait still.
    pub(super) fn settle(
        &self,
        fate: impl Fn(&Said) -> Option<Fate>,
        mut goes: impl FnMut(Said, Fate),
    ) -> bool {
        let mut waits = false;
        for at in &self.0 {
            let Some(own) = at.get() else { continue };
            match fate(&own) {
                Some(fate) => {
                    at.set(None);
                    goes(own, fate);
                }
                None => waits = true,
            }
        }
        waits
    }
}

/// What X4 was about to say on this PC, and does not yet.
#[derive(Clone, Copy)]
struct Kept {
    /// Of which room.
    name: Name,
    /// In which step.
    step: u32,
    /// The others know, or will.
    is_told: bool,
    /// To which objects, by their runtime IDs, and X4's event for each: the interior, and the station or ship it is in.
    events: [(u64, Address); 2],
}

/// See `Rooms`.
static ROOMS: Rooms<ROOM> = Rooms::new();
/// See `Kept`.
static KEPT: [Cell<Option<Kept>>; ROOM] = [const { Cell::new(None) }; ROOM];
/// There is something in one of the two.
static IS_BUSY: AtomicBool = AtomicBool::new(false);
/// X4's words are kept back in the step that runs now: the same on every PC.
static IS_ON: AtomicBool = AtomicBool::new(false);
/// The last step in which somebody joined: a word of X4's up to then counts no more.
static JOINED: AtomicU64 = AtomicU64::new(0);

/// See `sown_ry_said`,
static SAID: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_anew`,
static ANEW: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_apart`,
static APART: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_longest`,
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_owners`,
static OWNERS: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_lapsed`,
static LAPSED: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_lapsed_room`,
static LAPSED_ROOM: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_lapsed_who`,
static LAPSED_WHO: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_kept`,
static KEPT_BACK: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_missed`,
static MISSED: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_full`,
static FULL: AtomicU64 = AtomicU64::new(0);
/// `sown_ry_nameless`
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// and `sown_ry_nowhere`.
static NOWHERE: AtomicU64 = AtomicU64::new(0);
/// News of this kind that were heard.
static HEARD: AtomicU64 = AtomicU64::new(0);

/// Another session begins. X4's events of the last one are left where they are: their world is gone.
pub(super) fn forget() {
    ROOMS.settle(|_| Some(Fate::Lapsed), |_, _| {});
    KEPT.iter().for_each(|at| at.set(None));
    [&IS_BUSY, &IS_ON].into_iter().for_each(|own| own.store(false, Relaxed));
    let all = [
        &JOINED, &SAID, &SUM, &APART, &LONGEST, &OWNERS, &LAPSED, &KEPT_BACK, &MISSED, &FULL, &NAMELESS,
        &NOWHERE, &HEARD, &ANEW,
    ];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Who says what happens in the live interior `room`.
fn whose(room: Address) -> Whose {
    whose_by(room, || {
        let sector = local::sector_key(room.value());
        let is_handed = PLAN.place_of(sector).is_some_and(equal::is_standing);
        if is_handed { 0 } else { owner_now(sector) }
    })
}

/// See `whose`; `owner`: the slot of the one its sector has, 0: every PC works that out, or is about to, or it is in no sector.
pub(super) fn whose_by(room: Address, owner: impl FnOnce() -> u32) -> Whose {
    if !attention::is_in_world(room) {
        count(&NOWHERE);
        return Whose::Gone;
    }
    match owner() {
        0 => Whose::Everybodys,
        slot => Whose::Owners(slot),
    }
}

/// X4 is about to say to all who listen to the live `object` that people can walk in an interior: its `event`. True: not now, and
/// the event is ours.
fn keeps(object: Address, event: Address) -> bool {
    if !IS_ON.load(Relaxed) || !gate::on_frame_thread() {
        return false;
    }
    let interior = event.offset(INTERIOR).load_plain::<u64>();
    match registry::find(interior).map(|own| whose(Address::of(own))) {
        Some(Whose::Everybodys) => {}
        Some(Whose::Gone) => {
            // The others have it no more, and hear nothing.
            end(event);
            return true;
        }
        Some(Whose::Owners(_)) | None => return false,
    }
    let Some(key) = leave::key_told(interior) else {
        count(&NAMELESS);
        return false;
    };
    let name = Name { key, again: event.offset(AGAIN).load_plain::<u8>() != 0 };
    let to = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    count(&KEPT_BACK);
    IS_BUSY.store(true, Relaxed);
    if !keep(name, gate::tick() as u32, (to, event)) {
        count(&FULL);
        end(event);
    }
    true
}

/// The event `own` waits, with the one X4 had for the same word a moment ago. False: there is no room.
fn keep(name: Name, step: u32, own: (u64, Address)) -> bool {
    let is_same = |at: &&Cell<Option<Kept>>| at.get().is_some_and(|own| (own.name, own.step) == (name, step));
    if let Some((at, mut kept)) = KEPT.iter().find(is_same).and_then(|at| Some((at, at.get()?))) {
        let free = kept.events.iter_mut().find(|own| own.1.is_null());
        let has_room = free.map(|to| *to = own).is_some();
        at.set(Some(kept));
        return has_room;
    }
    let none = (0, Address::NULL);
    let free = KEPT.iter().find(|at| at.get().is_none());
    free.map(|at| at.set(Some(Kept { name, step, is_told: false, events: [own, none] }))).is_some()
}

/// The event is freed, and nobody hears it.
fn end(event: Address) {
    let own: *mut c_void = event.as_c().cast();
    vtable_entry_of_live::<EndFn>(own, END)(own, 1);
}

/// X4 hands the event to all who listen to the object with the runtime ID `to`, if that is still there.
fn post((to, event): (u64, Address)) {
    match (registry::find(to), ahead::now()) {
        (Some(object), Some(now)) => {
            function::<PostFn>(&POST_EVENT)(Address::of(object), event, now, 1);
        }
        _ => end(event),
    }
}

/// What X4 said of `name` on this PC in step `step`, taken out; an older word about the same room goes. None: there is none.
fn take(name: Name, step: u32) -> Option<Kept> {
    let mut found = None;
    for at in &KEPT {
        let Some(own) = at.get().filter(|own| own.name == name && own.step <= step) else { continue };
        at.set(None);
        if own.step == step {
            found = Some(own);
        } else {
            events(&own).for_each(|(_, event)| end(event));
        }
    }
    found
}

/// Its events, in X4's order.
fn events(kept: &Kept) -> impl Iterator<Item = (u64, Address)> + use<> {
    kept.events.into_iter().filter(|(_, event)| !event.is_null())
}

/// Every PC in the record's step: X4 said a word on the PC in `slot`. None: the news are not whole.
pub(super) fn go(slot: u32, mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (key, again, step) = (from.long()?, from.word()? != 0, from.word()?);
    let name = Name { key, again };
    let counts = u64::from(step) > JOINED.load(Relaxed);
    if counts && ROOMS.hears(slot, name, step, gate::tick()) {
        IS_BUSY.store(true, Relaxed);
        return Some(&HEARD);
    }
    FULL.fetch_add(counts.into(), Relaxed);
    if slot == view_points::local_slot_now()
        && let Some(own) = take(name, step)
    {
        events(&own).for_each(|(_, event)| end(event));
    }
    Some(&HEARD)
}

/// Every PC after step `tick`, between two steps, with somebody in the slots `there`; `joins`: somebody comes.
pub(super) fn step(tick: u64, there: u32, joins: bool) {
    IS_ON.store(!joins && there.count_ones() > 1 && super::is_shared(), Relaxed);
    if joins {
        JOINED.store(tick, Relaxed);
    }
    if !IS_BUSY.load(Relaxed) {
        return;
    }
    for (at, own) in KEPT.iter().filter_map(|at| Some((at, at.get().filter(|own| !own.is_told)?))) {
        // What does not go now goes behind the next step.
        let is_told = news::send_first(core::iter::empty(), |out| {
            out.word(CODE);
            out.long(own.name.key);
            [own.name.again.into(), own.step].into_iter().for_each(|word| out.word(word));
        });
        at.set(Some(Kept { is_told, ..own }));
    }
    let is_look = tick.is_multiple_of(LOOKS);
    let fate = |own: &Said| {
        if joins {
            return Some(Fate::Lapsed);
        }
        let is_asked = is_look || own.is_whole(there);
        let whose = || leave::here(own.name.key).map_or(Whose::Gone, whose);
        is_asked.then(|| own.fate(tick, there, whose())).flatten()
    };
    let waits = ROOMS.settle(fate, |own, fate| settled(tick, &own, fate));
    IS_BUSY.store(waits || KEPT.iter().any(|at| at.get().is_some()), Relaxed);
}

/// Every PC in the same step: this becomes of what was `said`.
fn settled(tick: u64, said: &Said, fate: Fate) {
    let slot = view_points::local_slot_now();
    let step = said.steps.get((slot as usize).wrapping_sub(1)).copied().unwrap_or(0);
    let own = take(said.name, step);
    let all = || own.iter().flat_map(events);
    match fate {
        Fate::Heard => {
            let (first, last) = said.between();
            count(&SAID);
            ANEW.fetch_add(said.name.again.into(), Relaxed);
            APART.fetch_add((first != last).into(), Relaxed);
            LONGEST.fetch_max(tick.saturating_sub(first.into()), Relaxed);
            let what = said.name.key ^ u64::from(said.name.again);
            SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, tick, what, 0, 0, 0), Relaxed);
            MISSED.fetch_add(own.is_none().into(), Relaxed);
            travel::between_steps(|| all().for_each(post));
        }
        Fate::Told(owner) => {
            count(&OWNERS);
            // As if X4 had said it now: the script door keeps it back, and it is told (`events`, `happened`).
            all().for_each(|own| if owner == slot { post(own) } else { end(own.1) });
        }
        Fate::Lapsed => {
            count(&LAPSED);
            LAPSED_ROOM.store(said.name.key, Relaxed);
            LAPSED_WHO.store(said.who(), Relaxed);
            all().for_each(|(_, event)| end(event));
        }
    }
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_ry_said", SAID.load(Relaxed));
    row.hex64("sown_ry_sum", SUM.load(Relaxed));
    row.u64("sown_ry_apart", APART.load(Relaxed)).u64("sown_ry_longest", LONGEST.load(Relaxed));
    row.u64("sown_ry_owners", OWNERS.load(Relaxed)).u64("sown_ry_lapsed", LAPSED.load(Relaxed));
    row.hex64("sown_ry_lapsed_room", LAPSED_ROOM.load(Relaxed));
    row.u64("sown_ry_lapsed_who", LAPSED_WHO.load(Relaxed));
    row.u64("sown_ry_kept", KEPT_BACK.load(Relaxed)).u64("sown_ry_missed", MISSED.load(Relaxed));
    row.u64("sown_ry_full", FULL.load(Relaxed)).u64("sown_ry_nameless", NAMELESS.load(Relaxed));
    row.u64("sown_ry_nowhere", NOWHERE.load(Relaxed)).u64("sown_ry_anew", ANEW.load(Relaxed));
}

/// What C calls (determinism/navigation/nav_mesh/release.h).
mod to_c {
    x4::c_api_function! { [] x4sown room_ready(object: usize, event: usize) -> i32 =
    i32::from(super::keeps(x4::Address::new(object), x4::Address::new(event))) }
}
