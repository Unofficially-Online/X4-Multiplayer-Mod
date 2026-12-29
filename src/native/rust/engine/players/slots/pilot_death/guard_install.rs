//! The game over guard, pre-kill player evacuation, and the install/restore of every site of the module
//! (C's pdeath_game_over, pdeath_kill_guard, pdeath_guard_install, pdeath_restore).
//!
//! Neither U::Component::KillRecursive reaching U::Player nor U::Player::vfunc9 reaching GameOver ends the
//! multiplayer session:
//! - Before KillRecursive marks a dying room/ship/station/suit containing slot 1's U::Player (or U::Player
//!   itself), `kill_guard` evacuates slot 1 via X4's own emergency eject (`0x70efd0(player, 1, 1, 1, 1)`),
//!   which synchronously teleports the player into a spacesuit so camera, HUD, computer and `+0xd1/+0xd3`
//!   stay valid, and flags slot 1 for deterministic `pilot_death` respawn on the next pass. A direct kill on
//!   `player1` is also spared (`true`) so KillRecursive cannot mark it dying or destroy its camera/children.
//! - If `U::Player::vfunc9`'s GameOver call (`0x70498a`) is still reached (e.g. without `pilot_foot_body`,
//!   from a unit test, or for a slot 2..N player), `game_over` records the hit and flags the affected slot
//!   for deterministic respawn without stopping the session.
use x4::data::{component, player, space_suit};
use x4::guard::{Filter, catch};
use x4::{Address, Ordering, image};

use super::c_api::{self, EjectFn};
use super::callbacks::CALLBACKS;
use super::dying;
use super::state::STATE;

/// Slot 1's live U::Player pointer (test override, then pslot_p1, then pnat_player).
fn player1() -> Address {
    let test = STATE.vehicle_player_test.get();
    if !test.is_null() {
        return test;
    }
    let first = c_api::first_player();
    if first.is_null() { c_api::native_player() } else { first }
}

/// Lifecycle byte at Component+0xd3 is nonzero (1 dying, 2 dead).
fn player_dying(player: Address) -> bool {
    !player.is_null() && player.offset(component::LIFECYCLE).read::<u8>().is_some_and(|life| life != 0)
}

/// Record slot mask in `player_killed_mask` (and `player_killed_no_stay` when appropriate).
fn mark_killed(mask: i32, no_stay: bool) {
    STATE.player_killed_mask.fetch_or(mask, Ordering::SeqCst);
    if no_stay {
        STATE.player_killed_no_stay.fetch_or(mask, Ordering::SeqCst);
    }
}

/// Pure decision helper: whether a player-killed death should skip spacesuit stay and respawn into a ship.
pub fn player_killed_no_stay(in_suit: bool, delay: u32) -> bool {
    in_suit || delay != 0
}

/// Pure decision helper: resolve the bitmask of slots killed when GameOver fires.
pub fn resolve_killed_mask(slot1_dying: bool, other_dying_mask: u32) -> i32 {
    let mut mask = other_dying_mask;
    if slot1_dying {
        mask |= 1;
    }
    if mask == 0 {
        mask = 1;
    }
    mask as i32
}

/// Atomically take and clear slot `k`'s pending player-killed flag and its `no_stay` preference.
pub fn take_player_killed(k: u32) -> (bool, bool) {
    let bit = 1i32 << (k - 1);
    let was = STATE.player_killed_mask.fetch_and(!bit, Ordering::SeqCst);
    let no_stay = STATE.player_killed_no_stay.fetch_and(!bit, Ordering::SeqCst);
    (was & bit != 0, no_stay & bit != 0)
}

/// X4's game over call in U::Player::vfunc9, re-pointed here: never ends the session; identifies which
/// slot's U::Player was killed and flags it for deterministic respawn on the next `pdeath_pass`.
pub fn game_over() {
    c_api::game_overs_add();
    let mut others = 0u32;
    let count = c_api::slot_count();
    let mut k = 2;
    while k <= count {
        if player_dying(c_api::slot_player(k)) {
            others |= 1u32 << (k - 1);
        }
        k += 1;
    }
    let mask = resolve_killed_mask(player_dying(player1()), others);
    mark_killed(mask, c_api::delay() != 0);
}

/// Run X4's emergency eject (`0x70efd0(player, 1, 1, 1, 1)`) or the test override inside a fault guard.
fn evacuate_player(player_obj: Address) -> bool {
    let eject = if let Some(test) = CALLBACKS.eject_test.get() {
        Some(test)
    } else if STATE.pins_checked.get() == 1 && !image::base().is_null() {
        image::address(player::proposed::function::EJECT.rva).as_c_fn::<EjectFn>()
    } else {
        None
    };
    let Some(eject) = eject else {
        return false;
    };
    STATE.evacuating.store(1, Ordering::SeqCst);
    let ok = catch(Filter::AccessViolation, || eject(player_obj.as_c().cast(), 1, 1, 1, 1)).is_ok();
    STATE.evacuating.store(0, Ordering::SeqCst);
    if ok {
        STATE.player_evacs.fetch_add(1, Ordering::SeqCst);
    }
    ok
}

