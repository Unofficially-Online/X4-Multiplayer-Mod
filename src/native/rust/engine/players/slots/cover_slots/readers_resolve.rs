//! The docked menu's four readers (X4 calls them on its UI thread through the entry jumps): slot k's answer on
//! client k's own UI, X4's own function (the trampoline) everywhere else.
use x4::{Address, CText, Ordering, data, os};

use super::answers_resolve::{can_for, coverable_for};
use super::c_api::{self, PLAYER_SLOTS};
use super::cover_read::{cover_of, entry, faction_id, has_cover, is_class};
use super::state::STATE;
use super::types::{READER_ABILITY, READER_CAN, READER_COVER, READER_COVERABLE};

/// This client's own page or view runs now, not a step nor what all PCs carry out together (an apply, the probe's frame).
pub(crate) fn is_own_phase() -> bool {
    os::thread_id() == c_api::ui_thread()
        && c_api::local_phase() != 0
        && c_api::replaying() == 0
        && c_api::probe_frame() == 0
}

/// The player the readers answer for: slot k's (k >= 2) on its own client, in that client's UI (a local
/// phase), never in an apply, the probe's frame or a slot's scope; NULL: X4's function (pcov_view_player).
fn view_player() -> Address {
    if let Some(test) = STATE.tests.view.get() {
        return c_api::call_view(test);
    }
    let k = c_api::present_slot();
    if c_api::installed() == 0
        || k < 2
        || k as usize > PLAYER_SLOTS
        || c_api::scope_slot() != 0
        || !is_own_phase()
    {
        return Address::NULL;
    }
    c_api::slot_player(k)
}

/// Counts a reader's call passed on to X4's function.
fn count_stock(reader: usize) {
    STATE.counts.reads_stock[reader].fetch_add(1, Ordering::SeqCst);
}

/// Counts a reader's answer for a slot's player.
fn count_slot(reader: usize) {
    STATE.counts.reads_slot[reader].fetch_add(1, Ordering::SeqCst);
}

/// GetObjectCoverAbilityFaction(id) for the view player: the ability's faction for that ship (pcov_ui_ability).
pub fn ability(id: u64) -> CText {
    let player = view_player();
    let ship = if player.is_null() { Address::NULL } else { c_api::component(id) };
    if ship.is_null() || !is_class(ship, data::class_id::proposed::SHIP) {
        count_stock(READER_ABILITY);
        return c_api::x4_reader_ability(id);
    }
    count_slot(READER_ABILITY);
    faction_id(c_api::x4_ability(player, ship))
}

/// IsPlayerCoverable(id) for the view player, when the object's slot 723 is X4's own (pcov_ui_coverable).
pub fn coverable(id: u64) -> u8 {
    let player = view_player();
    let object = if player.is_null() { Address::NULL } else { c_api::component(id) };
    if object.is_null()
        || !is_class(object, data::controllable::proposed::CLASS_CONTROLLABLE)
        || entry(object, data::controllable::slot::IS_PLAYER_COVERABLE_VSLOT) != c_api::coverable_fn()
    {
        count_stock(READER_COVERABLE);
        return c_api::x4_reader_coverable(id);
    }
    count_slot(READER_COVERABLE);
    coverable_for(player, object)
}

/// CanPlayerActivateCoverAbility() for the view player at the step's time (pcov_ui_can).
pub fn can() -> u8 {
    let player = view_player();
    let mut now = 0.0;
    if player.is_null() || c_api::time_now(&mut now) == 0 {
        count_stock(READER_CAN);
        return c_api::x4_reader_can();
    }
    count_slot(READER_CAN);
    can_for(player, now)
}

/// GetPlayerCoverFaction() for the view player: its cover's ID, "" when it wears none (pcov_ui_cover).
pub fn cover() -> CText {
    let player = view_player();
    if player.is_null() {
        count_stock(READER_COVER);
        return c_api::x4_reader_cover();
    }
    count_slot(READER_COVER);
    if !has_cover(player) {
        return CText::of(c"");
    }
    let faction = cover_of(player);
    if faction.is_null() { CText::of(c"") } else { faction_id(faction) }
}
