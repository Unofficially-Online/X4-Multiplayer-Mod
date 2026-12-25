//! The orders the frame thread gives to ships while the pathing pass runs, kept and posted behind the pass's own
//! (X4MP_V3_SCRIPTS, X4MP_PIPE_PATH). X4's pathing manager has one list of orders for all ships and carries it out at the
//! next swap in the order of posting. The pass posts too: a ship's flight model when its autopilot begins or ends a
//! course, a stop to the wingmen, the place of a formation. X4's scripts post for the same ships (a new course, a flight
//! model, a stop), and the last word counts. In X4 the pass is over before the scripts begin, so theirs stand behind the
//! pass's; beside the pass a clock would decide, and a ship would fly on with another flight model on one PC.
//! X4's function that takes an order is ours at its entry: on the frame thread, from the release to the join, the order is
//! kept; at the join, the pass's token taken, all kept ones go to X4's in the order they came. Whether the pass was over
//! by then plays no part. Nobody reads the list before the swap. On any other thread, and with no pass due, X4's own runs.
//!
//! PATH_PARALLEL row: pipe_orders kept, pipe_orders_posted (the same number at a row's time), pipe_orders_pass the pass's
//! own, pipe_orders_full times the place was full (the pass is waited for then, and all goes on in order),
//! pipe_orders_crossed the kept ones whose ship had an order of the same pass: where the order in the list decides.
//! pipe_orders_last= the last of those, tick:ship's runtime ID:kind of the pass's order/of the kept one (the order's
//! table of functions, its 9.00 RVA: two about the flight model are what a clock must not put in order).
use core::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::pathing_manager;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, CodePage, Site};
use x4::{Address, Cell, Row, gate, image};

use super::writers;
use crate::determinism::navigation::path_parallel::posts_keep;

/// AddOrder(manager, ship's runtime ID, order).
type AddOrder = extern "C" fn(usize, usize, usize) -> usize;
/// A jump to ours and the way back into X4's.
type Page = CodePage<4096>;
/// The way back's place in it.
const BACK: u32 = 32;
/// PathingManager::AddOrder: its first instruction (`mov [rsp+0x10], rbx`).
static ENTRY: facts::Site = facts::Site::new(
    0x00ea_cd40,
    &[0x48, 0x89, 0x5c, 0x24, 0x10],
    Some(&pathing_manager::proposed::function::ADD_ORDER),
    0,
    SiteKind::Entry,
    0,
);
/// Orders kept in one pass; the busiest step has some dozens.
const PLACES: usize = 1024;
/// Ships of the pass's orders remembered for `pipe_orders_crossed` (a power of two).
const SHIPS: usize = 2048;
/// Crossings shown in the row.
const SHOWN: usize = 8;

/// The entry in X4's code.
static SITE: Site = Site::new();
/// The page, made once a game.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// The kept orders.
static KEPT: Kept<PLACES> = Kept::new();
/// The pass's orders: at the ship's place, the step (high half) and the ship.
static PASS: [AtomicU64; SHIPS] = [const { AtomicU64::new(0) }; SHIPS];
/// The kind of the order at the same place.
static PASS_KIND: [AtomicU32; SHIPS] = [const { AtomicU32::new(0) }; SHIPS];
/// Orders kept.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// Kept orders given to X4.
static POSTED: AtomicU64 = AtomicU64::new(0);
/// The pass's own.
static OF_PASS: AtomicU64 = AtomicU64::new(0);
/// Times the place was full.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Kept orders for a ship of the pass's.
static CROSSED: AtomicU64 = AtomicU64::new(0);
/// The last of them, as in `PASS`.
static LAST: [AtomicU64; SHOWN] = [const { AtomicU64::new(0) }; SHOWN];
/// Their two kinds: the pass's order (high half), the kept one.
static LAST_KINDS: [AtomicU64; SHOWN] = [const { AtomicU64::new(0) }; SHOWN];

/// One order as X4's function gets it: the manager, the ship's runtime ID, the order.
type Order = [usize; 3];

/// Orders in the order they came. One thread keeps and drains: the frame thread.
struct Kept<const N: usize> {
    /// How many.
    count: AtomicUsize,
    /// They.
    orders: [[AtomicUsize; 3]; N],
}

