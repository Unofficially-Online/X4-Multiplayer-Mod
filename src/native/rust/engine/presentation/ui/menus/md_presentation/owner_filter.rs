//! One wrapped action's call: the open_menu rule (a running conversation's cancel decided alike on every client),
//! the owner rule (another player's cue: skipped here), the help rule (a frame nobody owns: one client), else X4's.
use core::sync::atomic::Ordering;

use x4::data::script_node;
use x4::{Address, gate};

use super::c_api;
use super::notify_filter::{
    Audience, NotificationContext, classify_md_frame, is_another_companys, is_player_money_transfer,
    keep_notification, same_company, take_money_transfer,
};
use super::state::STATE;
use super::types::{FADE, HELP_LAST, OPEN_MENU, PLAYER_SLOTS, SHOW_NOTIFICATION};
use crate::perf::sector_owner::{menus_told, player_news};

/// The rules may decide now: armed, a session runs, on the frame thread.
fn deciding() -> bool {
    STATE.armed.get() != 0 && gate::active() && gate::on_frame_thread()
}

/// This call is inside an MD frame of a cue another player owns (C: mdp_foreign).
pub fn foreign() -> bool {
    if !deciding() {
        return false;
    }
    let owner = c_api::show_slot();
    owner != 0 && owner != c_api::own_slot()
}

/// Whose client shows the help of a frame nobody owns: the slot whose call scope is open, else slot 1 (C:
/// mdp_help_owner).
fn help_owner() -> u32 {
    let scope = c_api::scope_slot();
    if (1..=PLAYER_SLOTS).contains(&scope) { scope } else { 1 }
}

/// The player of slot `slot` sees the message of the frame that runs, when their PC runs it.
fn is_shown_to(slot: u32) -> bool {
    let owner = c_api::show_slot();
    if owner == 0 { notification_allowed(slot) } else { owner == slot }
}

/// Evaluate the lower-left notification filter for an unowned `show_notification` frame, for the client of slot `own`.
fn notification_allowed(own: u32) -> bool {
    let frame_kind = c_api::frame_kind();
    let name = c_api::frame_name();
    let frame_name = name.bytes().unwrap_or(b"");
    let cue = c_api::cue_name();
    let cue_name = cue.bytes().unwrap_or(b"");
    let mut scope = c_api::scope_slot();
    let mut about = 1;
    // Deferred `U::PlayerMoneyUpdatedEvent` drains on player_1 after `ui_trade` / `mission_owners` closed its
    // faction scope; recover the acting slot from the recorded `(old_cents, new_cents)` transfer table.
    if scope == 0
        && is_player_money_transfer(frame_kind, cue_name)
        && let Some((old_cents, new_cents)) = crate::players::missions::mission_owners::current_event_money()
    {
        let payer = take_money_transfer(old_cents, new_cents, gate::tick());
        about = payer.max(1);
        if !frame_name.is_empty() {
            scope = payer;
        }
    }
    let own_faction =
        if (1..=PLAYER_SLOTS).contains(&own) { c_api::slot_faction(own) } else { Address::NULL };
    let f1 = if own != 1 { c_api::slot_faction(1) } else { own_faction };
    if scope == 0 {
        let faction = if about == 1 { f1 } else { c_api::slot_faction(about) };
        if is_another_companys(frame_kind, cue_name, same_company(about, own, faction, own_faction)) {
            return false;
        }
    }
    let f_scope = if (1..=PLAYER_SLOTS).contains(&scope) && scope != own {
        c_api::slot_faction(scope)
    } else {
        own_faction
    };
    keep_notification(NotificationContext {
        own,
        present: c_api::present_slot(),
        scope,
        frame_kind,
        frame_name,
        same_company_slot1: same_company(1, own, f1, own_faction),
        same_company_scope: same_company(scope, own, f_scope, own_faction),
    })
}

/// Whom a line of the logbook or a message is for that a script writes now, the same on every PC.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Writer {
    /// This player, and their company.
    Player(u32),
    /// Every player: news of the galaxy, or a script that is about nobody we know.
    Everybody,
    /// No script writes: one of this PC's own pages.
    NoScript,
}

