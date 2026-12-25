//! X4's side: what is in a ship's hold, its orders about trades, and wares and orders as they are set right.
use x4::data::{class_id, container, controllable, order, order_queue, order_registry, trade, ware_amounts};
use x4::facts::Function;
use x4::{Address, Cell, Component, guard, image, pin_ok, registry, tls};

use super::book::Hold;
use super::deals::{Deal, ORDERS, Order};
use crate::determinism::physics::hit_native::access_read;
use crate::players::factions::players_property::wares;
use crate::players::slots::ship_lost::world as ships;

/// Wares X4's list has room for here: more than there are, for X4 would let go of a list that is too short and take
/// another.
const LIST_ROOM: usize = 4096;
/// The part of a ware's hidden address that hides its amount.
const HIDES: u32 = 0x7fff_ffff;
/// Orders looked at in one queue, at most.
const QUEUE: usize = 128;
/// The number under which X4's registry of orders and trades knows a trade.
const FIND_TRADE: u32 = 2;

/// See `container::proposed::function::CARGO_AMOUNTS`.
type AmountsFn = extern "C" fn(Address, Address, u8);
/// See `container::proposed::function::FILL_CARGO`.
type FillFn = extern "C" fn(Address, Address, u32, u8, u8, u8) -> u32;
/// See `container::proposed::function::TAKE_CARGO`.
type TakeFn = extern "C" fn(Address, Address, u32, u8, u8) -> u32;
/// See `order_queue::proposed::function::DROP_TRADE`.
type DropFn = extern "C" fn(Address, u64);
/// X4's look into the registry: the registry, the number, the kind.
type FindFn = extern "C" fn(Address, u64, u32) -> Address;

/// X4's functions this module calls.
const CALLED: [&Function; 5] = [
    &container::proposed::function::CARGO_AMOUNTS,
    &container::proposed::function::FILL_CARGO,
    &container::proposed::function::TAKE_CARGO,
    &order_queue::proposed::function::DROP_TRADE,
    &order_registry::proposed::function::LOOKUP,
];

/// Where X4 lists the wares of one ship, on the frame thread.
static LIST: [Cell<[u64; 2]>; LIST_ROOM] = [const { Cell::new([0; 2]) }; LIST_ROOM];

/// X4's functions here are those this module knows.
pub(super) fn is_known() -> bool {
    CALLED.into_iter().all(pin_ok)
}

/// What is in the hold of `ship`; None: it has no key, or more wares than there is room for.
pub(super) fn hold_of(ship: Component) -> Option<Hold> {
    let mut hold = Some(ships::key_of(ship.runtime_id()?)).filter(|&key| key != 0).map(Hold::new)?;
    let mut list = [0u64; ware_amounts::proposed::SIZE as usize / size_of::<u64>()];
    list[0] = LIST.as_ptr() as u64;
    list[ware_amounts::proposed::ROOM / size_of::<u64>()] = LIST_ROOM as u64;
    let at = Address::new(list.as_mut_ptr() as usize);
    container::proposed::function::CARGO_AMOUNTS.as_c_fn::<AmountsFn>()(Address::of(ship), at, 1);
    let count = at.offset(ware_amounts::proposed::COUNT).load_plain::<usize>();
    for entry in LIST.get(..count)? {
        let [hidden, amount] = entry.get();
        let ware = Address::new(hidden as usize ^ entry.as_ptr() as usize);
        hold.add(wares::key_of(ware)?, amount as u32 ^ hidden as u32 & HIDES)?;
    }
    Some(hold)
}