impl<const N: usize> Kept<N> {
    /// None.
    const fn new() -> Self {
        Self { count: AtomicUsize::new(0), orders: [const { [const { AtomicUsize::new(0) }; 3] }; N] }
    }

    /// One more behind the others; false: no place left, nothing kept.
    fn keep(&self, order: Order) -> bool {
        let at = self.count.load(Relaxed);
        let Some(place) = self.orders.get(at) else { return false };
        for (word, value) in place.iter().zip(order) {
            word.store(value, Relaxed);
        }
        self.count.store(at + 1, Release);
        true
    }

    /// All of them to `post`, first to last; none is left. How many.
    fn drain(&self, mut post: impl FnMut(Order)) -> usize {
        let count = self.count.swap(0, Acquire).min(N);
        for place in &self.orders[..count] {
            post(place.each_ref().map(|word| word.load(Relaxed)));
        }
        count
    }
}

/// A ship in a step.
fn ship(tick: u64, id: usize) -> u64 {
    (tick << 32) | (id as u64 & 0xffff_ffff)
}

/// The ship's place among the pass's.
fn place(id: usize) -> &'static AtomicU64 {
    &PASS[id & (SHIPS - 1)]
}

/// What an order is, before X4 owns it: the 9.00 RVA of its table of functions; 0 for none.
fn kind(order: usize) -> u32 {
    if order == 0 { 0 } else { image::rva900_of(Address::new(order).load_plain::<Address>()) as u32 }
}

/// X4's own, past our jump.
fn x4_add_order([manager, id, order]: Order) -> usize {
    let own = PAGE.get().and_then(|page| page.address_at(BACK)).and_then(|at| at.as_c_fn::<AddOrder>());
    own.map_or(0, |own| own(manager, id, order))
}

/// In X4's place, any thread: kept on the frame thread while a pass is due, else X4's own.
extern "C" fn add_order(manager: usize, id: usize, order: usize) -> usize {
    let order = [manager, id, order];
    if !gate::on_frame_thread() || posts_keep::inside() {
        // the pass's, counted from its release to its join: `due` ends before the wait for its last ones
        if super::keeping() {
            OF_PASS.fetch_add(1, Relaxed);
            PASS_KIND[id & (SHIPS - 1)].store(kind(order[2]), Relaxed);
            place(id).store(ship(gate::tick(), id), Relaxed);
        }
    } else if super::due() {
        if KEPT.keep(order) {
            TAKEN.fetch_add(1, Relaxed);
            return 0;
        }
        // full: with the pass over nothing of its own can come any more, so X4's list is in order again
        FULL.fetch_add(1, Relaxed);
        writers::wait_for_pass();
        publish();
    }
    x4_add_order(order)
}

/// At the join, the pass's token taken (frame thread): the kept orders to X4's list, behind the pass's.
pub(super) fn publish() {
    let tick = gate::tick();
    let count = KEPT.drain(|order| {
        let ship = ship(tick, order[1]);
        if place(order[1]).load(Relaxed) == ship {
            let n = CROSSED.fetch_add(1, Relaxed) as usize % SHOWN;
            let of_pass = u64::from(PASS_KIND[order[1] & (SHIPS - 1)].load(Relaxed));
            LAST[n].store(ship, Relaxed);
            LAST_KINDS[n].store((of_pass << 32) | u64::from(kind(order[2])), Relaxed);
        }
        x4_add_order(order);
    });
    POSTED.fetch_add(count as u64, Relaxed);
}

/// The jump from X4's entry to the page, and the page's two pieces.
fn prepare() -> Option<Page> {
    if !image::mapped(ENTRY.rva) {
        return None;
    }
    let page = Page::near(&ENTRY, |page| {
        SITE.aim_entry(&ENTRY, c"pipe_path", page.address_at(0));
        SITE.aimed()
    })?;
    let head = ENTRY.original();
    let back = image::address(ENTRY.rva).offset(head.len());
    let code = Code::of::<AddOrder>(add_order);
    page.write(|writer| writer.jump(0, code) && writer.trampoline(BACK, head, back)).then_some(page)
}

