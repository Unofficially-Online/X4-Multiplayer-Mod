//! X4 looks once a minute, in its player's Move, for fleets that wait for ships to be rebuilt, and tells the scripts.
//! A PC does not run every player's Move (dynamic sector loading), and a late joiner's minute starts at its own join,
//! so the scripts heard of a fleet at another step on every PC. Here the look belongs to the session's step: every
//! company once, on every PC, in one order; the Moves' own look is held off meanwhile (`holds`).
//!
//! X4's own function tells the scripts, for one fleet, inside the scope and the company of its owner: X4's player for
//! its company, then the first player of every other one (in the Move the company was always X4's player's, so a fleet
//! of another player's own company was never rebuilt). Frame thread, at the step's start, no scope open.
//!
//! Limit: the minute is one of steps, not of game time: under SETA a fleet is looked at once per real minute.
use x4::c::Opaque;
use x4::{Address, AtomicU64, Cell, Ordering::Relaxed, Row, image};

use super::c_api;
use super::state::STATE;
use super::types::STAND_IN_TAG;
use crate::players::slots::pilot_slots::c_api as slots;

/// Steps between two looks (a minute at 30 a second), and the step of the first.
const PERIOD: u64 = 1800;
/// Not a step of the slots' other passes (every 30th + 13).
const PHASE: u64 = 900;
/// Seconds the Moves' own look is held off, anew at each Move: X4's goes on by itself after the session.
pub(super) const HOLD: f64 = 60.0;
/// The last slot.
const LAST_SLOT: u32 = 8;
/// The keys' tag of the slots' looks (`STAND_IN_TAG` + a table index is a Move's).
const LOOK_TAG: u64 = STAND_IN_TAG | 0x1_0000;

/// X4's look in the Move, `mov r14, [records]`: it lies in the block that the module's pins hash (PT_CHECK).
const RECORDS: (u32, [u8; 3]) = (0x71_3370, [0x4c, 0x8b, 0x35]);
/// The call of the function for one of them, in the same block.
const ASK: (u32, [u8; 1]) = (0x71_3384, [0xe8]);

/// X4's function: tells the scripts when a ship of this fleet waits and nobody builds it yet.
type AskFn = extern "C" fn(Address);

/// X4's map of the fleets: the head, then nodes of it.
mod node {
    /// Of a node: its parent; the least one's in the head is the head.
    pub(super) const PARENT: usize = 0;
    /// Smaller keys; in the head the root.
    pub(super) const LEFT: usize = 8;
    /// Greater keys.
    pub(super) const RIGHT: usize = 0x10;
    /// The leader's runtime ID; in the head the least node.
    pub(super) const KEY: usize = 0x20;
    /// The fleet: leader, company, ships; in the head the number of nodes.
    pub(super) const FLEET: usize = 0x28;
    /// Its company.
    pub(super) const COMPANY: usize = FLEET + 8;
    /// Its fleet units, from and to: most fleets have none, and X4's function does nothing for those.
    pub(super) const UNITS: [usize; 2] = [FLEET + 0x10, FLEET + 0x18];
}

/// The step of the last pass, 0 none.
static LIVE: AtomicU64 = AtomicU64::new(0);
/// Looks, fleets asked for, scopes or companies refused, leaders without a portable ID.
static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Of the last look that found a fleet: its step and the sum of its keys (equal on every PC).
static LAST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The company looked at.
static COMPANY: Cell<Address> = Cell::new(Address::NULL);

/// A pointer field.
pub(super) fn at(node: Address, field: usize) -> Address {
    node.offset(field).load_plain::<Address>()
}

/// The node after `node` in the keys' order; the head after the last one.
fn next(node: Address) -> Address {
    let mut on = at(node, node::RIGHT);
    if on.is_null() {
        let (mut from, mut up) = (node, at(node, node::PARENT));
        while at(up, node::LEFT) != from {
            (from, up) = (up, at(up, node::PARENT));
        }
        return up;
    }
    while !at(on, node::LEFT).is_null() {
        on = at(on, node::LEFT);
    }
    on
}

/// The nodes of `company`'s fleets with fleet units, in X4's order.
fn fleets(head: Address, company: Address) -> impl Iterator<Item = Address> {
    let mut left = head.offset(node::FLEET).load_plain::<usize>();
    let mut node = at(head, node::KEY);
    core::iter::from_fn(move || {
        let this = node;
        if left == 0 || this == head {
            return None;
        }
        left -= 1;
        node = next(this);
        Some(this)
    })
    .filter(move |&node| {
        at(node, node::COMPANY) == company && at(node, node::UNITS[0]) != at(node, node::UNITS[1])
    })
}

