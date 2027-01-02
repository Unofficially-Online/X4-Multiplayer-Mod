//! K1 on every live pass: this client's controls-enabled and contexts-requested bytes, X4's refreshes, keys and
//! UI as its own slot wants them.
use x4::data::{player_controller, walking_bank};

use super::keys_apply;
use super::posts_resolve::{in_chair, in_pilot_seat, post_player, seated_off_controls};
use super::spaces_resolve::{canon_lock, k1, own_flies, own_seated, walk_controls};
use super::state::{STATE, count};
use super::types::{FootState, SPACE_RECORD_ID, kind};
use super::{at, base, c_api};

/// X4's "contexts requested" byte of the PlayerController.
fn contexts_requested() -> x4::Address {
    at(player_controller::global::INPUT_CONTEXTS_REQUESTED.rva)
}

/// This client's contexts, keys and UI as its own slot wants them (pfoot_k1_reconcile).
pub fn reconcile() {
    if !k1() || base().is_null() {
        return;
    }
    let flight = contexts_requested().load_plain::<u8>();
    let walking = at(walking_bank::global::CONTEXTS_REQUESTED.rva).load_plain::<u8>();
    let own = own_seated();
    let enabled = at(player_controller::global::INPUT_CONTROLS_STARTED.rva);
    // An open edge this client's own slot made true meanwhile: its own now, recorded.
    let held = STATE.k1_held.get();
    if held > 0 && !own {
        let _ = c_api::record_event(kind::SPACE, SPACE_RECORD_ID, 0);
        STATE.k1_held.set(0);
    } else if held < 0 && own_flies() {
        let _ = c_api::record_event(kind::SPACE, SPACE_RECORD_ID, 1);
        STATE.k1_held.set(0);
    }
    // The controls' enabled byte as this client's own slot has it, before X4's refresh reads it. Slot 1 seated
    // with X4's own PlayerController has it set, only while this window is active (cursor capture).
    let canon = c_api::capture_slot() < 2
        && own
        && STATE.state.get() == FootState::SEATED
        && c_api::canonical_holds_ours() != 0
        && c_api::focused() != 0;
    if own
        && enabled.load_plain::<u8>() == 0
        && (STATE.k1_held.get() > 0 || c_api::capture_slot() >= 2 || canon)
    {
        enabled.store_plain::<u8>(1);
        count(&STATE.k1_enabled);
    } else if !own
        && enabled.load_plain::<u8>() != 0
        && STATE.k1_held.get() < 0
        && !(c_api::capture_slot() < 2 && seated_off_controls())
    {
        enabled.store_plain::<u8>(0);
        count(&STATE.k1_enabled);
    }
    // X4's "contexts requested" byte turned against an open edge, so that X4's refresh acts.
    if STATE.k1_held.get() > 0 && own && contexts_requested().load_plain::<u8>() != 0 {
        contexts_requested().store_plain::<u8>(0);
        count(&STATE.k1_turned);
    } else if STATE.k1_held.get() < 0 && !own_flies() && contexts_requested().load_plain::<u8>() == 0 {
        contexts_requested().store_plain::<u8>(1);
        count(&STATE.k1_turned);
    }
    // A client of slot 2..N: the refresh counts without the canonical player's eject (canon_lock).
    let share = at(player_controller::global::CONTROLS_DEACTIVATION_COUNT.rva);
    let was = share.load_plain::<u32>();
    let lock = c_api::capture_slot() >= 2 && was != 0 && canon_lock();
    if lock {
        share.store_plain::<u32>(was - 1);
        count(&STATE.k1_unlocked);
    }
    c_api::native_refresh(own);
    if lock {
        share.store_plain::<u32>(was);
    }
    keys_apply::manager(); // every client: the UI's manager follows this process's own player
    keys_apply::undock(); // every client: the UNDOCK key's context by this client's own player
    refresh_walk();
    if c_api::capture_slot() < 2 {
        // client 1: the walking contexts are X4's own player's, X4's business
        if contexts_requested().load_plain::<u8>() != flight {
            count(&STATE.k1_fixed);
        }
        keys_apply::getup(); // ...the GET_UP key's context after another slot's edge
        keys_apply::ui(); // ...the UI's half is put right after another slot's edge
        c_api::plan_canon(); // ...and its game plan (pilot_present)
        return;
    }
    if contexts_requested().load_plain::<u8>() != flight
        || at(walking_bank::global::CONTEXTS_REQUESTED.rva).load_plain::<u8>() != walking
    {
        count(&STATE.k1_fixed);
    }
    keys_apply::getup();
    keys_apply::ui();
}