/// The entry ours, or X4's again, with every other thread standing still.
fn swap(on: bool) -> bool {
    if SITE.installed() == on {
        return true;
    }
    let Some(frozen) = patch::freeze() else { return false };
    let done = if on { SITE.install() } else { SITE.restore() };
    frozen.thaw();
    done
}

/// At the arm of modes 2 and up. False: refused, X4's entry stands.
pub(super) fn arm() -> bool {
    for counter in [&TAKEN, &POSTED, &OF_PASS, &FULL, &CROSSED].into_iter().chain(&LAST).chain(&PASS) {
        counter.store(0, Relaxed);
    }
    let page = PAGE.get().or_else(prepare);
    PAGE.set(page);
    page.is_some() && swap(true)
}

/// At the stop, no join due any more: what a failed join left goes to X4, then its entry is X4's again. False: someone
/// else changed it.
pub(super) fn restore() -> bool {
    publish();
    swap(false)
}

/// Not installed, or still ours (the tick check).
pub(super) fn owned() -> bool {
    !SITE.installed() || SITE.owned()
}

/// The pipe_orders* fields.
pub(super) fn status(row: &mut Row<'_>) {
    for (key, value) in [
        ("pipe_orders", &TAKEN),
        ("pipe_orders_posted", &POSTED),
        ("pipe_orders_pass", &OF_PASS),
        ("pipe_orders_full", &FULL),
        ("pipe_orders_crossed", &CROSSED),
    ] {
        row.u64(key, value.load(Relaxed));
    }
    row.key("pipe_orders_last");
    let crossed = CROSSED.load(Relaxed) as usize;
    for n in crossed.saturating_sub(SHOWN)..crossed {
        let (ship, kinds) = (LAST[n % SHOWN].load(Relaxed), LAST_KINDS[n % SHOWN].load(Relaxed));
        row.append_u64(ship >> 32).append_text(":");
        row.append_hex_u64_digits(ship & 0xffff_ffff, 5).append_text(":");
        row.append_hex_u64_digits(kinds >> 32, 7).append_text("/");
        row.append_hex_u64_digits(kinds & 0xffff_ffff, 7).append_text(",");
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::{vec, vec::Vec};

    use super::*;

    /// First come, first posted; a drained list starts anew.
    #[test]
    fn kept_orders_come_out_as_they_came() {
        let kept = Kept::<4>::new();
        let mut list = vec![[0, 7, 1]]; // the pass's, already in X4's list
        for order in [[0, 7, 2], [0, 5, 3], [0, 7, 4]] {
            assert!(kept.keep(order));
        }
        assert_eq!(kept.drain(|order| list.push(order)), 3);
        assert_eq!(list, [[0, 7, 1], [0, 7, 2], [0, 5, 3], [0, 7, 4]]);
        assert_eq!(kept.drain(|_| panic!("posted twice")), 0);
        assert!(kept.keep([0, 9, 5]));
        assert_eq!(kept.drain(|order| list.push(order)), 1);
        assert_eq!(list.last(), Some(&[0, 9, 5]));
    }

    /// A full list refuses and loses nothing; after a drain it takes orders again.
    #[test]
    fn a_full_list_refuses() {
        let kept = Kept::<2>::new();
        assert!(kept.keep([0, 1, 1]) && kept.keep([0, 1, 2]) && !kept.keep([0, 1, 3]));
        let mut list = Vec::new();
        assert_eq!(kept.drain(|order| list.push(order[2])), 2);
        list.push(3); // the refused one goes on by itself, behind them
        assert!(kept.keep([0, 1, 4]));
        kept.drain(|order| list.push(order[2]));
        assert_eq!(list, [1, 2, 3, 4]);
    }

    /// A ship is itself only in its step.
    #[test]
    fn a_ship_belongs_to_a_step() {
        assert_ne!(ship(7, 0x21ead), ship(8, 0x21ead));
        assert_eq!(ship(7, 0x21ead) >> 32, 7);
        assert_eq!(ship(7, 0x21ead) & 0xffff_ffff, 0x21ead);
    }
}