/// Whom the line is for: the owner of the cue, the player whose ship's or person's script runs, the player whose scope is
/// open, else what the cue is about: X4's scripts speak of player 1 when they say the player.
pub fn written_for() -> Writer {
    let name = c_api::cue_name();
    let owners = [c_api::show_slot(), c_api::present_slot(), c_api::scope_slot()];
    writer(owners, c_api::frame_kind(), name.bytes().unwrap_or(b""))
}

/// `written_for` of these owners, 0 for none, the frame and the cue's name.
fn writer([cue, present, scope]: [u32; 3], frame_kind: u32, name: &[u8]) -> Writer {
    let is_news = classify_md_frame(frame_kind, name) == Audience::Global;
    let owner = [cue, present, if is_news { 0 } else { scope }].into_iter().find(|&owner| owner != 0);
    match owner {
        Some(player) => Writer::Player(player),
        None if frame_kind == 0 => Writer::NoScript,
        None => match classify_md_frame(frame_kind, name) {
            Audience::Personal | Audience::Company => Writer::Player(1),
            Audience::Global | Audience::Unclassified => Writer::Everybody,
        },
    }
}

/// Only named menus can belong to an event. The conversation menu updates the manager on every client.
fn menu_owner(cue: u32, event: u32, kind: Option<u32>) -> (u32, bool) {
    let named = kind.is_some_and(|value| value != script_node::proposed::TYPE_CONVERSATION_MENU);
    if cue == 0 && named { (event, true) } else { (cue, named) }
}

/// Whether the owner rule may skip action `i` on a node of `kind` in another player's cue. Never for the
/// conversation's own menu (open_conversation_menu): X4's action marks the conversation manager (+0x1a5,
fn owner_may_skip(i: usize, kind: Option<u32>) -> bool {
    // simulation state) and the manager waits for the menu only where the mark was made, so it must run on every
    // client; conversation_owner hides the menu itself on the clients that do not own the conversation.
    !(i == OPEN_MENU && kind == Some(script_node::proposed::TYPE_CONVERSATION_MENU))
}

/// Count a skip of row `i`; false (the action does not run).
fn skip(i: usize) -> bool {
    STATE.skips[i].fetch_add(1, Ordering::SeqCst);
    false
}

/// Whose menu a ship's script opens in a talk: its player's, else that of the talk's, else player 1's.
fn menu_of_a_talk() -> u32 {
    [c_api::show_slot(), c_api::conversation_owner()].into_iter().find(|&slot| slot != 0).unwrap_or(1)
}

/// The menu of X4's action `node` was told to every PC (perf::sector_owner::menus_told) and is that of the player in `slot`:
/// open it here when it is. A talk that goes on is another player's, and there is no menu, or it ends on every PC.
pub(crate) fn open_told(slot: u32, node: Address, frame: Address) -> bool {
    let manager = c_api::conversation_running();
    if !manager.is_null() {
        if c_api::conversation_owner().max(1) != slot {
            return false;
        }
        if slot != c_api::own_slot() {
            c_api::conversation_cancel(manager);
        }
    }
    if let Some(open) = STATE.original.get()[OPEN_MENU].filter(|_| slot == c_api::own_slot()) {
        open(node.as_c().cast(), core::ptr::null_mut(), frame.as_c().cast());
    }
    true
}