/// The trade with the number `number`, as an order of `ship`, whose key is `key`, says it; None: X4 does not know it, or
/// not with whom.
fn order_about(number: u64, ship: u64, key: u64) -> Option<Order> {
    let all = image::load_global(&order_registry::global::INSTANCE);
    if number == 0 || all.is_null() {
        return None;
    }
    let find = order_registry::proposed::function::LOOKUP.as_c_fn::<FindFn>();
    let trade = Some(find(all, number, FIND_TRADE)).filter(|trade| !trade.is_null())?;
    let [seller, buyer] = trade.offset(trade::PARTIES).load_plain::<[u64; 2]>();
    let hidden = trade.offset(trade::proposed::WARE).load_plain::<u64>();
    let ware = wares::key_of(Address::new(hidden as usize ^ trade.value()))?;
    let amount = trade.offset(trade::proposed::AMOUNT).load_plain::<u32>() ^ hidden as u32 & HIDES;
    // only the station's side stands in a promised deal; the ship's comes when the wares are on their way
    let sells = seller == ship || seller == 0;
    let other = ships::key_of(if sells { buyer } else { seller });
    let deal = Deal { ship: key, other, ware, amount, sells };
    Some(Order { number, deal, runs: seller != 0 && buyer != 0 }).filter(|_| other != 0)
}

/// The orders about trades in the queue of `ship`, whose key is `key`, into `out`; how many.
pub(super) fn orders_of(ship: Component, key: u64, out: &mut [Order; ORDERS]) -> usize {
    let at = Address::of(ship);
    let own = ship.runtime_id().unwrap_or(0);
    let [first, end] = at.offset(controllable::ORDERS).read::<[usize; 2]>().unwrap_or([0; 2]);
    let orders = (first..end)
        .step_by(size_of::<usize>())
        .take(QUEUE)
        .filter_map(|at| Address::new(at).read::<Address>()?.offset(order::proposed::TRADE).read::<u64>())
        .filter_map(|number| order_about(number, own, key));
    let mut count = 0;
    for (to, order) in out.iter_mut().zip(orders) {
        *to = order;
        count += 1;
    }
    count
}

/// This PC's object with that key when it has holds: a ship, a station.
fn container_of(key: u64) -> Option<Address> {
    let runtime = Some(access_read::runtime_of(key)).filter(|&runtime| runtime != 0)?;
    let object = registry::find(runtime)?;
    (object.is_class(class_id::proposed::CONTAINER as i32) == Some(true)).then(|| Address::of(object))
}

/// `work` between two steps: the thread's random word, every PC's common one there, is as before afterwards.
fn beside<R: Default>(work: impl FnOnce() -> R) -> R {
    let word = tls::random_word_address();
    let kept: u64 = word.load_plain();
    guard::finally(work, || word.store_plain(kept))
}

/// `more` (or less) of the ware with key `ware` in `container`: what X4 did not move, because there was no room or no more.
fn change(container: Address, ware: u32, more: i64) -> u64 {
    let amount = u32::try_from(more.unsigned_abs()).unwrap_or(u32::MAX);
    let Some(ware) = wares::with_key(ware) else { return u64::from(amount) };
    let moved = if more > 0 {
        container::proposed::function::FILL_CARGO.as_c_fn::<FillFn>()(container, ware, amount, 0, 0, 0)
    } else {
        container::proposed::function::TAKE_CARGO.as_c_fn::<TakeFn>()(container, ware, amount, 0, 0)
    };
    u64::from(amount.saturating_sub(moved))
}

/// `ship`, which has `own`, has what `told` says from now on; how much did not find room.
pub(super) fn set(ship: Component, own: &Hold, told: &Hold) -> u64 {
    let mut left = 0;
    beside(|| {
        own.apart(told, |ware, there, wanted| {
            left += change(Address::of(ship), ware, i64::from(wanted) - i64::from(there));
        });
    });
    left
}

/// The wares of `deal` leave or reach the one the ship traded with: how much it had no room for, or no more of. None: it is
/// not here.
pub(super) fn move_wares(deal: &Deal) -> Option<u64> {
    let other = container_of(deal.other)?;
    let amount = i64::from(deal.amount);
    Some(beside(|| change(other, deal.ware, if deal.sells { amount } else { -amount })))
}

/// The order about the trade `number` out of the queue of `ship`; X4 ends the trade with it and pays back.
pub(super) fn drop_order(ship: Component, number: u64) {
    let orders = Address::of(ship).offset(controllable::ORDERS);
    beside(|| order_queue::proposed::function::DROP_TRADE.as_c_fn::<DropFn>()(orders, number));
}
