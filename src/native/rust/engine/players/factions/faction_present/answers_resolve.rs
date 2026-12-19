//! The six patches' answers: shared knowledge, own property's info, a player faction's people, the UI's player
//! faction, its hostility test and the relation answer of an object; whose player faction the simulation has; a
//! session's pool factions.
use x4::c::{Opaque, c_int};
use x4::data::{character_faction_list as list, faction};
use x4::{Address, Ordering};

use super::c_api;
use super::state::STATE;
use super::tree_read::{bytes_equal, word};
use super::types::{POOL_PREFIX, SHORT_TEXT};

/// The inline list's bytes: two faction pointers, then its capacity and size.
const LIST_BYTES: usize = list::proposed::SIZE + 8;
/// The smallest id size of a pool faction (the prefix and at least one digit).
const POOL_ID_MIN: u64 = POOL_PREFIX.len() as u64;

/// Whether `known_to` should fall back to Player 1's faction when the slot's own faction does not know a set.
fn fallback_allowed(
    known: u8,
    scope_open: bool,
    own_faction: bool,
    on_ui_thread: bool,
    either: bool,
) -> bool {
    known == 0 && scope_open && own_faction && on_ui_thread && either
}

/// The "known to" entry: X4's own test; inside the scope the slot's own faction also knows what the simulation's
/// player faction knows unless company vision is active (fpres_known_to).
pub fn known_to(set: Opaque, faction_at: Opaque) -> u8 {
    let original = c_api::known_original();
    let mut known = c_api::known_call(original, set, faction_at);
    if fallback_allowed(
        known,
        c_api::open() != 0,
        faction_at.value() == STATE.own.get().value(),
        x4::os::thread_id() == c_api::ui_thread(),
        super::vision_apply::either_allowed(set),
    ) && c_api::known_call(original, set, c_api::canonical()) != 0
    {
        STATE.known_shared.fetch_add(1, Ordering::SeqCst);
        known = 1;
    }
    known
}

/// X4's player faction as the simulation knows it, whatever scope holds another in g_PlayerFaction now
/// (fpres_true_player).
pub fn true_player() -> Opaque {
    if c_api::open() != 0 {
        return c_api::canonical();
    }
    if c_api::sim_slot() != 0 {
        return c_api::sim_saved();
    }
    if c_api::trade_scope_open() != 0 {
        return c_api::trade_scope_saved();
    }
    if c_api::mission_faction_open() != 0 {
        return c_api::mission_faction_saved();
    }
    if c_api::faction_view_open() != 0 {
        return c_api::faction_view_saved();
    }
    let cell = c_api::cell();
    if cell.is_null() { Opaque::NULL } else { Opaque::of_value(cell.load_plain::<usize>()) }
}

/// A player's own faction of this session, by its id x4lan_player<k> (fpres_pool_faction).
pub fn pool_faction(faction_at: Address) -> bool {
    let size = word(faction_at.offset(faction::proposed::NAME_SIZE));
    let capacity = word(faction_at.offset(faction::proposed::ID_CAPACITY));
    capacity < SHORT_TEXT
        && size > POOL_ID_MIN
        && size < SHORT_TEXT
        && bytes_equal(faction_at.offset(faction::proposed::ID), POOL_PREFIX)
}

/// The "info unlocked" entry: a player's own faction's property is unlocked; the rest is X4's answer (fpres_info).
pub fn info(manager: Opaque, kind: c_int, component: Address) -> u8 {
    if !component.is_null() {
        let owner = c_api::owner_of(Opaque::of_value(component.value()));
        if !owner.is_null() && ((c_api::open() != 0 && owner == STATE.own.get()) || pool_faction(owner)) {
            STATE.info_own.fetch_add(1, Ordering::SeqCst);
            return 1;
        }
    }
    c_api::info_call(c_api::info_original(), manager, kind, component)
}

/// X4's tail call of the player object's owner (a cover's when covered), the UI's player faction: in client k's
/// scope on the UI thread the true player faction answers as the slot's own (presentation only; fpres_ui_owner).
pub fn ui_owner(player: Address) -> Address {
    let owner = c_api::owner_through_slot(player);
    if !owner.is_null()
        && c_api::open() != 0
        && owner.value() == c_api::canonical().value()
        && x4::os::thread_id() == c_api::ui_thread()
    {
        STATE.ui_owner_answers.fetch_add(1, Ordering::SeqCst);
        return STATE.own.get();
    }
    owner
}