/// The company's first fleet behind `last` in the order of its leaders (portable ID, runtime ID), and that leader. X4's
/// order is that of the runtime IDs, which a late joiner has others of. Asked anew for each fleet, there are few: a
/// script may have ended any of them.
fn following(
    head: Address,
    company: Address,
    last: (u64, u64),
    portable: impl Fn(u64) -> u64,
) -> Option<((u64, u64), Address)> {
    fleets(head, company)
        .map(|node| {
            let leader = node.offset(node::KEY).load_plain::<u64>();
            ((portable(leader), leader), node.offset(node::FLEET))
        })
        .filter(|&(leader, _)| leader > last)
        .min_by_key(|&(leader, _)| leader)
}

/// The address a four-byte displacement behind `code` leads to, when X4's bytes there are `code`.
pub(super) fn target(code: (u32, &[u8])) -> Option<Address> {
    if !image::mapped(code.0) || !image::bytes_are(code.0, code.1) {
        return None;
    }
    let field = image::address(code.0).offset(code.1.len());
    let rel = field.load_plain::<i32>() as isize;
    Some(Address::new(field.offset(4).value().wrapping_add_signed(rel)))
}

/// X4's map and function.
fn x4s() -> Option<(Address, AskFn)> {
    let head = target((RECORDS.0, &RECORDS.1))?.load_plain::<Address>();
    let ask = target((ASK.0, &ASK.1))?.as_c_fn::<AskFn>()?;
    (!head.is_null()).then_some((head, ask))
}

/// Every fleet of `COMPANY` with fleet units. Runs as a player's Move does: its draws are the player's of this step.
extern "C" fn look(_player: Opaque) {
    let Some((head, ask)) = x4s() else { return };
    let (mut last, mut sum) = ((0, 0), 0u64);
    while let Some((leader, fleet)) = following(head, COMPANY.get(), last, c_api::portable_id) {
        COUNTS[1].fetch_add(1, Relaxed);
        COUNTS[3].fetch_add(u64::from(leader.0 == 0), Relaxed);
        sum = sum.rotate_left(7) ^ leader.0;
        ask(fleet);
        last = leader;
    }
    LAST[1].store(LAST[1].load(Relaxed).rotate_left(13) ^ sum, Relaxed);
}

/// Who looks for which company (null: nobody, at that slot): X4's player for its own, then the first slot of every
/// other one.
fn lookers(mut companies: [Address; LAST_SLOT as usize]) -> [Address; LAST_SLOT as usize] {
    for i in 1..companies.len() {
        if companies[..i].contains(&companies[i]) {
            companies[i] = Address::NULL;
        }
    }
    companies
}

/// Every step of a session with slots, on the frame thread.
pub fn pass(step: u64) {
    if !STATE.installed.is_set() {
        return;
    }
    let Some((head, _)) = x4s() else { return }; // then the Moves look, as before
    LIVE.store(step, Relaxed);
    if step % PERIOD != PHASE {
        return;
    }
    if slots::scope_slot() != 0 || slots::presentation_open() != 0 {
        COUNTS[2].fetch_add(1, Relaxed); // never at a step's start: another PC would look
        return;
    }
    COUNTS[0].fetch_add(1, Relaxed);
    let player = |k: u32| {
        if k == 1 { slots::canonical_player() } else { c_api::slot_player(k) }
    };
    let companies = core::array::from_fn(|i| match i as u32 + 1 {
        k if player(k).is_null() => Address::NULL,
        1 => c_api::player_faction(),
        k => c_api::slot_faction(k),
    });
    let mut found = false;
    for (k, company) in (1..=LAST_SLOT).zip(lookers(companies)) {
        if company.is_null() || fleets(head, company).next().is_none() {
            continue;
        }
        if !found {
            LAST[0].store(step, Relaxed);
            LAST[1].store(0, Relaxed);
        }
        found = true;
        let entered = k == 1 || c_api::scope_enter(k) != 0;
        if !entered {
            COUNTS[2].fetch_add(1, Relaxed);
            continue;
        }
        let lent = k != 1 && c_api::faction_enter(k) != 0;
        COUNTS[2].fetch_add(u64::from(k != 1 && !lent), Relaxed); // X4 only logs these fleets then
        COMPANY.set(company);
        c_api::move_keyed(look, Opaque::of_value(player(k).value()), LOOK_TAG | u64::from(k));
        if lent {
            c_api::faction_leave(k);
        }
        if k != 1 {
            c_api::scope_leave(k);
        }
    }
}