/// A guest can inherit one seat hold. Only a remaining hold can be a remote conversation.
fn local_holds(was: u32, seat: bool, walks: bool, speaking: impl FnOnce() -> bool) -> u32 {
    let after_seat = was - u32::from(seat);
    after_seat - u32::from(walks && after_seat != 0 && speaking())
}

/// Trust a clear report only for the next fifty simulation ticks.
fn menus_clear(menus: i32, now: u64, reported: u64) -> bool {
    menus == 0 && now >= reported && now - reported <= 50
}

/// Passes in a row with an unclaimed hold before it counts as nobody's.
const STALE_PASSES: u32 = 8;

/// The manual request is immediate and does not extend the automatic run.
fn advance(run: u32, eligible: bool, clear: bool, due: bool) -> (u32, bool) {
    if !eligible || !(clear || due) {
        return (0, false);
    }
    if due {
        return (run, true);
    }
    let next = run.wrapping_add(1);
    (next, next >= STALE_PASSES)
}

/// Detect stale first-person holds while walking without a local conversation or open menu.
fn recover(first: bool, walks: bool, own_talk: bool, was: u32, left: u32, seat: bool) -> bool {
    let requested = at(walking_bank::global::CONTEXTS_REQUESTED.rva).load_plain::<u8>();
    let due = STATE.unstuck_due.is_set() && walks && !own_talk;
    let eligible = walks && !own_talk && left != 0 && (!first || requested == 0);
    let clear = menus_clear(STATE.lua_menus.get(), c_api::issued(), STATE.lua_menus_tick.get());
    let (run, stale) = advance(STATE.stale_run.get(), eligible, clear, due);
    STATE.stale_run.set(run);
    STATE.unstuck_due.set(false);
    if stale != STATE.stale_on.is_set() && (stale || run == 0) {
        let talk = left != was - u32::from(seat);
        c_api::stale_note(
            i32::from(stale),
            was,
            left,
            i32::from(seat),
            i32::from(talk),
            u32::from(requested),
            i32::from(due),
        );
        STATE.stale_on.set(stale);
        if stale {
            count(&STATE.stale_episodes);
        }
    }
    if stale {
        count(&STATE.stale_passes);
    }
    stale
}

/// Another player's talk asks X4 for the walking keys anew on every pass. Holds already found to be nobody's do not
/// take them away then; one hold more, a menu or this client's own talk still does. The holds known, and the verdict.
fn keep(known: u32, walks: bool, talk: bool, left: u32, found: bool, clear: bool) -> (u32, bool) {
    if found {
        return (left, false);
    }
    let known = if !walks || left < known { 0 } else { known };
    (known, talk && left != 0 && left <= known && clear)
}

/// Player 1's seat: none (or this is their own PC), the pilot's, another one.
const SEAT_NONE: i32 = 0;
const SEAT_PILOT: i32 = 1;
const SEAT_OTHER: i32 = 2;

/// Whether X4's count holds one for player 1's seat. X4 adds it for the pilot's seat alone (0x716670 -> 0x70dc50), none
/// for a gunner's post, a passenger chair or the captain's quarters. So the pilot's seat has it until the count is seen
/// at nothing while they sit, and another seat has it only once a hold was left over with no menu open (a game saved
/// at a post).
fn seat_held(known: i32, held: bool, seat: i32, was: u32) -> bool {
    was != 0 && if seat == known { held } else { seat == SEAT_PILOT }
}

/// The hold of player 1's seat is to be taken off for a walker of this client. Taken off without one, the hold of this
/// client's own map went: walking keys under it, and no cursor.
fn seat_taken(first: bool, walks: bool, was: u32) -> bool {
    let seat = if first || c_api::canon_seated() == 0 {
        SEAT_NONE
    } else if in_pilot_seat(post_player()) {
        SEAT_PILOT
    } else {
        SEAT_OTHER
    };
    let held = seat_held(STATE.seat_kind.get(), STATE.seat_in.is_set(), seat, was);
    STATE.seat_kind.set(seat);
    STATE.seat_in.set(held);
    if walks && seat != SEAT_NONE && was != 0 && !held {
        count(&STATE.seat_bare);
    }
    walks && held
}

