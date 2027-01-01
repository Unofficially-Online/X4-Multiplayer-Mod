//! The arming (gate.pilot_death, before the first tick, after gate.pilot_stock) and the probe's calls: the
//! events since the last frame, MD's answers for a slot's suit and new ship.
use x4::data::options;
use x4::{Address, CText, Ordering};

use super::c_api;
use super::pins_verify::pins;
use super::scan;
use super::state::STATE;
use super::suit_state;
use super::types::{CREATING, TICK_MAX};
use crate::perf::sector_owner::arrivals;

/// Arm with the respawn delay in ticks (0: a dead slot stays dead) and the suit rule, the pins and images
/// first; an armed module answers again only for the same values. False: refused (pilot stock's why).
pub fn arm(delay: u32, suit: i32) -> bool {
    if c_api::armed() == 0 {
        if c_api::issued() != 0 {
            return refuse(c"death_after_first_tick");
        }
        if !pins() {
            return c_api::arm_refuse_pin(CText::of(c"pins_death")) != 0;
        }
        scan::body_look();
        suit_state::kit_use_image();
        suit_state::suit_use_image();
    }
    arm_using(delay, suit)
}

/// Arm on images already chosen (the tests' way in): the checks, then every count and record from zero.
pub fn arm_using(delay: u32, suit: i32) -> bool {
    if c_api::armed() != 0 {
        return (c_api::delay() == delay && c_api::suit() == suit) || refuse(c"death_rerun");
    }
    if c_api::stock_armed() == 0 {
        return refuse(c"death_without_stock");
    }
    if delay > TICK_MAX {
        return refuse(c"death_delay");
    }
    let Some(settings) = c_api::options_global().read::<Address>().filter(|at| !at.is_null()) else {
        return refuse(c"death_options");
    };
    if c_api::eject_allowed(settings.offset(options::proposed::TABLE), CText::of(c"emergencyeject")) == 0 {
        return refuse(c"death_eject_off");
    }
    reset(delay, suit);
    true
}

/// Every record and count from zero, the values armed, the module armed last.
fn reset(delay: u32, suit: i32) {
    c_api::records_clear();
    c_api::causes_counts_clear();
    c_api::delay_set(delay);
    c_api::suit_set(suit);
    c_api::dead_set(0);
    c_api::failed_set(0);
    c_api::stage_set(CText::of(c"armed"));
    c_api::why_set(CText::of(c"-"));
    c_api::events_clear();
    c_api::guard_installed_set(0);
    c_api::game_overs_clear();
    STATE.player_killed_mask.store(0, Ordering::SeqCst);
    STATE.player_killed_no_stay.store(0, Ordering::SeqCst);
    STATE.evacuating.store(0, Ordering::SeqCst);
    STATE.player_evacs.store(0, Ordering::SeqCst);
    c_api::seats_ended_clear();
    c_api::airlock_counts_clear();
    suit_state::kit_counts_clear();
    suit_state::suit_counts_clear();
    c_api::slot_respawn_armed_set(i32::from(delay != 0));
    c_api::armed_set(1);
}

/// Pilot stock's refusal with its why (always false, as C's 0).
fn refuse(why: &'static core::ffi::CStr) -> bool {
    c_api::arm_refuse(CText::of(why)) != 0
}

/// gate.pilot_death_frame: the events since the last call ("die:1,create:2,live:1"), NULL when none; the
/// text stays until the next event.
pub fn take_events() -> CText {
    if c_api::event_length() == 0 {
        return CText::NULL;
    }
    c_api::event_length_clear();
    c_api::events_text()
}

/// gate.pilot_death_suit: MD's suit for slot k (2..N), only while the slot waits for one.
pub fn suit_ship(k: u32, runtime: u64) -> bool {
    if c_api::armed() == 0 || c_api::suit() == 0 || k < 2 || k > c_api::slot_count() || runtime == 0 {
        return false;
    }
    if c_api::suit_tick(k) == 0 || c_api::suit_id(k) != 0 {
        return false;
    }
    c_api::suit_id_set(k, runtime);
    true
}

/// gate.pilot_death_ship: MD's new ship for slot k, only while it is being created and none came yet.
pub fn ship(k: u32, runtime: u64) -> bool {
    if c_api::armed() == 0 || k == 0 || k > c_api::slot_count() || runtime == 0 {
        return false;
    }
    arrivals::has_ship(k, runtime);
    if c_api::slot_state(k) != CREATING || c_api::respawn_id(k) != 0 {
        return false;
    }
    c_api::respawn_id_set(k, runtime);
    true
}

/// Pure schedule check for suit death / /respawn acceptance (unit-tested).
pub fn suit_die_accept(
    in_suit: bool,
    delay: u32,
    issued: u64,
    existing_due: u64,
    due_tick: u64,
    fast: bool,
) -> bool {
    if !in_suit || due_tick == 0 || due_tick <= issued {
        return false;
    }
    if fast && delay == 0 {
        return false;
    }
    if existing_due != 0 && (!fast || due_tick >= existing_due) {
        return false;
    }
    true
}

/// Schedule a spacesuit death (oxygen / hull floor) or /respawn for slot k at `due_tick`.
pub fn suit_die(k: u32, due_tick: u64, method: u32, fast: bool) -> bool {
    if !suit_die_accept(
        super::dying::in_active_suit(k),
        c_api::delay(),
        c_api::issued(),
        c_api::slot_suit_die_tick(k),
        due_tick,
        fast,
    ) {
        return false;
    }
    c_api::suit_die_set(k, due_tick, method, u32::from(fast));
    true
}

#[cfg(test)]
mod tests {
    use super::suit_die_accept;

    #[test]
    fn suit_die_schedule_rules() {
        // Requires being in a suit and due_tick > issued.
        assert!(!suit_die_accept(false, 300, 100, 0, 115, false));
        assert!(!suit_die_accept(true, 300, 100, 0, 100, false));
        assert!(!suit_die_accept(true, 300, 100, 0, 0, false));
        assert!(suit_die_accept(true, 300, 100, 0, 115, false));
        // Normal oxygen suit-death still works when delay == 0 (leaves slot dead without stop 163/161).
        assert!(suit_die_accept(true, 0, 100, 0, 115, false));
        // /respawn (fast) requires delay > 0 so a replacement ship can be created.
        assert!(!suit_die_accept(true, 0, 100, 0, 101, true));
        assert!(suit_die_accept(true, 300, 100, 0, 101, true));
        // Duplicate suit_die ignored; earlier /respawn may override a later oxygen death.
        assert!(!suit_die_accept(true, 300, 100, 115, 110, false));
        assert!(!suit_die_accept(true, 300, 100, 115, 115, true));
        assert!(suit_die_accept(true, 300, 100, 115, 101, true));
    }
}
