//! A ship is paid once: who pays when a yard hands over what was ordered.
//! X4 has one function for that (0x3f5ff0). At a yard of its one player faction every other buyer pays there and then, for
//! X4's own companies give nothing when they order: a part of the price for a new ship, all of it for a refit or for supplies.
//! With a company each both ends of that are wrong. A player pays in the page, or by the yard's script, so player 2's
//! company, which X4 does not know as a player's, paid a second time at player 1's yard. And a yard of players 2 to 8 is
//! none of X4's player faction: X4's own companies took their ships there and paid nothing.
//! Here a company of players owes nothing at the delivery, as player 1 does not, and X4's own companies pay at every
//! player's yard what they pay at player 1's, with X4's own price, part and kind of payment. X4's player faction is not
//! exchanged for it. The order's own fields decide, and they are saved: the same on every PC.
//! In one shared company X4 does it all, as ever.
//! `deliveries=` in COMPANY_ACCOUNTS: orders of players' companies that X4 would have charged again, orders X4's companies
//! paid for at the yards of players 2 to 8, cents they gave.
use x4::data::{build_task, component, container, game_parameters, order_registry};
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, AtomicI64, Ordering, Row, image, registry};

use super::{c_api, yards};

/// The yard is told that an order is done: (container, who is told, -, where it was built, the order's number). The first two
/// are the same here: X4 leaves before our door when they are not.
type Done = extern "C" fn(Address, Address, u64, Address, u64);
/// (container, cents, company, kind of payment, what was built, 0) -> cents.
type Pay = extern "C" fn(Address, i64, Address, u32, usize, usize) -> i64;
/// (X4's registry of orders, the number, what it must be) -> the order.
type Find = extern "C" fn(Address, u64, u32) -> Address;
/// (order) -> cents: what it costs now, less what came off the ship.
type Price = extern "C" fn(Address) -> i64;

/// The registry may give any of its orders.
const ANY: u32 = 0;
/// X4's kinds of an order: a new ship,
const NEW_SHIP: u32 = 1;
/// a refit, in two forms,
const REFITS: [u32; 2] = [3, 6];
/// and supplies.
const SUPPLIES: u32 = 5;
/// X4's kinds of payment: a ship sold, a refit, supplies,
const PAID_SHIP: u32 = 0x1e;
const PAID_REFIT: u32 = 0x22;
const PAID_SUPPLIES: u32 = 0x23;
/// and more came off a ship than went on: the yard pays.
const PAID_BACK: u32 = 0x1f;
/// The door stands behind X4's first question, whether the yard itself is told; stack and arguments are as at the entry.
const BEHIND_THE_FIRST_QUESTION: u32 = 9;

/// The door at X4's function.
static DOOR: Doors<1> = Doors::untaken();
/// Orders of players' companies that X4 would have charged again,
static SPARED: AtomicI64 = AtomicI64::new(0);
/// orders X4's companies paid for at the yards of players 2 to 8,
static PAID: AtomicI64 = AtomicI64::new(0);
/// and the cents they gave.
static CENTS: AtomicI64 = AtomicI64::new(0);

/// An order that is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Order {
    /// Whose it is.
    company: Address,
    /// X4's kind of it.
    kind: u32,
    /// What it costs, in cents; below 0: more came off the ship than went on.
    cents: i64,
    /// What was built, 0 when it is gone.
    thing: usize,
}

/// What this needs of X4.
trait X4 {
    /// The company is a player's, here or away.
    fn is_players(&self, company: Address) -> bool;
    /// Whose the yard is.
    fn owner(&self, yard: Address) -> Address;
    /// X4's player faction at the moment.
    fn faction(&self) -> Address;
    /// The part of a new ship's price that X4's companies pay at a player's yard.
    fn part(&self) -> f32;
    /// `cents` from the company to the yard, below 0 the other way.
    fn pay(&self, yard: Address, cents: i64, company: Address, kind: u32, thing: usize);
}

/// `order` is done at `yard`, and what is due is paid. `x4s`: X4's own work, which asks for its one player faction.
fn delivered(x4: &impl X4, yard: Address, order: Option<Order>, x4s: impl FnOnce()) {
    let Some(order) = order else { return x4s() };
    let (owner, now) = (x4.owner(yard), x4.faction());
    if x4.is_players(order.company) {
        if owner == now && order.company != now && order.cents != 0 {
            SPARED.fetch_add(1, Ordering::Relaxed);
            return;
        }
        return x4s();
    }
    if owner == now || !x4.is_players(owner) {
        return x4s();
    }
    let cents = due(order.kind, order.cents, x4.part());
    if cents != 0 {
        x4.pay(yard, cents, order.company, kind_of(order.kind, cents), order.thing);
        PAID.fetch_add(1, Ordering::Relaxed);
        CENTS.fetch_add(cents, Ordering::Relaxed);
    }
}

/// What one of X4's own companies pays at a player's yard, as X4 reckons it: in single precision, cut to whole cents.
fn due(kind: u32, cents: i64, part: f32) -> i64 {
    if kind == NEW_SHIP { (cents as f32 * part) as i64 } else { cents }
}

