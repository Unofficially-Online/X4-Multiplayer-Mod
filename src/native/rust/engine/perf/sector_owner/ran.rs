//! What a ship's people did since it crossed. Behind a crossing every PC works a ship out by itself, and `after` says some
//! steps later that it is not the same any more, but not why. MEASURED (near91-first, step 884): 33 steps behind its crossing
//! a miner got a new way on one PC alone, and no row said who gave it; the rows of draws stay silent about a script that
//! draws nothing.
//! So in the log of a test (check=true) each later reading of such a ship has one more line, `{` and its key: how many runs of
//! its people's scripts and orders to its autopilot there were since it crossed, one number of them all, and the first
//! `asks::NAMED` since the reading before, a word each (`word`): the steps since it crossed, whose script, how X4 came to it
//! and the action it went on at; for an order the code that carries it out. The first word two PCs do not share is the cause,
//! or right behind it. Only looked at, nothing is set.
//! Left out: what happens while the ship is in a sector with an owner, for that is one PC's own.
use x4::data::{ai_script_context, component, pathing_manager};
use x4::sync::X4Lock;
use x4::{Address, Cell, image, lockstep};

use super::asks::{self, NAMED};
use super::{after, hangs, hushed, leave, local, owner_now};
use crate::determinism::scripts::md::script_rng;

/// In the place of how X4 came to a script: an order to the autopilot.
const ORDER: u64 = 0xf;
/// In an order's table: what carries it out.
const CARRY: usize = 8;
/// Orders noted in one step at most.
const ORDERS: usize = 64;

/// What was seen of a ship.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Ran {
    /// Runs and orders since it crossed,
    pub(super) count: u32,
    /// one number of them, in their order,
    pub(super) sum: u64,
    /// and the first since the last reading: `named` of them.
    pub(super) first: [u64; NAMED],
    /// So many.
    pub(super) named: usize,
}

impl Ran {
    /// Nothing.
    pub(super) const NONE: Self = Self { count: 0, sum: 0, first: [0; NAMED], named: 0 };

    /// One more.
    pub(super) fn add(&mut self, word: u64) {
        self.count += 1;
        self.sum = lockstep::mix(self.sum ^ word);
        if let Some(place) = self.first.get_mut(self.named) {
            *place = word;
            self.named += 1;
        }
    }
}

/// Of each ship at its place in `after`.
static RAN: [Cell<Ran>; after::KEPT_MAX] = [const { Cell::new(Ran::NONE) }; after::KEPT_MAX];

/// The ship at `place` has crossed now.
pub(super) fn begin(place: usize) {
    RAN[place].set(Ran::NONE);
}

/// A run or an order as one word: from the left the steps since the crossing, the last digits of the script's number, how
/// X4 came to it, one digit, and the action.
pub(super) const fn word(steps: u32, script: u64, by: u64, what: u64) -> u64 {
    (steps as u64 & 0xffff) << 48
        | (script & 0xffff) << 32
        | (by & 0xf) << 28
        | (what ^ what >> 32) & 0x0fff_ffff
}

/// One more of the ship at `place`.
fn note(place: usize, word: u64) {
    let mut own = RAN[place].get();
    own.add(word);
    RAN[place].set(own);
}

/// On the frame thread: X4 begins the script `context`, 0: a mission's.
pub(super) fn script_begins(context: usize) {
    if context == 0 || !after::has_some() || owner_now(local::context_sector(context)) != 0 {
        return;
    }
    let entity = Address::new(context).offset(ai_script_context::ENTITY).read::<Address>();
    let ship = entity.and_then(hangs::ship_over);
    let key =
        ship.and_then(|ship| leave::key_of(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>()));
    let place = key.and_then(after::place_of);
    if let Some(((place, steps), [script, by, action])) = place.zip(script_rng::open_ai_action()) {
        note(place, word(steps, script, by, action));
    }
}

/// On the frame thread: X4 is about to carry out the orders that wait in `manager`.
pub(super) fn orders(manager: Address) {
    if !after::has_some() {
        return;
    }
    let ships: [u64; after::KEPT_MAX] = core::array::from_fn(after::runtime_at);
    let mut found = [(0usize, Address::NULL); ORDERS];
    let mut n = 0;
    let list = manager.offset(pathing_manager::ORDERS);
    X4Lock::at(manager.offset(pathing_manager::ORDER_LOCK)).plain(|| {
        let nodes = core::iter::successors(hushed::first_of(list), |&node| hushed::behind(list, node));
        for node in nodes.take(hushed::ENTRIES) {
            let ship = node.offset(hushed::SHIP).load_plain::<u64>();
            let order = node.offset(hushed::ORDER).load_plain::<Address>();
            let place = ships.iter().position(|&own| own == ship && own != 0);
            if let Some((place, to)) = place.filter(|_| !order.is_null()).zip(found.get_mut(n)) {
                *to = (place, order.load_plain::<Address>().offset(CARRY).load_plain::<Address>());
                n += 1;
            }
        }
    });
    for &(place, carries) in &found[..n] {
        note(place, word(after::steps_at(place), 0, ORDER, image::rva900_of(carries) as u64));
    }
}

/// Every PC in the same step: the ship `key` at `place` is read again.
pub(super) fn read(place: usize, key: u64) {
    let own = RAN[place].get();
    RAN[place].set(Ran { named: 0, ..own });
    asks::of_runs(key, own.count, own.sum, own.first, own.named);
}
