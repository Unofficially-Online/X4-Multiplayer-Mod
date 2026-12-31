//! One pass, inside pilot_before_release_using with suppress on (frame thread): the slot modules in a fixed
//! order, then the window's steps: park at take, install at start-2, check every live pass, uninstall at stop+1.
use x4::c::is;
use x4::{Address, CText};

use super::c_api::{self, *};
use super::pieces_install::{install_on, install_shipless, uninstall};
use super::pieces_verify::check;
use super::types::SUPPRESS_LEAD_TICKS;
use super::{fail, on, stock};
use crate::perf::sector_owner;

/// The slot modules before the window's steps, in C's order; false when one refused (its stage set).
fn slot_modules(tick: u64, controller: Address) -> bool {
    // A failure found outside the pass stops here, on the frame thread, with its own stage and reason.
    if stock() && is(failed()) && !fail_stage().is_null() {
        return fail(fail_stage());
    }
    // UI reloads wait from the session's first step to the stop: this pass comes before X4's test of the flag
    // in the same frame.
    if tick <= pilot_stop() && !on(reload_hold_pass(tick)) {
        return fail(reload_hold_why());
    }
    // A slot's ship died: before the pieces below rely on it.
    if stock() && on(death_armed()) && !on(death_pass(tick, controller)) {
        return fail(death_why());
    }
    // The UI replay: its hooks from the session's first pass.
    if stock() && on(replay_armed()) && !on(replay_pass(tick)) {
        return fail(replay_why());
    }
    // This client's own slot's presentation: from the window start to stop+1, before the release.
    if stock() && on(present_armed()) && !on(present_pass(tick)) {
        return fail(present_why());
    }
    // Slots 2..N's bodies in the tree: off before the release, on after the seats.
    if stock() && on(body_armed()) && !on(body_pass(tick, 0)) {
        return fail(body_why());
    }
    // X4 connecting a slot's player on foot or giving it a camera stops here, before the walking checks.
    if stock() && on(teleport_armed()) && !on(teleport_pass(tick)) {
        return fail(teleport_why());
    }
    // Slots 2..N on foot: the walking update's call site from take on, back at stop+1.
    if stock() && on(foot_slots_armed()) && !on(foot_slots_pass(tick)) {
        return fail(foot_slots_why());
    }
    if stock() && (stock_slot_mask() & !1u32) != 0 && !on(slots_pass(tick)) {
        return fail(slots_why());
    }
    if stock() && on(body_armed()) && !on(body_pass(tick, 1)) {
        return fail(body_why());
    }
    true
}

/// Stock aim and the stock view from the first pass of the session (neutral until the first replayed record).
fn stock_aim_and_view() -> bool {
    let failed_stage = fail_stage();
    if !failed_stage.is_null() {
        return fail(failed_stage);
    }
    if !on(aim_installed()) {
        if !on(aim_install()) {
            return fail(CText::of(c"stock_aim_install"));
        }
    } else if !on(aim_intact()) {
        return fail(CText::of(c"stock_aim_lost"));
    }
    if !on(view_installed()) {
        if !on(view_install()) {
            return fail(CText::of(c"stock_view_install"));
        }
    } else if !on(view_intact()) {
        return fail(CText::of(c"stock_view_lost"));
    }
    true
}

/// Where slot 1 is at the take: in X4's PlayerController (the occupied ship), at a post / docked / walking off
/// its ship, or walking with no ship yet (a shipless start).
enum Post {
    /// The stock slot is the occupied ship: the install takes X4's PlayerController.
    Controller,
    /// Slot 1 at a secondary post of, docked in or walking off the stock slot's ship (no PlayerController).
    Ship(Address),
    /// A shipless start: slot 1 walks with no ship until it sits down in one (the 'lost' state of a walking slot 1
    /// whose ship died), then pilot_death's vehicle adoption makes that ship the slot's.
    Shipless,
}

/// Slot 1's form at the take. Err when it is none of them (stock_slot_not_occupied).
fn post_ship(tick: u64, controller: Address) -> Result<Post, ()> {
    let slot = stock_slot();
    if !stock() || !(slot == 0 || slot > pilot_slot_count() || slot_player(slot - 1) == 0) {
        return Ok(Post::Controller);
    }
    let slot = stock_slot();
    if slot == 0 || slot > pilot_slot_count() {
        return Err(());
    }
    if slot_object(slot - 1).is_null() {
        if controller.is_null()
            && is(slot_shipless(slot - 1))
            && on(foot_walking_start(tick, controller, Address::NULL))
        {
            return Ok(Post::Shipless);
        }
        return Err(());
    }
    let object = slot_object(slot - 1);
    if !on(foot_post_start(tick, controller, object))
        && !on(foot_docked_start(tick, controller, object))
        && !on(foot_walking_start(tick, controller, object))
    {
        return Err(());
    }
    Ok(Post::Ship(slot_object(stock_slot() - 1)))
}

/// start-2: the controls still parked, the stock slot occupied, every piece installed, then live.
fn go_live(tick: u64, controller: Address, controls: &Controls, present: bool) -> bool {
    // Pass Address::NULL (matching start_controls): go_live runs before install_on patches
    // AGENT_HAS_AUTHORITY (0xd8dd50), and unpatched 0xd8dd50 returns 0 when Flight Assist is OFF
    // even though flight == 0 and controls are parked.
    if !controls.check(Address::NULL, present) {
        return fail(CText::of(c"authority_lost"));
    }
    let post = match post_ship(tick, controller) {
        Ok(post) => post,
        Err(()) => return fail(CText::of(c"stock_slot_not_occupied")),
    };
    let installed = match post {
        Post::Ship(ship) => install_on(Address::NULL, ship),
        Post::Controller => install_on(controller, Address::NULL),
        Post::Shipless => install_shipless(),
    };
    if !installed {
        return fail(CText::of(c"native_install"));
    }
    if let Post::Shipless = post {
        first_lost(); // pilot_death: slot 1 walks without a ship (no death, no loss count); its first seat adopts
    }
    if stock() && on(foot_armed()) && !on(foot_pass()) {
        return fail(foot_why()); // the FIRST_PERSON swap
    }
    // Parked: flight control 0 on every client; records from this tick on.
    if stock() {
        stock_parked(tick);
    }
    controls.release(present); // contexts come back; pnat_space answers SPACE
    set_stage(CText::of(c"live"));
    true
}

