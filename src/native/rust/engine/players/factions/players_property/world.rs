//! X4's side: the players' companies, the factions, and a company's money and standings read and changed.
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

use x4::data::{container, faction, faction_data, faction_table, faction_tree_node as node};
use x4::{Address, Cell, float, image, os};

use super::book::PLAYERS;
use super::items::{Item, Sort};
use super::{gains, inventory, tree};
use crate::players::factions::faction_present::slot_faction;
use crate::players::missions::mission_owners;
use crate::players::slots::pilot_death::c_api::{first_player, slot_player};
use crate::presentation::ui::menus::ui_trade::safe_balance;

/// (faction, cents, reason, place, for X4's log) to or from a faction's account; X4 writes its money log.
type Pay = extern "C" fn(usize, i64, u32, usize, usize);
/// (faction, other, standing, reason, 1: for both sides).
type SetStanding = extern "C" fn(usize, usize, f32, i32, u8);
/// (faction, other): the standing now.
type Standing = extern "C" fn(usize, usize) -> f32;
/// X4's withdrawal from a faction's account.
const WITHDRAW: u32 = 0x9d_c5f0;
/// X4's read of a standing.
const STANDING: u32 = 0x34_ca70;
/// Our corrections' reason in X4's money log: a reward.
const REWARD: u32 = 0x18;
/// Our corrections' reason of a standing: none.
const NO_REASON: i32 = 0;
/// A standing of 1 in our units: whole numbers, so that sums are the same in any order; from -1 to 1 fits a message's 32
/// bits.
const ONE: f64 = (1u32 << 29) as f64;
/// Factions, at most: X4 itself has about 40.
const FACTIONS: usize = 512;
/// X4 keeps a hundred more for other people's ships, `visitor001` to `visitor100`, in the middle of its order. Nobody has
/// a standing with them.
const VISITOR: [u8; 7] = *b"visitor";
/// The length of such a name; the one faction named `visitor` alone is a real one.
const VISITOR_LENGTH: u64 = 10;

/// The players' companies, player k's at k - 1.
static COMPANIES: [AtomicUsize; PLAYERS] = [const { AtomicUsize::new(0) }; PLAYERS];
/// X4's factions by key, as last listed.
static KNOWN: Cell<[(u32, Address); FACTIONS]> = Cell::new([(0, Address::NULL); FACTIONS]);
/// How many.
static KNOWN_COUNT: Cell<usize> = Cell::new(0);
/// The thread that is correcting now: its changes are ours, not the world's.
static CORRECTING: AtomicU32 = AtomicU32::new(0);

/// Whether this thread is correcting.
pub(super) fn correcting() -> bool {
    CORRECTING.load(Relaxed) == os::thread_id()
}

/// Once a step: whose company is which.
pub(super) fn refresh() {
    for (player, company) in (1..).zip(&COMPANIES) {
        company.store(slot_faction(player).value(), Relaxed);
    }
}

/// A new world: nothing is known.
pub(super) fn forget() {
    COMPANIES.iter().for_each(|company| company.store(0, Relaxed));
}

/// The first player of the company `faction`, None when it is no player's.
pub(super) fn company_of(faction: Address) -> Option<u8> {
    let at = COMPANIES.iter().position(|own| own.load(Relaxed) == faction.value())?;
    (!faction.is_null()).then_some(at as u8 + 1)
}

/// The handle of the account of `faction`; None when it has none.
fn account_of(faction: Address) -> Option<u64> {
    if faction.is_null() {
        return None;
    }
    let data = faction.offset(faction::proposed::DATA).read::<Address>().filter(|data| !data.is_null())?;
    data.offset(faction_data::proposed::ACCOUNT_HANDLE).read::<u64>().filter(|&handle| handle != 0)
}

/// The player's company from whose account the ship or station `object` pays; None when it has one of its own, or pays
/// from nobody's.
pub(super) fn pays_from(object: Address) -> Option<Address> {
    among(object, COMPANIES.iter().map(|company| Address::new(company.load(Relaxed))))
}

/// The one of `companies` from whose account `object` pays.
fn among(object: Address, mut companies: impl Iterator<Item = Address>) -> Option<Address> {
    let own = object.offset(container::OWNS_ACCOUNT).read::<u8>()?;
    let account = object.offset(container::ACCOUNT).read::<u64>().filter(|_| own == 0)?;
    companies.find(|&company| account_of(company) == Some(account))
}

/// The company whose first player is `player`.
pub(super) fn company(player: u8) -> Address {
    Address::new(COMPANIES[usize::from(player) - 1].load(Relaxed))
}

/// The first player of each company.
pub(super) fn firsts() -> impl Iterator<Item = u8> {
    (1..=PLAYERS as u8).filter(|&player| company_of(company(player)) == Some(player))
}

/// The players with blueprints of their own: player 1 for its whole company, everybody in another one for themselves
/// (`research_owner`).
pub(super) fn libraries() -> impl Iterator<Item = u8> {
    (1..=PLAYERS as u8).filter(|&player| player == 1 || company(player) != company(1))
}

