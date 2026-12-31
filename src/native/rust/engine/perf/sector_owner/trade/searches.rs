//! What a search for offers finds in a sector that has an owner, for the log of a test (check=true). A ship outside looks
//! there on every PC, each in its own world: one offer more on one of them is a random number more, then another deal and
//! another order. Such a search is two lines of `asks`, and the first that two PCs do not have alike names the station.
use x4::{Address, image, lockstep};

use super::deal::{self, Trade};
use crate::perf::sector_owner::{Decides, asks, decides, local, told};

/// X4's search in a space (9.00); a script's action asks it at two places, for who sells and for who buys (`sites`).
pub(super) const SEARCH: u32 = 0x7f_31b0;
/// The space, the list to fill, which offers count, which stations do, and six more wishes.
pub(super) type SearchFn =
    extern "C" fn(Address, Address, Address, Address, usize, usize, usize, usize, usize, usize);
/// Offers of one list that are read, at most.
const OFFERS_MAX: usize = 1 << 16;

/// The object at `of` is in a sector one PC works out, or is one.
fn is_owned(of: Address) -> bool {
    decides(local::sector_key(of.value())) != Decides::Everyone
}

/// A script looks for offers in `space`.
#[allow(clippy::too_many_arguments, reason = "X4's")]
pub(super) extern "C" fn on_search(
    space: Address,
    found: Address,
    offers: Address,
    stations: Address,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) {
    let search = image::address(SEARCH).as_c_fn::<SearchFn>().expect("trade: X4's search");
    search(space, found, offers, stations, a, b, c, d, e, f);
    if asks::wanted() && told::is_outside() && told::is_common() && !space.is_null() {
        note(space, found);
    }
}

/// Write down what the list `found`, X4's vector of the trades' numbers, holds.
fn note(space: Address, found: Address) {
    let [first, end] = found.load_plain::<[usize; 2]>();
    let count = (end.saturating_sub(first) / size_of::<u64>()).min(OFFERS_MAX);
    let trades =
        (0..count).filter_map(|i| Trade::find(Address::new(first).offset(i * 8).load_plain::<u64>()));
    let offers = trades.map(|trade| {
        let Some(terms) = trade.terms() else { return (None, false, 0) };
        let [seller, buyer] = terms.parties;
        let station = if seller == 0 { buyer } else { seller };
        let amounts = u64::from(terms.amount) | u64::from(terms.desired) << 32;
        let what = lockstep::seed(u64::from(seller == 0), terms.ware, terms.price, amounts, 0, 0);
        (Some(station), deal::object(station).is_some_and(is_owned), what)
    });
    asks::offers(deal::key(space).unwrap_or(0), is_owned(space), offers);
}