/// The session looks, so the Moves' own look is held off.
pub(super) fn holds(step: u64) -> bool {
    let live = LIVE.load(Relaxed);
    live != 0 && live.abs_diff(step) <= 1
}

/// A new session.
pub(super) fn clear() {
    for value in COUNTS.iter().chain(&LAST).chain([&LIVE]) {
        value.store(0, Relaxed);
    }
}

/// Fields of the module's row, once a session looked.
pub(super) fn fields(row: &mut Row<'_>) {
    if LIVE.load(Relaxed) != 0 {
        written(row);
    }
}

pub(super) fn written(row: &mut Row<'_>) {
    for (name, count) in
        ["fleet_looks", "fleet_asked", "fleet_refused", "fleet_unkeyed"].into_iter().zip(&COUNTS)
    {
        row.u64(name, count.load(Relaxed));
    }
    row.u64("fleet_at", LAST[0].load(Relaxed));
    row.hex64("fleet_sum", LAST[1].load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map as X4 has it, nine words a node, node 0 the head.
    struct Map([[usize; 9]; 8]);

    impl Map {
        fn node(&self, i: usize) -> Address {
            Address::new(self.0[i].as_ptr() as usize)
        }

        /// Keys 10, 20 .. 70 as a full tree of three levels, companies 1 and 2 by turns.
        fn fill(&mut self) -> Address {
            let at = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| self.node(i).value());
            let or_none = |i: usize| if i == 0 { 0 } else { at[i] };
            let links = [
                (4, 0, 2, 6),
                (2, 4, 1, 3),
                (6, 4, 5, 7),
                (1, 2, 0, 0),
                (3, 2, 0, 0),
                (5, 6, 0, 0),
                (7, 6, 0, 0),
            ];
            for (i, up, left, right) in links {
                self.0[i] = [at[up], or_none(left), or_none(right), 0, i * 10, i * 10, 1 + i % 2, 0, 8];
            }
            self.0[0] = [0, at[4], 0, 0, at[1], 7, 0, 0, 0];
            Address::new(at[0])
        }
    }

    #[test]
    fn a_companys_fleets_are_found_in_x4s_map() {
        let mut map = Map([[0; 9]; 8]);
        let head = map.fill();
        let keys = |company| fleets(head, Address::new(company)).map(|node| at(node, node::KEY).value());
        assert!(keys(1).eq([20, 40, 60]));
        assert!(keys(2).eq([10, 30, 50, 70]));
        assert!(keys(3).eq([]));
        map.0[3][8] = 0; // no units
        assert!(keys(2).eq([10, 50, 70]));
        map.0[0] = [0, 0, 0, 0, head.value(), 0, 0, 0, 0]; // none at all
        assert!(keys(1).eq([]));
    }

    /// The order is that of the portable IDs, which X4's (the runtime IDs') is not; one without comes first.
    #[test]
    fn the_order_is_every_pcs() {
        let mut map = Map([[0; 9]; 8]);
        let head = map.fill();
        let portable = |leader: u64| if leader == 50 { 0 } else { 100 - leader };
        let mut last = (0, 0);
        for leader in [50, 70, 30, 10] {
            let (key, fleet) = following(head, Address::new(2), last, portable).expect("one more");
            assert_eq!((key, at(fleet, 0).value()), ((portable(leader), leader), leader as usize));
            last = key;
        }
        assert!(following(head, Address::new(2), last, portable).is_none());
    }

    /// Players of one company share one look, X4's player's when it is one of them.
    #[test]
    fn every_company_is_looked_at_once() {
        let of = |companies: [usize; 8]| lookers(companies.map(Address::new)).map(Address::value);
        assert_eq!(of([5, 5, 5, 0, 0, 0, 0, 0]), [5, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(of([5, 6, 5, 6, 0, 7, 7, 0]), [5, 6, 0, 0, 0, 7, 0, 0]);
    }

    /// The Moves' own look is held only while the session looks.
    #[test]
    fn the_moves_look_again_after_the_session() {
        assert!(!holds(0) && !holds(1));
        LIVE.store(100, Relaxed);
        assert!(holds(100) && holds(101) && !holds(102));
        clear();
        assert!(!holds(100));
    }
}
