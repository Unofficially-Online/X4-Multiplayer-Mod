//! WHICH ORDER A CLICK MEANS. X4's map names an order of a ship by its place in the queue: "take the second one away". The
//! click is done on every PC some steps later, and X4 takes whatever stands at that place then (READING: RemoveOrder2,
//! 0x1fe9d0). An order that has ended in between moves all behind it one place up. In a sector with an owner orders end on
//! that PC alone: the second one in the map of a player elsewhere was another one there. And what a ship's pilot orders
//! himself has a number that no other PC knows.
//!
//! So a click carries, beside the place, the name of the order that stood there on the PC it was made on, and in its step
//! every PC looks for the order with that name (presentation/ui/replay/ui_replay/queue.h). When it is over the click does
//! nothing, on every PC that works the ship out.
//!
//! THE NAME is the order's number, when all PCs share that. An order that only the owner of its sector knows is named by the
//! number it has there with that PC's slot above it. The others learn the name with the order: from the lists the owner
//! tells (`order_lists`), and when the orders of a ship are made anew at a border or a hand-over (`orders::rebuild`). There
//! every PC gives it one shared number and notes what it was called until then, for a click that was made before that step
//! and is done behind it. What is noted so holds for some seconds and up to the next save, whichever ends first: whoever
//! joins behind the save has not heard of it.
//!
//! `sown_ow_named`: places that came with a name, `sown_ow_nobodys`: with none that anybody knows, both the same on every
//! PC. `sown_ow_gone`: clicks at an order that is over, on a PC that works the ship out: nothing was done. `sown_ow_moved`:
//! those that found it at another place than on the PC of the click. `sown_ow_unlisted`: a copy had no such order; its
//! owner's word counts. Not covered: X4's menu builds its rows from the queue and hears a click some tenths of a second
//! later by the row's place. When a list came in between the click means what stands there now, as in X4 alone when an order
//! ends in that time.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate};

use super::events::count;
use super::numbers::{self, OWN_FIRST};
use super::{Decides, PLAN, decides, local, orders, told};
use crate::determinism::attention::view_points;
use crate::determinism::creation::id_maps::x4_needs::{BANK_SLOTS, SLOT_BITS};

/// The slot of the PC whose own number it is stands from this bit of a name on. X4's number and how often it was given lie below.
const SLOT: u32 = 56;
/// The name of an order nobody else can be told of.
pub(super) const NOBODYS: u64 = u64::MAX;
/// Orders that got a shared number, at most: far more than do so in `HOLDS` steps.
pub(super) const MOST: usize = 1024;
/// So many steps they are known by the name before: far more than a click is on its way.
pub(super) const HOLDS: u64 = 250;

/// An order that got a shared number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Renamed {
    /// It.
    number: u64,
    /// What it was called before.
    name: u64,
    /// The step in which.
    step: u64,
}

/// What orders are called whose number says it only on some PCs, or only from some step on.
pub(super) struct Names<const OWN: usize, const NEW: usize> {
    /// By the number an order has on this PC alone: the whole number, and its name.
    own: [Cell<(u64, u64)>; OWN],
    /// Those that got a shared number, the newest in the place of the oldest: the same on every PC.
    new: [Cell<Renamed>; NEW],
    /// So many did.
    count: AtomicUsize,
}

impl<const OWN: usize, const NEW: usize> Names<OWN, NEW> {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            own: [const { Cell::new((0, 0)) }; OWN],
            new: [const { Cell::new(Renamed { number: 0, name: 0, step: 0 }) }; NEW],
            count: AtomicUsize::new(0),
        }
    }

    /// Where a number of this PC's own list has its place.
    fn place(&self, number: u64) -> Option<&Cell<(u64, u64)>> {
        let at = (number & ((1 << SLOT_BITS) - 1)).checked_sub(u64::from(OWN_FIRST))?;
        self.own.get(at as usize)
    }

    /// In step `step` an order that is called `name` has the number `number` on this PC.
    pub(super) fn note(&self, number: u64, name: u64, step: u64) {
        if name == 0 || name == number {
            return;
        }
        if numbers::is_own(number) {
            if let Some(own) = self.place(number) {
                own.set((number, name));
            }
            return;
        }
        let count = self.count.fetch_add(1, Relaxed);
        self.new[count % NEW].set(Renamed { number, name, step });
    }

    /// What the order with the number `number` is called; `own`: this PC's slot when an order of its own list is its own, 0:
    /// it is a copy's. None: nobody else knows.
    pub(super) fn name_of(&self, number: u64, own: u32) -> Option<u64> {
        if !numbers::is_own(number) {
            return Some(number);
        }
        let noted = self.place(number).map(Cell::get).filter(|&(whole, _)| whole == number);
        noted.map(|(_, name)| name).or_else(|| (own != 0).then(|| with_slot(number, own)))
    }

    /// The order with the shared number `number` was called `name` not long before step `step`.
    pub(super) fn was(&self, number: u64, name: u64, step: u64) -> bool {
        let count = self.count.load(Relaxed);
        let newest = (count.saturating_sub(NEW)..count).rev().map(|at| self.new[at % NEW].get());
        newest.take_while(|own| own.step + HOLDS >= step).any(|own| own.number == number && own.name == name)
    }

    /// Nothing got a shared number.
    pub(super) fn begin_anew(&self) {
        self.count.store(0, Relaxed);
    }

    /// Nothing is noted.
    fn forget(&self) {
        self.begin_anew();
        self.own.iter().for_each(|own| own.set((0, 0)));
    }
}