/// Player `player`'s own object in X4, null when nobody plays it.
pub(super) fn player(player: u8) -> Address {
    if player == 1 { first_player() } else { slot_player(u32::from(player)) }
}

/// The key of a faction: the low half of X4's hash of its name, never 0.
pub(super) fn key_of(faction: Address) -> u32 {
    (faction.offset(faction::proposed::ID_HASH).load_plain::<u64>() as u32).max(1)
}

/// Whether `faction` is one of the hundred for other people's ships.
fn is_visitor(faction: Address) -> bool {
    faction.offset(faction::proposed::NAME_SIZE).load_plain::<u64>() == VISITOR_LENGTH
        && faction.offset(faction::proposed::ID).load_plain::<[u8; 7]>() == VISITOR
}

/// The factions in the tree under `anchor`, in the order of their names' hashes, but for the visitors; how many.
fn read_tree(anchor: Address, known: &mut [(u32, Address)]) -> usize {
    let mut count = 0;
    let _: Option<()> = tree::find(anchor, |at| {
        let faction = at.offset(node::proposed::FACTION);
        if !is_visitor(faction) {
            *known.get_mut(count)? = (key_of(faction), faction);
            count += 1;
        }
        None
    });
    count
}

/// X4's factions listed anew.
fn list() {
    let table = image::read_global::<usize>(&faction_table::global::INSTANCE).unwrap_or(0);
    let anchor = Address::new(table).offset(faction_table::proposed::TREE_ANCHOR);
    KNOWN_COUNT.set(if table == 0 { 0 } else { KNOWN.with_mut(|known| read_tree(anchor, known)) });
}

/// The faction with key `key`.
pub(super) fn faction_with(key: u32) -> Option<Address> {
    let find = || (0..KNOWN_COUNT.get()).map(|i| KNOWN.at(i)).find(|known| known.0 == key);
    let known = find().or_else(|| {
        list();
        find()
    });
    known.map(|known| known.1)
}

/// The standing of `company` with `other`, in our units.
pub(super) fn standing(company: Address, other: Address) -> i64 {
    let read = image::address(STANDING).as_c_fn::<Standing>();
    let standing = read.map_or(0.0, |read| read(company.value(), other.value()));
    float::to_i64_c(f64::from(standing) * ONE)
}

/// The item a standing between `one` and `other` is, None when neither is a player's company. Between two companies it is
/// the one's whose player comes first.
pub(super) fn standing_item(one: Address, other: Address) -> Option<(Address, Address, Item)> {
    let (first, second) = (company_of(one), company_of(other));
    let turned = match (first, second) {
        (Some(first), Some(second)) => second < first,
        (first, _) => first.is_none(),
    };
    let (company, other) = if turned { (other, one) } else { (one, other) };
    Some((company, other, Item::standing(company_of(company)?, key_of(other))))
}

/// The money and the standings of the companies, in the same order on every PC.
pub(super) fn values() -> impl Iterator<Item = (Item, i64)> {
    list();
    let money = firsts().filter_map(|player| Some((Item::money(player), safe_balance(company(player))?)));
    let standings = firsts().flat_map(|player| {
        let own = company(player);
        (0..KNOWN_COUNT.get()).map(|i| KNOWN.at(i).1).filter_map(move |other| {
            let (_, _, item) = standing_item(own, other).filter(|_| other != own)?;
            (item.owner == player).then(|| (item, standing(own, other)))
        })
    });
    money.chain(standings)
}

/// `item` changes by `by`, through X4's own functions: its log, its events and its scripts see it.
pub(super) fn change(item: Item, by: i64) -> bool {
    let own = company(item.owner);
    CORRECTING.store(os::thread_id(), Relaxed);
    let done = match item.sort {
        Sort::Ware => inventory::change(item.owner, item.key, by),
        // nobody unlearns: a gain somebody else did not see stays
        Sort::Blueprint | Sort::Licence => by <= 0 || gains::gain(item),
        _ if own.is_null() => false,
        Sort::Money => change_money(own, by),
        Sort::Standing => change_standing(item.owner, own, item.key, by),
    };
    CORRECTING.store(0, Relaxed);
    done
}

/// `by` cents more, or less, for `company`.
fn change_money(company: Address, by: i64) -> bool {
    let pay = if by > 0 {
        Some(faction::proposed::function::ADD_MONEY.as_c_fn::<Pay>())
    } else {
        image::address(WITHDRAW).as_c_fn::<Pay>()
    };
    pay.is_some_and(|pay| {
        pay(company.value(), by.saturating_abs(), REWARD, 0, 0);
        true
    })
}

