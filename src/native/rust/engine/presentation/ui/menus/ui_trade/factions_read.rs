//! A slot's faction (the owner of its ship now, the same on every client) and a faction's balance, read as X4's
//! GetPlayerMoney reads the player's: the faction's data, its account handle, the account, its balance getter.
use x4::{Address, AtomicU64, Ordering, data, image};

use super::c_api;
use super::types::{Balance, PLAYER_SLOTS};

/// No company kept for a slot.
#[allow(clippy::declare_interior_mutable_const)]
const NO_COMPANY: AtomicU64 = AtomicU64::new(0);
/// Each slot's company as last read from its ship (slot k at k - 1; uitrade_slot_company).
static SLOT_COMPANY: [AtomicU64; PLAYER_SLOTS as usize] = [NO_COMPANY; PLAYER_SLOTS as usize];

/// Slot `slot`'s faction: its ship's owner while that is a player's company, else the company the slot last had while
/// X4 still holds it, else the owner (None without one) (uitrade_slot_faction).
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
    if !owner.is_null() && c_api::company_named(owner) != 0 {
        kept.store(owner.value() as u64, Ordering::SeqCst);
        return Some(owner);
    }
    let company = Address::new(kept.load(Ordering::SeqCst) as usize);
    let faction = if !company.is_null() && c_api::faction_held(company) != 0 { company } else { owner };
    Some(faction).filter(|f| !f.is_null())
}

/// A joiner's slot keeps the company the session's PCs kept (its ship was sold before the join): false for a slot out of
/// range or a company X4 does not hold (uitrade_company_keep).
pub fn company_keep(slot: u32, id: &[u8]) -> bool {
    if slot < 1 || slot > c_api::slot_count() || slot > PLAYER_SLOTS {
        return false;
    }
    let company = c_api::company_by_id(id);
    if !company.is_null() {
        SLOT_COMPANY[slot as usize - 1].store(company.value() as u64, Ordering::SeqCst);
    }
    !company.is_null()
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
