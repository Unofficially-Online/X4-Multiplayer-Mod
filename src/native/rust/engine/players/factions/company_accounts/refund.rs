//! What a player of a company of their own gave for a ship or a refit comes back when X4 takes the order back.
//! X4 has one function for that (0x43a080), and it gives back only what its one player faction paid. A cancel in a menu runs in
//! the name of the player who pressed it and is paid. Nobody's name stands around the others: a yard that lacks wares for too
//! long gives an order up, the ship's own order ends, the ship, the yard or the yard's module is lost. So what players 2 to 8
//! had paid was gone, and nothing said so (issue 61).
//! Behind X4's work the order's company gets what X4 gives player 1 there, with X4's own two functions for it: the money, the
//! other way round when the yard had paid for what came off a ship, nothing at a yard of its own; and a paint that was taken for
//! it goes back to the first player of the company. X4's player faction is not exchanged for it, for scripts run beside other
//! work. The order's own fields decide, and they are saved: the same on every PC, and behind a load.
//! Player 1 is one of them: a yard of players 2 to 8 runs its scripts in its company's name, and when it gave up player 1's
//! order there, X4 found that its player faction had not paid (row 361).
//! In one shared company and for everybody else's orders X4 does it all, as ever.
//! X4's third way, `remove_build`, gives nothing back to anybody, player 1 included, and stays as it is.
//! `refunds=` in COMPANY_ACCOUNTS: orders with something to give back, cents to companies, cents from them, paints.
use x4::data::{app, build_task, container, order_registry, player};
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, AtomicI64, Ordering, Row, image};

use super::{c_api, yards};
use crate::players::factions::faction_present;
use crate::presentation::ui::replay::ui_replay;

/// X4 takes an order back: (container, the order's number) -> a byte, whether it did.
type Cancel = extern "C" fn(Address, u64) -> u64;
/// (container, cents, company, kind of payment, the other party, detail) -> cents.
type Pay = extern "C" fn(Address, i64, Address, u32, usize, usize) -> i64;
/// (X4's registry of orders, the number, what it must be) -> the order.
type Find = extern "C" fn(Address, u64, u32) -> Address;
/// (player, ware, how many, 0).
type GiveWare = extern "C" fn(Address, Address, u32, u32);

/// X4's number for this kind of payment.
const KIND: u32 = 5;
/// The registry may give any of its orders.
const ANY: u32 = 0;
/// The players of a session, at most.
const PLAYERS: u32 = 8;
/// The first instructions of both of X4's payments.
const PAY_HEAD: [u8; 12] = [0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x83, 0xec, 0x38];

/// The door at X4's function.
static DOOR: Doors<1> = Doors::untaken();
/// Orders with something to give back,
static ORDERS: AtomicI64 = AtomicI64::new(0);
/// cents to companies,
static GIVEN: AtomicI64 = AtomicI64::new(0);
/// cents from them,
static TAKEN: AtomicI64 = AtomicI64::new(0);
/// and paints.
static PAINTS: AtomicI64 = AtomicI64::new(0);

/// An order at a yard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ordered {
    /// Whose it is.
    company: Address,
    /// What they gave for it, in cents; below 0: what they were given.
    cents: i64,
    /// The paint that was taken for it, null for none.
    paint: Address,
}

/// What this needs of X4.
trait X4 {
    /// The order with that number.
    fn ordered(&self, number: u64) -> Option<Ordered>;
    /// X4 pays this company itself: it is its player faction at the moment.
    fn is_paid(&self, company: Address) -> bool;
    /// The company is a player's own.
    fn is_players(&self, company: Address) -> bool;
    /// Whose the container is.
    fn owner(&self, container: Address) -> Address;
    /// The world is being taken down: X4 gives nothing back.
    fn is_ending(&self) -> bool;
    /// X4's own work.
    fn cancel(&self, container: Address, number: u64) -> u64;
    /// `cents` out of the container's account into the company's, below 0 the other way.
    fn pay(&self, container: Address, cents: i64, company: Address);
    /// The paint goes to the company's first player.
    fn give(&self, company: Address, paint: Address);
}

/// X4 takes the order `number` at `container` back, and its company gets its own. What there is to give is read before: X4
/// may let go of the order.
fn cancelled(x4: &impl X4, container: Address, number: u64) -> u64 {
    let is_ours = |order: &Ordered| x4.is_players(order.company) && !x4.is_paid(order.company);
    let order = x4.ordered(number).filter(|order| is_ours(order) && !x4.is_ending());
    let cents = order.filter(|order| x4.owner(container) != order.company).map_or(0, |order| order.cents);
    let done = x4.cancel(container, number);
    let Some(order) = order.filter(|order| done as u8 != 0 && (cents != 0 || !order.paint.is_null())) else {
        return done;
    };
    ORDERS.fetch_add(1, Ordering::Relaxed);
    if cents != 0 {
        x4.pay(container, cents, order.company);
        let side = if cents > 0 { &GIVEN } else { &TAKEN };
        side.fetch_add(cents.saturating_abs(), Ordering::Relaxed);
    }
    if !order.paint.is_null() {
        x4.give(order.company, order.paint);
        PAINTS.fetch_add(1, Ordering::Relaxed);
    }
    done
}