/// Lend X4 the local count for the refresh, then restore the shared count.
fn refresh_walk() {
    let Some(refresh) = STATE.fp_refresh.get() else { return };
    let slot = c_api::capture_slot();
    let first = slot < 2;
    let walks = if first {
        STATE.armed.is_set()
            && STATE.state.get() == FootState::WALKING
            && !in_chair()
            && c_api::own_choices(1) == 0
    } else {
        walk_controls()
    };
    let word = at(walking_bank::global::SEAT_COUNT.rva);
    let was = word.load_plain::<u32>();
    let seat = seat_taken(first, walks, was);
    let left = local_holds(was, seat, walks, || c_api::other_speaking(slot) != 0);
    let own_talk = walks && left != 0 && c_api::own_speaking(slot) != 0;
    let stale = recover(first, walks, own_talk, was, left, seat);
    let found = stale && STATE.stale_run.get() >= STALE_PASSES;
    let (known, kept) = keep(
        STATE.stale_left.get(),
        walks,
        left != was - u32::from(seat),
        left,
        found,
        menus_clear(STATE.lua_menus.get(), c_api::issued(), STATE.lua_menus_tick.get()),
    );
    STATE.stale_left.set(known);
    if found && STATE.seat_kind.get() != SEAT_NONE {
        STATE.seat_in.set(true); // nobody's menu: their seat's after all
    }
    if kept {
        count(&STATE.stale_kept);
    }
    let recovered = stale || kept;
    let local = if recovered { 0 } else { left };
    let unrequested = first
        && walks
        && was == 0
        && at(walking_bank::global::CONTEXTS_REQUESTED.rva).load_plain::<u8>() == 0;
    if first && local == was && !unrequested {
        return;
    }
    if seat {
        count(&STATE.k1_unseated);
    }
    if local != was {
        word.store_plain::<u32>(local);
    }
    c_api::call_refresh(refresh, i8::from(walks));
    if local != was {
        word.store_plain::<u32>(was);
    }
}

#[cfg(test)]
mod tests {
    use super::{SEAT_NONE, SEAT_OTHER, SEAT_PILOT, advance, keep, local_holds, menus_clear, seat_held};

    /// Unknown, future, old or positive reports must leave the count alone.
    #[test]
    fn fresh_menu_report() {
        assert!(!menus_clear(-1, 0, 0));
        assert!(!menus_clear(1, 0, 0));
        assert!(!menus_clear(0, 10, 11));
        assert!(menus_clear(0, 60, 10));
        assert!(!menus_clear(0, 61, 10));
    }

    /// A real menu stops the run. A manual refresh cannot recover a slot with its own choice.
    #[test]
    fn stale_hold() {
        assert_eq!(advance(6, true, true, false), (7, false));
        assert_eq!(advance(7, true, true, false), (8, true));
        assert_eq!(advance(8, true, false, false), (0, false));
        assert_eq!(advance(0, true, false, true), (0, true));
        assert_eq!(advance(0, false, true, true), (0, false));
    }

    /// A found hold stays nobody's through another player's talk until it goes or one more comes.
    #[test]
    fn known_hold_through_a_talk() {
        assert_eq!(keep(0, true, true, 1, true, true), (1, false));
        assert_eq!(keep(1, true, true, 1, false, true), (1, true));
        assert_eq!(keep(1, true, false, 1, false, true), (1, false));
        assert_eq!(keep(1, true, true, 2, false, true), (1, false));
        assert_eq!(keep(1, true, true, 1, false, false), (1, false));
        assert_eq!(keep(1, true, true, 0, false, true), (0, false));
        assert_eq!(keep(1, false, true, 1, false, true), (0, false));
        assert_eq!(keep(0, true, true, 1, false, true), (0, false));
    }

    /// Only the pilot's seat brings a hold; a count at nothing says it is gone; a hold left over counts as the seat's.
    #[test]
    fn hold_of_a_seat() {
        assert!(seat_held(SEAT_NONE, false, SEAT_PILOT, 1));
        assert!(seat_held(SEAT_PILOT, true, SEAT_PILOT, 2));
        assert!(!seat_held(SEAT_PILOT, true, SEAT_PILOT, 0));
        assert!(!seat_held(SEAT_PILOT, false, SEAT_PILOT, 1));
        assert!(!seat_held(SEAT_NONE, false, SEAT_OTHER, 1));
        assert!(!seat_held(SEAT_PILOT, true, SEAT_OTHER, 1));
        assert!(seat_held(SEAT_OTHER, true, SEAT_OTHER, 1));
        assert!(seat_held(SEAT_OTHER, false, SEAT_PILOT, 2));
        assert!(!seat_held(SEAT_PILOT, true, SEAT_NONE, 1));
    }

    /// Seat and speech cannot consume a third hold or read another dialog without a hold.
    #[test]
    fn local_menu_still_blocks() {
        assert_eq!(local_holds(1, true, true, || panic!("unexpected dialog read")), 0);
        assert_eq!(local_holds(2, true, true, || true), 0);
        assert_eq!(local_holds(3, true, true, || true), 1);
        assert_eq!(local_holds(1, false, true, || false), 1);
        assert_eq!(local_holds(1, false, false, || true), 1);
    }
}