/// X4's kind of the payment for such an order.
fn kind_of(kind: u32, cents: i64) -> u32 {
    if cents < 0 {
        PAID_BACK
    } else if REFITS.contains(&kind) {
        PAID_REFIT
    } else if kind == SUPPLIES {
        PAID_SUPPLIES
    } else {
        PAID_SHIP
    }
}

/// The game.
struct Game;

impl X4 for Game {
    fn is_players(&self, company: Address) -> bool {
        yards::is_a_players(company)
    }

    fn owner(&self, yard: Address) -> Address {
        c_api::owner_of(yard)
    }

    fn faction(&self) -> Address {
        c_api::player_faction_now()
    }

    fn part(&self) -> f32 {
        let parameters = image::load_global(&game_parameters::global::INSTANCE);
        parameters.offset(game_parameters::proposed::PRICE_PART_AT_PLAYERS_YARD).read::<f32>().unwrap_or(1.0)
    }

    fn pay(&self, yard: Address, cents: i64, company: Address, kind: u32, thing: usize) {
        let way = if cents > 0 {
            &container::proposed::function::TAKE_MONEY
        } else {
            &container::proposed::function::TRANSFER_MONEY
        };
        way.as_c_fn::<Pay>()(yard, cents.saturating_abs(), company, kind, thing, 0);
    }
}

/// The first container around `place`, as X4 looks for it.
fn container_around(place: Address) -> Address {
    let mut around = parent(place);
    while !around.is_null() {
        let is_one =
            around.component().and_then(|it| it.is_class(component::proposed::CLASS_CONTAINER as i32));
        if is_one == Some(true) {
            break;
        }
        around = parent(around);
    }
    around
}

/// What a component stands in.
fn parent(place: Address) -> Address {
    place.offset(component::PARENT.offset).read::<Address>().unwrap_or(Address::NULL)
}

/// The order `number`, when it is one for a build, somebody's, at this yard and done there.
fn order_at(yard: Address, place: Address, number: u64) -> Option<Order> {
    let all = image::load_global(&order_registry::global::INSTANCE);
    if number == 0 || all.is_null() || place.is_null() || container_around(place) != yard {
        return None;
    }
    let task = order_registry::proposed::function::LOOKUP.as_c_fn::<Find>()(all, number, ANY);
    // The registry holds orders of every kind.
    if task.is_null() || task.read::<Address>()? != image::address(build_task::global::VTABLE.rva) {
        return None;
    }
    let found = |id: usize| {
        let id = task.offset(id).read::<u64>().filter(|&id| id != 0);
        id.and_then(registry::find).map_or(Address::NULL, Address::of)
    };
    let company = task.offset(build_task::proposed::FACTION).read::<Address>()?;
    if company.is_null() || found(build_task::proposed::AT_CONTAINER) != yard {
        return None;
    }
    Some(Order {
        company,
        kind: task.offset(build_task::proposed::KIND).read()?,
        cents: build_task::proposed::function::PRICE.as_c_fn::<Price>()(task),
        thing: found(build_task::proposed::OBJECT).value(),
    })
}

/// X4's function from our door on, as X4 calls it: on any thread of the simulation.
extern "C" fn done(yard: Address, told: Address, spare: u64, place: Address, number: u64) {
    delivered(&Game, yard, order_at(yard, place, number), || {
        if let Some(x4) = DOOR.x4::<Done>(0) {
            x4(yard, told, spare, place, number);
        }
    });
}

/// Where, and X4's instructions there.
fn door() -> [Door; 1] {
    let head = &[0x56, 0x48, 0x83, 0xec, 0x30]; // push rsi; sub rsp, 0x30
    let at = container::proposed::function::ORDER_DONE.rva + BEHIND_THE_FIRST_QUESTION;
    [Door { at, head, ours: Code::of::<Done>(done) }]
}

/// Before the first step: the door ours. False: X4 stays as it is.
pub fn take() -> bool {
    [&SPARED, &PAID, &CENTS].into_iter().for_each(|count| count.store(0, Ordering::Relaxed));
    DOOR.take(&container::proposed::function::ORDER_DONE, door)
}

/// The session's end: X4's function back.
pub fn give_back() -> bool {
    DOOR.give_back(door)
}

/// The part of the COMPANY_ACCOUNTS row.
pub fn fields(row: &mut Row<'_>) {
    let [spared, paid, cents] = [&SPARED, &PAID, &CENTS].map(|count| count.load(Ordering::Relaxed));
    row.key("deliveries")
        .append_i64(spared)
        .append_text("/")
        .append_i64(paid)
        .append_text("/")
        .append_i64(cents);
}

#[cfg(test)]
/// An order is done, through the function the game calls.
mod tests {
    extern crate std;

    use core::cell::{Cell, RefCell};
    use std::vec::Vec;

    use super::{Address, Order, X4, delivered};

    /// The company of player 1, which is X4's player faction in a step, those of players 2 and 3, one of X4's own.
    const FIRST: Address = Address::new(0x10);
    const SECOND: Address = Address::new(0x20);
    const THIRD: Address = Address::new(0x30);
    const ARGON: Address = Address::new(0x40);
    const YARD: Address = Address::new(0x1000);
    const SHIP: usize = 0x2000;