/// X4's UI hostility test (relation colours): on the UI thread inside client k's scope (opened for the call);
/// counted: calls on the player character while its owner is moved (fpres_hostile).
pub fn hostile(faction_at: Address, object_at: Address, flag: u8) -> u8 {
    let original = c_api::hostile_original();
    if object_at.is_null() || !STATE.armed.is_set() || x4::os::thread_id() != c_api::ui_thread() {
        return c_api::hostile_call(original, faction_at, object_at, flag);
    }
    let mut entered = 0;
    // a test's stand-in: no scope
    if c_api::open() == 0 && STATE.hostile_test.get().is_none() {
        entered = c_api::local_enter();
        STATE.hostile_scoped.fetch_add(i64::from(entered), Ordering::SeqCst);
    }
    let answered = c_api::open() != 0 && STATE.moved.get() != 0 && object_at == STATE.player_open.get();
    STATE.hostile_answers.fetch_add(i64::from(answered), Ordering::SeqCst);
    let answer = c_api::hostile_call(original, faction_at, object_at, flag);
    c_api::local_leave(entered);
    answer
}

/// X4's relation answer of an object (the target monitor): on the UI thread inside client k's scope (opened
/// for the call); counted: calls while the player character's owner is moved (fpres_target).
pub fn target(out: Opaque, component: u64, connection: Opaque) -> Opaque {
    let original = c_api::target_original();
    if !STATE.armed.is_set() || x4::os::thread_id() != c_api::ui_thread() {
        return c_api::target_call(original, out, component, connection);
    }
    let mut entered = 0;
    // a test's stand-in: no scope
    if c_api::open() == 0 && STATE.target_test.get().is_none() {
        entered = c_api::local_enter();
    }
    let answered = c_api::open() != 0 && STATE.moved.get() != 0;
    STATE.target_answers.fetch_add(i64::from(answered), Ordering::SeqCst);
    let answer = c_api::target_call(original, out, component, connection);
    c_api::local_leave(entered);
    answer
}

/// The character lookup's entry: one faction that is a player's own is asked as the player faction (fpres_cast).
pub fn cast(
    definitions: Opaque,
    tags: Opaque,
    a3: Opaque,
    factions: Address,
    flag: u8,
    a6: Opaque,
) -> Opaque {
    let original = c_api::cast_original();
    if STATE.armed.is_set() && !factions.is_null() {
        let capacity = word(factions.offset(list::proposed::CAPACITY));
        let size = word(factions.offset(list::proposed::SIZE));
        if size == 1 {
            let data = if capacity == u64::from(list::proposed::INLINE_CAPACITY) {
                factions
            } else {
                Address::new(word(factions) as usize)
            };
            let first = if data.is_null() { 0 } else { word(data) };
            let player = true_player();
            if first != 0
                && !player.is_null()
                && first != player.value() as u64
                && (pool_faction(Address::new(first as usize))
                    || (c_api::open() != 0 && first == STATE.own.get().value() as u64))
            {
                let mut asked = [0u8; LIST_BYTES];
                asked[..8].copy_from_slice(&(player.value() as u64).to_le_bytes());
                let at = list::proposed::CAPACITY;
                asked[at..at + 8].copy_from_slice(&u64::from(list::proposed::INLINE_CAPACITY).to_le_bytes());
                let at = list::proposed::SIZE;
                asked[at..at + 8].copy_from_slice(&1u64.to_le_bytes());
                STATE.cast_player.fetch_add(1, Ordering::SeqCst);
                return c_api::cast_asked(original, [definitions, tags, a3], &mut asked, flag, a6);
            }
        }
    }
    c_api::cast_call(original, [definitions, tags, a3], factions, flag, a6)
}

#[cfg(test)]
mod tests {
    use super::fallback_allowed;
    use crate::players::factions::faction_present::vision_apply::either_allowed_when;

    /// Known-to fallback fires only when unknown, in the UI presentation scope for the own faction, and company vision is off.
    #[test]
    fn known_to_fallback_respects_company_vision_gate() {
        assert!(fallback_allowed(0, true, true, true, either_allowed_when(false)));
        assert!(!fallback_allowed(0, true, true, true, either_allowed_when(true)));
        assert!(!fallback_allowed(1, true, true, true, either_allowed_when(false)));
        assert!(!fallback_allowed(0, false, true, true, either_allowed_when(false)));
        assert!(!fallback_allowed(0, true, false, true, either_allowed_when(false)));
        assert!(!fallback_allowed(0, true, true, false, either_allowed_when(false)));
    }
}