/// The game.
struct Game;

impl X4 for Game {
    fn ordered(&self, number: u64) -> Option<Ordered> {
        let all = image::load_global(&order_registry::global::INSTANCE);
        if number == 0 || all.is_null() {
            return None;
        }
        let task = order_registry::proposed::function::LOOKUP.as_c_fn::<Find>()(all, number, ANY);
        // The registry holds orders of every kind.
        let is_build =
            task.read::<Address>() == Some(image::address(build_task::global::VTABLE.rva)) && !task.is_null();
        if !is_build {
            return None;
        }
        let is_taken = task.offset(build_task::proposed::PAINT_TAKEN).read::<u8>()? != 0;
        Some(Ordered {
            company: task.offset(build_task::proposed::FACTION).read()?,
            cents: task.offset(build_task::proposed::TRANSFERRED).read()?,
            paint: task
                .offset(build_task::proposed::PAINT)
                .read::<Address>()
                .filter(|_| is_taken)
                .unwrap_or(Address::NULL),
        })
    }

    fn is_paid(&self, company: Address) -> bool {
        company == c_api::player_faction_now()
    }

    fn is_players(&self, company: Address) -> bool {
        !company.is_null() && yards::is_a_players(company)
    }

    fn owner(&self, container: Address) -> Address {
        c_api::owner_of(container)
    }

    fn is_ending(&self) -> bool {
        image::read_global::<u32>(&app::global::STATE_FLAGS)
            .is_none_or(|flags| flags & app::proposed::STATE_TEARDOWN != 0)
    }

    fn cancel(&self, container: Address, number: u64) -> u64 {
        DOOR.x4::<Cancel>(0).map_or(0, |x4| x4(container, number))
    }

    fn pay(&self, container: Address, cents: i64, company: Address) {
        let way = if cents > 0 {
            &container::proposed::function::TRANSFER_MONEY
        } else {
            &container::proposed::function::TAKE_MONEY
        };
        way.as_c_fn::<Pay>()(container, cents.saturating_abs(), company, KIND, 0, 0);
    }

    fn give(&self, company: Address, paint: Address) {
        let first = (1..=PLAYERS).find(|&k| faction_present::slot_faction(k) == company);
        let whom = first.map_or(Address::NULL, ui_replay::player_of);
        let give = whom
            .read::<Address>()
            .and_then(|table| table.offset(player::proposed::slot::GIVE_WARE.offset()).read::<Address>())
            .and_then(Address::as_c_fn::<GiveWare>);
        if let Some(give) = give {
            give(whom, paint, 1, 0);
        }
    }
}

/// X4's function, as X4 calls it: on any thread of the simulation.
extern "C" fn cancel(container: Address, number: u64) -> u64 {
    cancelled(&Game, container, number)
}

/// Where, and X4's first instruction there.
fn door() -> [Door; 1] {
    let head = &[0x48, 0x89, 0x5c, 0x24, 0x08]; // mov [rsp + 8], rbx
    let at = container::proposed::function::CANCEL_BUILD_TASK.rva;
    [Door { at, head, ours: Code::of::<Cancel>(cancel) }]
}

/// Before the first step: the door ours, X4's two payments as we know them. False: X4 stays as it is.
pub fn take() -> bool {
    [&ORDERS, &GIVEN, &TAKEN, &PAINTS].into_iter().for_each(|count| count.store(0, Ordering::Relaxed));
    let pays = [&container::proposed::function::TRANSFER_MONEY, &container::proposed::function::TAKE_MONEY];
    pays.into_iter().all(|pay| image::bytes_are(pay.rva, &PAY_HEAD))
        && DOOR.take(&container::proposed::function::CANCEL_BUILD_TASK, door)
}

/// The session's end: X4's function back.
pub fn give_back() -> bool {
    DOOR.give_back(door)
}

/// Our jump stands in the `bytes` at `source` (core/gate/originals_restore).
pub fn overlaps(source: Address, bytes: usize) -> bool {
    DOOR.overlaps(door, source, bytes)
}

/// `copy` holds the bytes read at `source`: X4's own again where our jump stands. X4's function is asked for by its bytes
/// elsewhere too, in a later step (perf/sector_owner/gives and yards, players/slots/ship_fittings).
pub fn unpatch_copy(source: Address, copy: &mut [u8]) {
    DOOR.show_x4(door, source, copy);
}

/// The part of the COMPANY_ACCOUNTS row.
pub fn fields(row: &mut Row<'_>) {
    let [orders, given, taken, paints] =
        [&ORDERS, &GIVEN, &TAKEN, &PAINTS].map(|count| count.load(Ordering::Relaxed));
    row.key("refunds").append_i64(orders).append_text("/").append_i64(given).append_text("/");
    row.append_i64(taken).append_text("/").append_i64(paints);
}

#[cfg(test)]
/// An order is taken back, through the function the game calls.
mod tests {
    extern crate std;

    use core::cell::RefCell;
    use std::vec::Vec;

    use super::{Address, Ordered, X4, cancelled};

