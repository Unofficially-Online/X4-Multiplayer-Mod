//! Who is awake again because X4 wrote its flight parameters.
//!
//! An Agent holds its ship's flight parameters three times: a slot by bank and its own copy. X4 writes the slot of the
//! bank the next pass reads, with the time and without an order; that pass's visit takes a newer slot into the own
//! copy (`path_pass::agent_sync`). A sleeper would fly on with the old ones, past its next turn when that reads the
//! other bank. X4 writes a slot in four ways:
//! - every 8 seconds or so by an event of the ship (OnUpdateEngineParameters 0xea1d70): its call is ours;
//! - every second or two in the Move of a ship that has it on (0xea77f0): `nav`'s wrapper of the Move tells;
//! - in the controller's functions 25 and 26 (set, clear): their entries in its table are ours;
//! - when the ship comes into another place (function 36), always with an order: `wake` sees that.
//!
//! A pass reads one bank while everybody writes the other. So there is one list by bank, and nobody writes the one a
//! pass takes.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{navigation_controller, pathing_manager};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, Site, Stub};
use x4::{Address, Cell, Row, image};

use crate::determinism::navigation::nav;
use crate::perf::sector_owner::{able, works};

/// X4's refresh(controller, slot, sizes only).
const REFRESH: u32 = 0x00ea_1e80;
/// Its call in the event's listener.
static CALL: facts::Site = facts::Site::new(0x00ea_1d9a, &[], None, REFRESH, SiteKind::Call, 0);
/// The refresh.
type Refresh = extern "C" fn(usize, usize, u8);
/// The controller's functions that write 32 bytes of a slot themselves: the place in its table, X4's code.
const ENTRIES: [(u32, u32); 2] = [(25, 0x00ea_9740), (26, 0x00ea_9800)];
/// One of them: the controller, what to set.
type Set = extern "C" fn(usize, usize);
/// Our jump's bytes.
const PAGE: usize = 4096;
/// The most ships kept by bank; more: every ship is awake.
const KEPT: usize = 8192;

/// The listener's call, patched.
static SITE: Site = Site::new();
/// Its jump to `refresh` (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);
/// The call and the entries are ours.
static OURS: AtomicU32 = AtomicU32::new(0);
/// `arm` ran: there may be something to put back.
static TRIED: AtomicU32 = AtomicU32::new(0);
/// By bank: the ships whose slot was written since a pass read it (more than `KEPT`: some are lost).
static N: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// Their Agents.
static AT: [Cell<[usize; KEPT]>; 2] = [const { Cell::new([0; KEPT]) }; 2];
/// Slots written.
static WRITTEN: AtomicU64 = AtomicU64::new(0);

/// `agent`'s slot of bank `bank` was written.
fn list(bank: u32, agent: Address) {
    let bank = (bank & 1) as usize;
    let i = N[bank].fetch_add(1, Relaxed) as usize;
    if i < KEPT {
        AT[bank].set_at(i, agent.value());
    }
}

/// Any thread of the step: X4 wrote the slot of `controller`'s ship that the next pass reads.
fn written(controller: Address) {
    let agent = controller.offset(navigation_controller::AGENT).load_plain::<Address>();
    if agent.is_null() {
        return;
    }
    WRITTEN.fetch_add(1, Relaxed);
    works::seen(controller, false);
    list(image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_WRITE), agent);
}

/// The pathing thread, before a pass: the ships listed for the bank it reads, each to `each`, and the list is empty.
/// False: they were too many.
pub(super) fn take(each: impl FnMut(Address)) -> bool {
    OURS.load(Relaxed) == 0
        || take_from(image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_READ), each)
}

/// The list of bank `bank`.
fn take_from(bank: u32, each: impl FnMut(Address)) -> bool {
    let bank = (bank & 1) as usize;
    let n = N[bank].swap(0, Relaxed) as usize;
    (0..n.min(KEPT)).map(|i| Address::new(AT[bank].at(i))).for_each(each);
    n <= KEPT
}

/// The time of `controller`'s next refresh in its Move.
fn due(controller: Address) -> u64 {
    controller.offset(navigation_controller::PARAMS_DUE).load_plain::<u64>()
}

/// `nav`'s wrapper, before X4's Move of `controller`: what `after_move` compares (None: nobody asks).
#[inline]
pub(crate) fn before_move(controller: Address) -> Option<u64> {
    (OURS.load(Relaxed) != 0).then(|| due(controller))
}

/// After it: a refresh always sets a later time for the next one.
#[inline]
pub(crate) fn after_move(controller: Address, before: Option<u64>) {
    if before.is_some_and(|before| before != due(controller)) {
        written(controller);
    }
}

