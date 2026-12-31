//! A slot's faction (its company, else the owner of its ship now, the same on every client) and a faction's balance, read as X4's
//! GetPlayerMoney reads the player's: the faction's data, its account handle, the account, its balance getter.
use x4::{Address, AtomicU32, AtomicU64, Ordering, data, image};

use super::c_api;
use super::types::{Balance, PLAYER_SLOTS};

/// No company kept for a slot.
#[allow(clippy::declare_interior_mutable_const)]
const NO_COMPANY: AtomicU64 = AtomicU64::new(0);
/// Each slot's company as last read from its ship (slot k at k - 1; uitrade_slot_company).
static SLOT_COMPANY: [AtomicU64; PLAYER_SLOTS as usize] = [NO_COMPANY; PLAYER_SLOTS as usize];
/// The slots (bit k - 1) whose company is settled: no ship they fly, gave away or were given changes it any more.
static SETTLED: AtomicU32 = AtomicU32::new(0);
/// No number for a slot.
#[allow(clippy::declare_interior_mutable_const)]
const NO_NUMBER: AtomicU32 = AtomicU32::new(0);
/// The number in a settled company's own ID (uitrade_slot_number).
static SLOT_NUMBER: [AtomicU32; PLAYER_SLOTS as usize] = [NO_NUMBER; PLAYER_SLOTS as usize];

/// The number in a company's ID: 12 for `x4lan_player12`, 0 for X4's player's company (uitrade_id_number).
fn id_number(id: &[u8]) -> u32 {
    let digits = id.strip_prefix(b"x4lan_player").unwrap_or_default();
    digits
        .iter()
        .take_while(|digit| digit.is_ascii_digit())
        .fold(0u32, |number, digit| number.wrapping_mul(10).wrapping_add(u32::from(digit - b'0')))
}

/// Slot `slot`'s faction: its settled company; else its ship's owner while that is a player's company, else the company
/// the slot last had while X4 still holds it, else the owner (None without one) (uitrade_slot_faction).
pub fn slot_faction(slot: u32) -> Option<Address> {
    if slot < 1 || slot > c_api::slot_count() || slot > PLAYER_SLOTS {
        return None;
    }
    let runtime = c_api::slot_runtime(slot);
    let ship = if runtime == 0 { Address::NULL } else { c_api::component_of(runtime) };
    let owner = if ship.is_null() { Address::NULL } else { c_api::owner(ship) };
    // A sold ship (the yard's faction owns it), a captured or a destroyed one never makes another faction the slot's
    // own: the owner's report of 19 Dec (every station of the yard's faction shown as his, his money that faction's).
    let kept = &SLOT_COMPANY[slot as usize - 1];
    // Nor does a ship given to another player give its giver the other's company, with its windows and its money.
    let settled = Address::new(kept.load(Ordering::SeqCst) as usize);
    if SETTLED.load(Ordering::SeqCst) >> (slot - 1) & 1 != 0
        && !settled.is_null()
        && (owner == settled || c_api::faction_held(settled) != 0)
    {
        return Some(settled);
    }
    if !owner.is_null() && c_api::company_named(owner) != 0 {
        let value = owner.value() as u64;
        if kept.load(Ordering::Relaxed) != value {
            kept.store(value, Ordering::SeqCst);
        }
        return Some(owner);
    }
    let company = Address::new(kept.load(Ordering::SeqCst) as usize);
    let faction = if !company.is_null() && c_api::faction_held(company) != 0 { company } else { owner };
    Some(faction).filter(|f| !f.is_null())
}

/// Slot `slot`'s company is this one from now on, whatever ship it flies or gives away (the session's plan; a joiner's
/// slot: as on the session's PCs). An empty ID: not settled, nothing kept (a new world). False for a slot out of range or
/// a company X4 does not hold (uitrade_company_keep).
pub fn company_keep(slot: u32, id: &[u8]) -> bool {
    if slot < 1 || slot > c_api::slot_count() || slot > PLAYER_SLOTS {
        return false;
    }
    let bit = 1 << (slot - 1);
    if id.is_empty() {
        SETTLED.fetch_and(!bit, Ordering::SeqCst);
        SLOT_COMPANY[slot as usize - 1].store(0, Ordering::SeqCst);
        return true;
    }
    let company = c_api::company_by_id(id);
    if !company.is_null() {
        SLOT_COMPANY[slot as usize - 1].store(company.value() as u64, Ordering::SeqCst);
        SLOT_NUMBER[slot as usize - 1].store(id_number(id), Ordering::SeqCst);
        SETTLED.fetch_or(bit, Ordering::SeqCst);
    }
    !company.is_null()
}