/// `number` of the own list of the PC of slot `slot`, as a name.
pub(super) const fn with_slot(number: u64, slot: u32) -> u64 {
    number | (slot as u64) << SLOT
}

/// `name` is that of an order which only one PC had when it got it.
pub(super) const fn has_slot(name: u64) -> bool {
    name >> SLOT != 0
}

/// They.
static NAMES: Names<{ BANK_SLOTS as usize }, MOST> = Names::new();
/// See above: `sown_ow_named`,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// `sown_ow_nobodys`,
static NOBODY: AtomicU64 = AtomicU64::new(0);
/// `sown_ow_gone`,
static GONE: AtomicU64 = AtomicU64::new(0);
/// `sown_ow_moved`
static MOVED: AtomicU64 = AtomicU64::new(0);
/// and `sown_ow_unlisted`.
static UNLISTED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    NAMES.forget();
    [&NAMED, &NOBODY, &GONE, &MOVED, &UNLISTED].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the step in which a save is made: a click made before it finds no order by the name it had before a hand-over.
pub(super) fn is_saved() {
    NAMES.begin_anew();
}

/// The name of an order of this PC's own ships with the number `number`, which only this PC knows, for the others.
pub(super) fn of_mine(number: u64) -> u64 {
    with_slot(number, view_points::local_slot_now())
}

/// What all PCs call `order` of a ship this PC works out.
pub(super) fn called_here(order: Address) -> u64 {
    let own = view_points::local_slot_now();
    NAMES.name_of(orders::number_here(order), own).unwrap_or(NOBODYS)
}

/// The order of `ship` that its owner calls `name`, one of its queue or what it does without one; None: this PC has none.
pub(super) fn find(ship: Address, name: u64) -> Option<Address> {
    let all = || orders::queue(ship).chain(orders::default_of(ship));
    let now = [view_points::local_slot_now().into(), gate::tick()];
    let place = place_in(&NAMES, || all().map(orders::number_here), name, now) as usize;
    all().nth(place.checked_sub(1)?)
}

/// An order that is called `name` was made here and got the number `number`.
pub(super) fn note(number: u64, name: u64) {
    NAMES.note(number, name, gate::tick());
}

/// This PC, or every PC, works out `ship`: what is done with its orders here counts.
fn is_worked_out(ship: Address) -> bool {
    decides(local::sector_key(ship.value())) != Decides::Elsewhere
}

/// Sectors have owners in this session, and `ctl` is a ship.
fn ship_of(ctl: u64) -> Option<Address> {
    PLAN.rule()?;
    told::ship_of(ctl)
}

/// A click of this PC's player at the order at the place `place`, from 1 on, of `ctl`: its name. 0: there is none at that
/// place, or no click needs one.
fn name_at(ctl: u64, place: u32) -> u64 {
    let Some(ship) = ship_of(ctl) else { return 0 };
    let at = (place as usize).checked_sub(1);
    let Some(order) = at.and_then(|at| orders::queue(ship).nth(at)) else { return 0 };
    let own = if is_worked_out(ship) { view_points::local_slot_now() } else { 0 };
    NAMES.name_of(orders::number_here(order), own).unwrap_or(NOBODYS)
}

/// The place, from 1 on, of the order called `name` among those with the numbers `all`; 0: none of them is. This PC's slot, and
/// the step it is.
pub(super) fn place_in<const OWN: usize, const NEW: usize, I: Iterator<Item = u64>>(
    names: &Names<OWN, NEW>,
    all: impl Fn() -> I,
    name: u64,
    [slot, step]: [u64; 2],
) -> u32 {
    let is = |number: u64| names.name_of(number, slot as u32) == Some(name);
    let was = |number: u64| has_slot(name) && names.was(number, name, step);
    let at = all().position(is).or_else(|| all().position(was));
    at.map_or(0, |at| at as u32 + 1)
}

/// Every PC in the step of that click: where the order `name` of `ctl` stands here, from 1 on; 0: it does not. It stood at the
/// place `place` on the PC of the click, 0: that is not known.
fn place_of(ctl: u64, name: u64, place: u32) -> u32 {
    count(&NAMED);
    if name == NOBODYS {
        count(&NOBODY);
        return 0;
    }
    let Some(ship) = ship_of(ctl) else { return 0 };
    let now = [view_points::local_slot_now().into(), gate::tick()];
    let here = place_in(&NAMES, || orders::queue(ship).map(orders::number_here), name, now);
    match (here, is_worked_out(ship)) {
        (0, true) => count(&GONE),
        (0, false) => count(&UNLISTED),
        (here, true) if place != 0 && here != place => count(&MOVED),
        _ => {}
    }
    here
}

/// For the clicks (presentation/ui/replay/ui_replay/queue.h).
mod ffi {
    x4::c_api_function! { [] x4sown order_name(ctl: u64, place: u32) -> u64 = super::name_at(ctl, place) }
    x4::c_api_function! { [] x4sown order_place(ctl: u64, name: u64, place: u32) -> u32 =
    super::place_of(ctl, name, place) }
}

/// The part of the `PERF_HANDS` row.
pub(super) fn player_fields(row: &mut Row<'_>) {
    row.u64("sown_ow_named", NAMED.load(Relaxed));
    row.u64("sown_ow_nobodys", NOBODY.load(Relaxed));
    row.u64("sown_ow_gone", GONE.load(Relaxed));
    row.u64("sown_ow_moved", MOVED.load(Relaxed));
    row.u64("sown_ow_unlisted", UNLISTED.load(Relaxed));
}