/// Whether action `i`'s call on `node` in `frame` runs X4's own function here; counted (C: mdp_run's rules).
pub fn keep(i: usize, node: Address, frame: usize) -> bool {
    // A ship's script may run on this PC alone: then it tells the others what their players see.
    if i == SHOW_NOTIFICATION && deciding() && player_news::message(node, frame, is_shown_to) {
        STATE.notify_held.fetch_add(1, Ordering::SeqCst);
        return skip(i);
    }
    if i == OPEN_MENU && deciding() && menus_told::opens(node, frame, menu_of_a_talk) {
        return skip(i);
    }
    if i == OPEN_MENU && STATE.menu_on.get() != 0 && deciding() {
        let cue = c_api::show_slot();
        let event = if cue == 0 { c_api::event_slot() } else { 0 };
        let offset = script_node::proposed::TYPE;
        let kind = if cue != 0 || event != 0 { node.offset(offset).read() } else { None };
        let (owner_of_cue, named) = menu_owner(cue, event, kind);
        let manager = if named { c_api::conversation_running() } else { Address::new(0) };
        if !manager.is_null() {
            // C asks the conversation's owner twice when it has one
            let owner = if c_api::conversation_owner() != 0 { c_api::conversation_owner() } else { 1 };
            if owner != owner_of_cue {
                STATE.menu_kept.fetch_add(1, Ordering::SeqCst);
                return skip(i);
            }
            if owner_of_cue != c_api::own_slot() {
                c_api::conversation_cancel(manager);
                STATE.menu_cancelled.fetch_add(1, Ordering::SeqCst);
                return skip(i);
            }
        }
        if cue == 0 && owner_of_cue != 0 && owner_of_cue != c_api::own_slot() {
            STATE.menu_talk_held.fetch_add(1, Ordering::SeqCst);
            return skip(i);
        }
    }
    if foreign() {
        let kind = if i == OPEN_MENU { node.offset(script_node::proposed::TYPE).read() } else { None };
        if owner_may_skip(i, kind) {
            return skip(i);
        }
    }
    if i == SHOW_NOTIFICATION
        && deciding()
        && c_api::show_slot() == 0
        && !notification_allowed(c_api::own_slot())
    {
        STATE.notify_held.fetch_add(1, Ordering::SeqCst);
        return skip(i);
    }
    if (i <= HELP_LAST || i == FADE)
        && STATE.help_on.get() != 0
        && deciding()
        && c_api::show_slot() == 0
        && help_owner() != c_api::own_slot()
    {
        STATE.help_held.fetch_add(1, Ordering::SeqCst);
        return skip(i);
    }
    STATE.runs.fetch_add(1, Ordering::SeqCst);
    true
}

/// Menu ownership at the conversation boundary.
#[cfg(test)]
mod tests {
    use super::*;

    /// Conversation manager actions and owned frames must keep their usual rules.
    #[test]
    fn only_unowned_named_menus_inherit_an_event_slot() {
        let conversation = script_node::proposed::TYPE_CONVERSATION_MENU;
        assert_eq!(menu_owner(0, 2, Some(0x123)), (2, true));
        assert_eq!(menu_owner(1, 2, Some(0x123)), (1, true));
        assert_eq!(menu_owner(0, 2, Some(conversation)), (0, false));
        assert_eq!(menu_owner(0, 2, None), (0, false));
    }

    /// A line is its cue's owner's, else the player's whose deed is worked on, else player 1's when it is about the player.
    #[test]
    fn a_line_has_one_writer() {
        let standing = b"Notifications.Init.BaseRelationChanged";
        let news = b"GenericMissions.GenericNewsLogbookEntry";
        assert_eq!(writer([3, 0, 0], 2, news), Writer::Player(3));
        assert_eq!(writer([0, 2, 0], 1, b"order.trade.perform"), Writer::Player(2));
        assert_eq!(writer([0, 0, 2], 2, standing), Writer::Player(2));
        assert_eq!(writer([0, 0, 0], 2, standing), Writer::Player(1));
        assert_eq!(writer([0, 0, 2], 2, news), Writer::Everybody);
        assert_eq!(writer([0, 0, 0], 2, b"X4Ep1_War_Subscriptions.SendSubscriptionMail"), Writer::Everybody);
        assert_eq!(writer([0, 0, 0], 0, b""), Writer::NoScript);
    }

    /// The conversation's own menu runs in another player's cue too (the taxi mission's ship menu, 18 Dec).
    #[test]
    fn the_conversation_menu_is_never_skipped_by_the_owner_rule() {
        let conversation = script_node::proposed::TYPE_CONVERSATION_MENU;
        assert!(!owner_may_skip(OPEN_MENU, Some(conversation)));
        assert!(owner_may_skip(OPEN_MENU, Some(0x123)));
        assert!(owner_may_skip(OPEN_MENU, None));
        assert!(owner_may_skip(OPEN_MENU + 1, Some(conversation)));
    }
}