/// `ship`, the one slot `slot` flew last, is another player's company's now (they gave it away, or it was taken) and they
/// sit at no post in it: a ship like any other of its new owner's, by this slot no player's ship any more. The one rule for
/// everything that knows a player by their ship: orders, seats, shots, notices (uitrade_ship_given).
pub fn ship_given(slot: u32, ship: Address) -> bool {
    friends_ship(slot, ship) && c_api::sits_in(slot, ship) == 0
}

/// `ship` belongs to another player's company than slot `slot`'s (uitrade_friends_ship). World state, the same on every
/// client at a tick. False in one shared company, and for a ship X4's own factions have (sold: X4 refuses by its owner).
pub fn friends_ship(slot: u32, ship: Address) -> bool {
    if ship.is_null()
        || !(1..=PLAYER_SLOTS).contains(&slot)
        || SETTLED.load(Ordering::SeqCst) >> (slot - 1) & 1 == 0
    {
        return false;
    }
    let settled = Address::new(SLOT_COMPANY[slot as usize - 1].load(Ordering::SeqCst) as usize);
    if settled.is_null() {
        return false;
    }
    let owner = c_api::owner(ship);
    !owner.is_null() && owner != settled && c_api::company_named(owner) != 0
}

/// Two players have different companies (uitrade_companies_differ). World state, the same on every client at a tick.
pub fn companies_differ() -> bool {
    let settled = SETTLED.load(Ordering::SeqCst);
    let mut companies = (0..PLAYER_SLOTS)
        .filter(|&k| settled >> k & 1 != 0)
        .map(|k| SLOT_COMPANY[k as usize].load(Ordering::SeqCst))
        .filter(|&company| company != 0);
    companies.next().is_some_and(|first| companies.any(|company| company != first))
}

/// The number of slot `slot`'s settled company, the same in every save and whoever sits in the slot; of a slot without one 0
/// while all players share a company, else None (uitrade_company_number: -1). World state, the same on every client at a tick.
pub fn company_number(slot: u32) -> Option<u32> {
    if (1..=PLAYER_SLOTS).contains(&slot) && SETTLED.load(Ordering::SeqCst) >> (slot - 1) & 1 != 0 {
        return Some(SLOT_NUMBER[slot as usize - 1].load(Ordering::SeqCst));
    }
    (!companies_differ()).then_some(0)
}

/// `faction`'s balance in cents (uitrade_balance). X4's dummy account counts as none: its balance getter draws
/// from the thread's RNG, and a read must not.
pub fn balance(faction: Address) -> Balance {
    if faction.is_null() {
        return Balance::Unread;
    }
    let Some(faction_data) = faction.offset(data::faction::proposed::DATA).read::<usize>() else {
        return Balance::Unread;
    };
    if faction_data == 0 {
        return Balance::Unread;
    }
    let handle = Address::new(faction_data).offset(data::faction_data::proposed::ACCOUNT_HANDLE);
    let account = c_api::account_of(handle);
    if account.is_null() {
        return Balance::NoAccount;
    }
    let base = c_api::image_base();
    let dummy = image::address_in(base, data::account::global::NULL_ACCOUNT.rva).read::<usize>();
    if dummy == Some(account.value()) {
        return Balance::NoAccount;
    }
    let Some(vtable) = account.read::<usize>().filter(|&vtable| vtable != 0) else {
        return Balance::Unread;
    };
    let getter_at = Address::new(vtable).offset(data::account::proposed::slot::BALANCE.offset());
    let Some(getter) = getter_at.read::<usize>().filter(|&getter| getter != 0) else {
        return Balance::Unread;
    };
    let getter = Address::new(getter);
    if getter == image::address_in(base, data::dummy_account::proposed::function::BALANCE.rva) {
        return Balance::NoAccount;
    }
    Balance::Cents(c_api::call_balance(getter, account))
}