/// Stock mode's replays of a live pass, slot 1's to the UI replay's.
fn replays(tick: u64) -> bool {
    let mut why = CText::of(c"stock");
    set_replay_phase(1);
    early_delay(tick);
    if !early_stage(tick, &mut why) || !stock_frame(tick, &mut why) {
        return fail(why);
    }
    // Bodies off the tree before any get-up of this tick reaches X4 or a slot's scope.
    if on(body_armed()) && !on(body_guard(tick)) {
        return fail(body_why());
    }
    // Slot 1's scan.
    if on(scan_armed())
        && tick >= stock_first_apply()
        && let Some(now) = thread_time()
    {
        scan_frame_slot_one(now);
    }
    // Slot 1's deep scan.
    if on(deep_scan_on())
        && tick >= stock_first_apply()
        && let Some(now) = thread_time()
    {
        deep_scan_step(player(), now);
    }
    if tick >= stock_first_apply() {
        replay_target_sweep(player()); // slot 1's target that left the world
    }
    if (stock_slot_mask() & !1u32) != 0 && tick >= stock_first_apply() && !on(slots_replay(tick)) {
        return fail(if on(foot_failed()) { foot_why() } else { slots_why() });
    }
    sector_owner::players_came(); // whom the replay took into a sector one PC works out, before their word is made
    if on(foot_slots_armed()) {
        foot_slots_frame(); // slots 2..N on foot: this tick's receipt part
    }
    if on(replay_armed()) && !replay_frame(tick, &mut why) {
        return fail(why);
    }
    early_note(tick);
    if on(stock_capturing()) && tick > pilot_delay() {
        input_times_apply(tick - pilot_delay());
    }
    set_replay_phase(0);
    stock_local_drain(); // scripted local keys, after the replay
    true
}

/// Only stock multiplayer has controllers to park before the normal take.
fn early_stock(mode_stock: bool, slots: u32) -> bool {
    mode_stock && slots & !1 != 0
}

/// Keep the canonical ship parked until the dispatcher takes over. A walking start can wait for take.
pub fn start_controls(tick: u64, take: u64, present: bool, controls: Controls) -> bool {
    if tick > take {
        return true;
    }
    if tick < take && (!early_stock(stock(), stock_slot_mask()) || (!present && !on(controls_owned()))) {
        return true;
    }
    if !on(controls_owned()) {
        if !controls.take(present) {
            return fail(CText::of(c"controls_take"));
        }
    } else {
        // The seats at take-1 can request contexts in their own banks: withdraw them in that same pass
        // too (X4 delivers SPACE on the next input update, before the authority check at take).
        if (tick == take || tick.wrapping_add(1) == take) && !controls.withdraw_at_take(present) {
            return fail(CText::of(c"controls_take"));
        }
        if !controls.check(Address::NULL, present) {
            return fail(CText::of(c"authority_lost"));
        }
    }
    set_stage(CText::of(if tick == take { c"parked" } else { c"startup_hold" }));
    true
}

/// pnat_pass: one pass of the schedule; false stops the session (the stage names why).
pub fn pass(tick: u64, controller: Address, controls: Controls) -> bool {
    let present = !controller.is_null();
    let take = c_api::pilot_start().wrapping_sub(u64::from(SUPPRESS_LEAD_TICKS));
    if stock() {
        c_api::head_frame();
    }
    if stock() && tick <= pilot_stop() {
        c_api::stock_fly_step(); // each player's own flight options (pilot_stock/c_kept_flight.h)
        c_api::stock_settings_hold();
    }
    if !slot_modules(tick, controller) {
        return false;
    }
    if stock() && tick <= pilot_stop() && !stock_aim_and_view() {
        return false;
    }
    if tick <= take {
        return start_controls(tick, take, present, controls);
    }
    if tick == take.wrapping_add(1) {
        return go_live(tick, controller, &controls, present);
    }
    if tick > take.wrapping_add(1) && tick <= pilot_stop() {
        if stock() && on(foot_armed()) && !on(foot_pass()) {
            return fail(foot_why());
        }
        if !check(controller, controls) {
            return false;
        }
        return !stock() || replays(tick);
    }
    if tick == pilot_stop().wrapping_add(1) {
        uninstall();
        if !on(restored()) {
            return fail(CText::of(c"native_restore"));
        }
        // Controls go back through X4's own path: a share now, released in the next pass.
        set_stage(CText::of(if controls.take(present) { c"returning" } else { c"released" }));
        return true;
    }
    if tick == pilot_stop().wrapping_add(2) && on(controls_owned()) {
        controls.release(present);
        set_stage(CText::of(c"returned"));
    }
    true
}

#[cfg(test)]
/// Startup input ownership.
mod tests {
    use super::early_stock;

    /// The first stock player waits for the take, while other active slots keep moving.
    #[test]
    fn wait_for_take_unless_another_stock_slot_is_active() {
        assert!(!early_stock(false, 7));
        assert!(!early_stock(true, 1));
        assert!(early_stock(true, 3));
        assert!(early_stock(true, 128));
    }
}