/// Called from KillRecursive's spare_on_kill hook (`0x3e525b`): evacuates slot 1 via emergency eject if
/// `component` is slot 1's U::Player or an ancestor of it, and returns true to spare a direct kill of player1.
pub fn kill_guard(component: Address) -> bool {
    if c_api::armed() == 0 || c_api::failed() != 0 || component.is_null() {
        return false;
    }
    if STATE.evacuating.load(Ordering::SeqCst) != 0 {
        return false;
    }
    let p1 = player1();
    if p1.is_null() || p1.offset(component::LIFECYCLE).read::<u8>() != Some(0) {
        return false;
    }
    let base = c_api::native_base();
    let suit_vt =
        (!base.is_null()).then(|| image::address_in(base, space_suit::global::SPACESUIT_VTABLE.rva));
    let mut found = false;
    let mut in_suit = dying::in_active_suit(1);
    let mut cur = p1;
    for _ in 0..32 {
        if !in_suit
            && let Some(vt) = suit_vt
            && cur.read::<Address>() == Some(vt)
        {
            in_suit = true;
        }
        if cur == component {
            found = true;
            break;
        }
        let Some(parent) = cur.offset(component::PARENT.offset).read::<Address>() else {
            break;
        };
        if parent.is_null() {
            break;
        }
        cur = parent;
    }
    if !found {
        return false;
    }
    if c_api::on_ui_thread() != 0 {
        let _ = evacuate_player(p1);
    }
    mark_killed(1, player_killed_no_stay(in_suit, c_api::delay()));
    component == p1
}

/// The pass's first call: the guard, then every site of the module where this image has it, in C's order.
pub fn install() -> bool {
    if c_api::guard_installed() != 0 {
        return true;
    }
    if c_api::page().is_null() && c_api::page_alloc().is_null() {
        return false;
    }
    if c_api::guard_site_install() == 0 {
        return false;
    }
    // When pilot_foot_body is not armed, opportunistically hook KillRecursive's spare_on_kill site here so
    // slot 1 still evacuates cleanly before KillRecursive can destroy U::Player.
    if c_api::body_armed() == 0 && c_api::body_kill_installed() == 0 {
        let _ = c_api::body_kill_install();
    }
    c_api::poll_pins(); // before the entry's call site is re-pointed
    c_api::events_pins(); // MD's object and room events for a slot's player
    c_api::deliver_scope_set(1); // ...and its due events in its scope
    c_api::enter_install(); // X4's entry of a suited player
    c_api::fade_install(); // the fade of an exit or an entry
    c_api::menu_install(); // the menu of a seat change
    c_api::zone_install(); // a flying slot's reference frame
    c_api::did_install(); // what a slot's ship did
    c_api::collect_install(); // what a slot's ship picks up
    c_api::scan_install(); // a slot's player's scan and unlock progress
    c_api::scan_posts_install(); // ...and its posts
    super::scan_view::install(); // ...and its screen test in a slot's own view (after the posts: the body's pin)
    c_api::computer_install(); // a slot's ship computer's signals (after the UI replay's pins)
    c_api::guard_installed_set(1);
    true
}

/// At the stop: every site back, in the reverse order of the install; the guard's call last.
pub fn restore() {
    c_api::deliver_scope_set(0);
    c_api::due_restore();
    c_api::place_restore();
    c_api::now_restore();
    c_api::objcond_restore();
    c_api::computer_restore();
    super::scan_view::restore();
    c_api::scan_posts_restore();
    c_api::scan_restore();
    c_api::did_restore();
    c_api::collect_restore();
    c_api::zone_restore();
    c_api::menu_restore();
    c_api::fade_restore();
    c_api::enter_restore();
    if c_api::body_armed() == 0 && c_api::body_kill_installed() != 0 {
        let _ = c_api::body_kill_uninstall();
    }
    if c_api::guard_installed() != 0 && c_api::guard_site_uninstall() != 0 {
        c_api::guard_installed_set(0);
    }
}

#[cfg(test)]
mod tests {
    use super::{player_killed_no_stay, resolve_killed_mask};

    /// Verify dying slots resolve into the expected bitmask with slot 1 as fallback.
    #[test]
    fn player_killed_mask_identifies_dying_slots_with_slot1_default() {
        assert_eq!(resolve_killed_mask(false, 0), 1);
        assert_eq!(resolve_killed_mask(true, 0), 1);
        assert_eq!(resolve_killed_mask(false, 2), 2);
        assert_eq!(resolve_killed_mask(true, 2), 3);
        assert_eq!(resolve_killed_mask(false, 4), 4);
    }

    /// Verify ship respawn is forced whenever delay is active or the player was in a spacesuit.
    #[test]
    fn player_killed_no_stay_forces_ship_respawn_when_delay_or_suit() {
        assert!(!player_killed_no_stay(false, 0));
        assert!(player_killed_no_stay(false, 300));
        assert!(player_killed_no_stay(true, 0));
        assert!(player_killed_no_stay(true, 300));
    }
}