/// The standing of `company`, whose first player is `player`, with the faction of key `key` changes by `by` of our units,
/// within X4's limits. X4 tells its scripts of a standing only when it is its own player's: they give and take ranks, and
/// the licences that go with them. So it is set as that player's.
fn change_standing(player: u8, company: Address, key: u32, by: i64) -> bool {
    faction_with(key).is_some_and(|other| {
        let new = (standing(company, other) + by) as f64 / ONE;
        let set = faction::proposed::function::SET_RELATION.as_c_fn::<SetStanding>();
        let as_player = |body: &mut dyn FnMut()| mission_owners::as_player(u32::from(player), body);
        once(as_player, || {
            set(company.value(), other.value(), new.clamp(-1.0, 1.0) as f32, NO_REASON, 1);
        });
        true
    })
}

/// `change` is made once: inside what `enter` opens, or without it when that is refused (nobody plays that player).
fn once(enter: impl FnOnce(&mut dyn FnMut()) -> Option<()>, change: impl Fn()) {
    let mut is_made = false;
    let _: Option<()> = enter(&mut || {
        change();
        is_made = true;
    });
    if !is_made {
        change();
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec;

    use super::*;

    /// The words of a node: its links, its key and as much of its faction as is read.
    const WORDS: usize = 16;
    /// X4 9.00's factions, the visitors in the middle of its order.
    const NODES: usize = 148;
    /// The first visitor's place.
    const FIRST: usize = 41;

    /// A standing is set once: inside its player's scope, also when that does not close as it should, and without it when
    /// it is refused.
    #[test]
    fn a_standing_is_set_once() {
        for (opens, closes) in [(true, true), (true, false), (false, false)] {
            let made = Cell::new(0);
            let enter = |body: &mut dyn FnMut()| {
                if opens {
                    body();
                }
                closes.then_some(())
            };
            once(enter, || made.set(made.get() + 1));
            assert_eq!(made.get(), 1);
        }
    }

    /// A ship pays from the company whose account it points at, not from one of its own, and never from a company
    /// without an account.
    #[test]
    fn a_ship_pays_from_its_company() {
        let word = |bytes: usize| bytes / 8;
        let at = |words: &[u64]| Address::new(words.as_ptr() as usize);
        let accounts = [5u64, 7, 0].map(|handle| {
            let mut data = vec![0u64; 128];
            data[word(faction_data::proposed::ACCOUNT_HANDLE)] = handle;
            data
        });
        let factions = [0, 1, 2].map(|i| {
            let mut faction = vec![0u64; 128];
            faction[word(faction::proposed::DATA)] = at(&accounts[i]).value() as u64;
            faction
        });
        let companies = || [Address::NULL, at(&factions[2]), at(&factions[0]), at(&factions[1])].into_iter();
        let mut ship = vec![0u64; 256];
        ship[word(container::ACCOUNT)] = 7;
        assert_eq!(among(at(&ship), companies()), Some(at(&factions[1])));
        ship[word(container::OWNS_ACCOUNT)] = 1;
        assert_eq!(among(at(&ship), companies()), None);
        ship[word(container::OWNS_ACCOUNT)] = 0;
        ship[word(container::ACCOUNT)] = 0;
        assert_eq!(among(at(&ship), companies()), None);
    }

    /// Teladi and five others stand behind the hundred visitors in X4's order: the whole list was cut before them
    /// (24 Dec), and no standing with them reached the other players.
    #[test]
    fn those_behind_the_visitors_are_found() {
        let mut memory = vec![[0u64; WORDS]; NODES + 1];
        let base = memory.as_ptr() as u64;
        let place = |i: usize| base + (i * WORDS * 8) as u64;
        let word = |bytes: usize| bytes / 8;
        // a tree as X4's: the middle one above, the rest to its sides
        let mut open = vec![(0, NODES, NODES, node::proposed::LEFT)];
        while let Some((from, to, parent, side)) = open.pop() {
            if from < to {
                let middle = from.midpoint(to);
                memory[parent][word(side)] = place(middle);
                open.push((from, middle, middle, node::proposed::LEFT));
                open.push((middle + 1, to, middle, node::proposed::RIGHT));
            }
        }
        for (i, words) in memory.iter_mut().enumerate().take(NODES) {
            let visitor = (FIRST..FIRST + 100).contains(&i);
            let faction = node::proposed::FACTION;
            words[word(faction + faction::proposed::ID_HASH)] = 1 + i as u64;
            words[word(faction + faction::proposed::ID)] = u64::from_le_bytes(*b"visitor0");
            words[word(faction + faction::proposed::NAME_SIZE)] = if visitor { VISITOR_LENGTH } else { 7 };
        }
        let mut known = vec![(0, Address::NULL); FACTIONS];
        let count = read_tree(Address::new(place(NODES) as usize), &mut known);
        let keys: vec::Vec<u32> = known[..count].iter().map(|known| known.0).collect();
        let expected: vec::Vec<u32> = (0..FIRST).chain(FIRST + 100..NODES).map(|i| 1 + i as u32).collect();
        assert_eq!(keys, expected);
        assert_eq!(known[0].1.value() as u64, place(0) + node::proposed::FACTION as u64);
        assert_eq!(read_tree(Address::new(place(NODES) as usize), &mut known[..5]), 5);
    }
}