    /// X4's player faction, two companies of players, a yard's owner.
    const FIRST: Address = Address::new(0x10);
    const SECOND: Address = Address::new(0x20);
    const THIRD: Address = Address::new(0x30);
    const YARDS: Address = Address::new(0x40);
    const YARD: Address = Address::new(0x1000);
    const PAINT: Address = Address::new(0x2000);

    /// What was done, in order.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Did {
        Cancelled,
        Paid(i64, Address),
        Gave(Address, Address),
    }

    /// A world with one order, number 7.
    struct World {
        order: Ordered,
        now: Address,
        owner: Address,
        is_ending: bool,
        is_done: bool,
        did: RefCell<Vec<Did>>,
    }

    impl X4 for World {
        fn ordered(&self, number: u64) -> Option<Ordered> {
            assert!(self.did.borrow().is_empty(), "read before X4 lets go of it");
            (number == 7).then_some(self.order)
        }
        fn is_paid(&self, company: Address) -> bool {
            company == self.now
        }
        fn is_players(&self, company: Address) -> bool {
            company == FIRST || company == SECOND || company == THIRD
        }
        fn owner(&self, _: Address) -> Address {
            self.owner
        }
        fn is_ending(&self) -> bool {
            self.is_ending
        }
        fn cancel(&self, container: Address, _: u64) -> u64 {
            assert_eq!(container, YARD);
            self.did.borrow_mut().push(Did::Cancelled);
            // X4 answers in the lowest byte alone.
            0xab00 | u64::from(self.is_done)
        }
        fn pay(&self, _: Address, cents: i64, company: Address) {
            self.did.borrow_mut().push(Did::Paid(cents, company));
        }
        fn give(&self, company: Address, paint: Address) {
            self.did.borrow_mut().push(Did::Gave(company, paint));
        }
    }

    /// Player 2's ship for 500 credits at somebody else's yard, taken back in nobody's name.
    fn world() -> World {
        World {
            order: Ordered { company: SECOND, cents: 50_000, paint: Address::NULL },
            now: FIRST,
            owner: YARDS,
            is_ending: false,
            is_done: true,
            did: RefCell::new(Vec::new()),
        }
    }

    /// What happens in `world` when X4 takes the order `number` back; X4's answer goes on as it was.
    fn done_in(world: World, number: u64) -> Vec<Did> {
        assert_eq!(cancelled(&world, YARD, number), 0xab00 | u64::from(world.is_done));
        world.did.into_inner()
    }

    /// Issue 61: a yard gives player 2's order up, and what it cost comes back to player 2's company.
    #[test]
    fn whoever_paid_gets_it_back() {
        assert_eq!(done_in(world(), 7), [Did::Cancelled, Did::Paid(50_000, SECOND)]);
    }

    /// The yard had paid for what came off the ship: it gets that back.
    #[test]
    fn what_a_yard_paid_goes_back_to_it() {
        let mut world = world();
        world.order.cents = -1_200;
        assert_eq!(done_in(world, 7), [Did::Cancelled, Did::Paid(-1_200, SECOND)]);
    }

    /// X4 pays its own player faction, also when that is the company of the player who pressed the button.
    #[test]
    fn nobody_is_paid_twice() {
        let mut pressed = world();
        pressed.now = SECOND;
        assert_eq!(done_in(pressed, 7), [Did::Cancelled]);
        let mut first = world();
        first.order.company = FIRST;
        assert_eq!(done_in(first, 7), [Did::Cancelled]);
        // the yard of player 2 gives player 1's order up, in player 2's name
        let mut at_seconds = world();
        at_seconds.order.company = FIRST;
        (at_seconds.now, at_seconds.owner) = (SECOND, SECOND);
        assert_eq!(done_in(at_seconds, 7), [Did::Cancelled, Did::Paid(50_000, FIRST)]);
        // another player's button: player 2's order is still player 2's
        let mut other = world();
        other.now = THIRD;
        assert_eq!(done_in(other, 7), [Did::Cancelled, Did::Paid(50_000, SECOND)]);
    }

    /// X4 did not take it back, it is no order of a player's company, or the world ends: nothing is given.
    #[test]
    fn nothing_is_given_for_nothing() {
        let mut kept = world();
        kept.is_done = false;
        assert_eq!(done_in(kept, 7), [Did::Cancelled]);
        let mut others = world();
        others.order.company = YARDS;
        assert_eq!(done_in(others, 7), [Did::Cancelled]);
        let mut ending = world();
        ending.is_ending = true;
        assert_eq!(done_in(ending, 7), [Did::Cancelled]);
        assert_eq!(done_in(world(), 8), [Did::Cancelled]);
        let mut free = world();
        free.order.cents = 0;
        assert_eq!(done_in(free, 7), [Did::Cancelled]);
    }

    /// At a yard of the company's own no money moved; the paint comes back there, too, and once.
    #[test]
    fn an_own_yard_gives_the_paint_alone() {
        let mut world = world();
        world.owner = SECOND;
        world.order.paint = PAINT;
        assert_eq!(done_in(world, 7), [Did::Cancelled, Did::Gave(SECOND, PAINT)]);
    }
}