/// In the place of the listener's call. While the ship's sector is handed over X4 is not to work it out (`able`): nothing is written.
extern "C" fn refresh(controller: usize, slot: usize, sizes: u8) {
    if able::is_spared(Address::new(controller)) {
        works::seen(Address::new(controller), true);
        return;
    }
    if let Some(own) = image::address(REFRESH).as_c_fn::<Refresh>() {
        own(controller, slot, sizes);
    }
    written(Address::new(controller));
}

/// X4's own function `n` of `ENTRIES`, then the ship is listed.
fn own_then_list(n: usize, controller: usize, to: usize) {
    if let Some(own) = image::address(ENTRIES[n].1).as_c_fn::<Set>() {
        own(controller, to);
    }
    written(Address::new(controller));
}

/// In the place of function 25.
extern "C" fn set(controller: usize, to: usize) {
    own_then_list(0, controller, to);
}

/// In the place of function 26.
extern "C" fn clear(controller: usize, to: usize) {
    own_then_list(1, controller, to);
}

/// The table's entry `n` of `ENTRIES`, X4's function and ours.
fn entry(n: usize) -> [Address; 3] {
    let (slot, own) = ENTRIES[n];
    let ours = if n == 0 { Code::of(set as Set) } else { Code::of(clear as Set) };
    [
        image::address(navigation_controller::global::VTABLE.rva + slot * size_of::<usize>() as u32),
        image::address(own),
        ours.address(),
    ]
}

/// The listener's call goes to `refresh` through a jump of ours.
fn call() -> bool {
    if SITE.installed() {
        return true;
    }
    let code = Code::of(refresh as Refresh);
    SITE.aim_call(&CALL, c"v3_register", None);
    let stub = STUB.get().or_else(|| Stub::near(&CALL, code, |start| SITE.reaches(start)));
    let Some(stub) = stub else { return false };
    STUB.set(Some(stub));
    SITE.aim_call(&CALL, c"v3_register", Some(stub.code()));
    SITE.reaches(stub.code()) && SITE.install()
}

/// Everything ours, once a session (frame thread). False: something was not X4's; `restore` puts the rest back.
pub(super) fn arm() -> bool {
    TRIED.store(1, Relaxed);
    let entries = || {
        (0..ENTRIES.len()).all(|n| {
            let [at, own, ours] = entry(n);
            at.load_plain::<Address>() == ours || patch::swap_entry(at, own, ours)
        })
    };
    let taken = nav::wraps() && call() && entries();
    for n in &N {
        n.store(0, Relaxed);
    }
    OURS.store(u32::from(taken), Relaxed);
    taken
}

/// All of it is still ours, and the Move is still wrapped.
pub(super) fn owned() -> bool {
    OURS.load(Relaxed) != 0
        && nav::wraps()
        && SITE.owned()
        && (0..ENTRIES.len()).all(|n| {
            let [at, _, ours] = entry(n);
            at.load_plain::<Address>() == ours
        })
}

/// X4's call and entries back where ours are; false: one did not go back.
pub(super) fn restore() -> bool {
    OURS.store(0, Relaxed);
    if TRIED.swap(0, Relaxed) == 0 {
        return true;
    }
    let call = !SITE.installed() || SITE.restore();
    (0..ENTRIES.len()).fold(call, |back, n| {
        let [at, own, ours] = entry(n);
        (at.load_plain::<Address>() != ours || patch::swap_entry(at, ours, own)) && back
    })
}

/// The status row's field.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("v3_params", WRITTEN.load(Relaxed));
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::*;

    /// The ships taken for bank `bank`, and whether they were all.
    fn taken(bank: u32) -> (Vec<usize>, bool) {
        let mut ships = Vec::new();
        let all = take_from(bank, |ship| ships.push(ship.value()));
        (ships, all)
    }

    /// A pass takes the ships of the bank it reads, once; those written meanwhile are the next one's. Too many: said.
    #[test]
    fn a_pass_takes_the_ships_of_its_bank() {
        list(0, Address::new(0x100));
        list(1, Address::new(0x200));
        list(0, Address::new(0x300));
        assert_eq!(taken(0), (std::vec![0x100, 0x300], true));
        assert_eq!(taken(0), (Vec::new(), true));
        assert_eq!(taken(1), (std::vec![0x200], true));
        for i in 0..=KEPT {
            list(1, Address::new(i));
        }
        let (ships, all) = taken(1);
        assert!(ships.len() == KEPT && !all);
        assert_eq!(taken(1), (Vec::new(), true));
    }
}