    /// Cents, whose, X4's kind of payment.
    type Payment = (i64, Address, u32);

    /// A yard of `owner`, X4's player faction being `now`.
    struct World {
        owner: Address,
        now: Address,
        paid: RefCell<Vec<Payment>>,
    }

    impl X4 for World {
        fn is_players(&self, company: Address) -> bool {
            [FIRST, SECOND, THIRD].contains(&company)
        }
        fn owner(&self, yard: Address) -> Address {
            assert_eq!(yard, YARD);
            self.owner
        }
        fn faction(&self) -> Address {
            self.now
        }
        fn part(&self) -> f32 {
            0.3
        }
        fn pay(&self, yard: Address, cents: i64, company: Address, kind: u32, thing: usize) {
            assert_eq!((yard, thing), (YARD, SHIP));
            self.paid.borrow_mut().push((cents, company, kind));
        }
    }

    /// An order of `company`, X4's `kind`, for `cents`, done at a yard of `owner` in a step: whether X4 did its own work, and
    /// what we paid.
    fn done(owner: Address, company: Address, kind: u32, cents: i64) -> (bool, Vec<Payment>) {
        done_while(FIRST, owner, company, kind, cents)
    }

    /// The same while X4's player faction is `now`.
    fn done_while(
        now: Address,
        owner: Address,
        company: Address,
        kind: u32,
        cents: i64,
    ) -> (bool, Vec<Payment>) {
        let world = World { owner, now, paid: RefCell::new(Vec::new()) };
        let is_x4s = Cell::new(false);
        let order = Order { company, kind, cents, thing: SHIP };
        delivered(&world, YARD, Some(order), || is_x4s.set(true));
        (is_x4s.get(), world.paid.into_inner())
    }

    /// sl-yard-0298q8: player 2 paid 303,297 credits for a ship at player 1's yard, and 90,989 more when it was handed over.
    #[test]
    fn a_player_pays_once() {
        for kind in [1, 3, 5, 6] {
            assert_eq!(done(FIRST, SECOND, kind, 30_329_700), (false, Vec::new()));
        }
        // what came off a ship was settled by the yard's script
        assert_eq!(done(FIRST, SECOND, 3, -5_000), (false, Vec::new()));
        // at an own yard, and at another's that X4 does not take for a player's, X4 takes nothing
        assert_eq!(done(SECOND, FIRST, 1, 29_326_400), (true, Vec::new()));
        assert_eq!(done(SECOND, SECOND, 1, 29_326_400), (true, Vec::new()));
        assert_eq!(done(THIRD, SECOND, 1, 29_326_400), (true, Vec::new()));
    }

    /// X4's own companies pay at the yards of players 2 to 8 as they do at player 1's.
    #[test]
    fn x4s_companies_pay_at_every_players_yard() {
        assert_eq!(done(SECOND, ARGON, 1, 1_000_000), (false, [(300_000, ARGON, 0x1e)].to_vec()));
        assert_eq!(done(SECOND, ARGON, 3, 1_000_000), (false, [(1_000_000, ARGON, 0x22)].to_vec()));
        assert_eq!(done(SECOND, ARGON, 6, 1_000_000), (false, [(1_000_000, ARGON, 0x22)].to_vec()));
        assert_eq!(done(SECOND, ARGON, 5, 1_000_000), (false, [(1_000_000, ARGON, 0x23)].to_vec()));
        assert_eq!(done(SECOND, ARGON, 3, -5_000), (false, [(-5_000, ARGON, 0x1f)].to_vec()));
        assert_eq!(done(SECOND, ARGON, 1, 0), (false, Vec::new()));
        // at player 1's yard X4 itself takes it
        assert_eq!(done(FIRST, ARGON, 1, 1_000_000), (true, Vec::new()));
    }

    /// The same whoever's name X4's player faction bears at the moment.
    #[test]
    fn the_moment_changes_nothing() {
        assert_eq!(done_while(SECOND, SECOND, FIRST, 1, 1_000_000), (false, Vec::new()));
        assert_eq!(done_while(SECOND, SECOND, ARGON, 1, 1_000_000), (true, Vec::new()));
        assert_eq!(
            done_while(SECOND, FIRST, ARGON, 1, 1_000_000),
            (false, [(300_000, ARGON, 0x1e)].to_vec())
        );
        assert_eq!(done_while(SECOND, FIRST, SECOND, 1, 1_000_000), (true, Vec::new()));
    }

    /// X4's own yards, and whatever is no order at this yard: X4's work.
    #[test]
    fn the_rest_is_x4s() {
        assert_eq!(done(ARGON, SECOND, 1, 1_000_000), (true, Vec::new()));
        assert_eq!(done(ARGON, ARGON, 1, 1_000_000), (true, Vec::new()));
        let world = World { owner: SECOND, now: FIRST, paid: RefCell::new(Vec::new()) };
        let is_x4s = Cell::new(false);
        delivered(&world, YARD, None, || is_x4s.set(true));
        assert!(is_x4s.get() && world.paid.into_inner().is_empty());
    }
}
