//! X4's calls through our hooks: PlayCutsceneAction's execute (its vtable slot), the action's call of the
//! Notification's constructor and a conversation's add. The notification made is latched and its picture starts.
use core::sync::atomic::Ordering::SeqCst;

use x4::Address;

use super::c_api;
use super::calls_write::{self, Why};
use super::pictures_apply::begin;
use super::pictures_find::live;
use super::questions_told::Whose;
use super::state::STATE;
use crate::perf::sector_owner::questions::{self, Runs};

/// Cutscenes::PlayCutsceneAction's execute: X4's, with md_fullscreen's mark around it, then the picture of the
/// notification it made (C: mdv_action).
pub fn action(node: Address, exec: Address, frame: Address) {
    if !live() {
        c_api::action(node, exec, frame);
        return;
    }
    let runs = questions::runs_of(node);
    if runs == Runs::Elsewhere {
        return; // its owner's PC tells it
    }
    let (made, whose, why) = made_by(node, exec, frame);
    if !made.is_null() {
        calls_write::note(made, whose.show, why);
    }
    let is_told = runs == Runs::Here && !made.is_null() && questions::tells(node, frame, made, &whose);
    if !made.is_null() && !is_told {
        begin(made, &whose);
    }
}

/// X4's action, with md_fullscreen's mark around it: the notification it made, null: none, whose it is, and why it is
/// shown to that player.
pub(super) fn made_by(node: Address, exec: Address, frame: Address) -> (Address, Whose, Why) {
    let outer = STATE.made.get();
    STATE.made.set(Address::NULL);
    STATE.actions.fetch_add(1, SeqCst);
    let marked = c_api::fullscreen_before();
    c_api::action(node, exec, frame);
    let owner = c_api::show_slot();
    let (show, why) = present(owner);
    c_api::fullscreen_after(marked, show);
    let made = STATE.made.get();
    STATE.made.set(outer);
    (made, Whose { owner, show, scope: c_api::scope_slot(), caller: None }, why)
}

/// A conversation's call of the add (header, talk): X4's add, then its picture starts as an action's does, owned
/// by the conversation's owner or else the mission's (C: mdv_conv_add).
pub fn conv_add(note: Address, person: Address, third: Address, fourth: usize, fifth: usize) {
    c_api::add(note, person, third, fourth, fifth);
    if !live() || note.is_null() {
        return;
    }
    let owner = c_api::conversation_owner();
    STATE.conv_adds.fetch_add(1, SeqCst);
    let made_by = if owner != 0 { owner } else { c_api::show_slot() };
    let (show, why) = present(made_by);
    calls_write::note(note, show, if owner != 0 { Why::Talk } else { why });
    let whose = Whose { owner: made_by, show, scope: c_api::scope_slot(), caller: None };
    begin(note, &whose);
}

/// The action's call of the Notification's constructor: X4's, and the notification it made is latched (C:
/// mdv_make).
pub fn make(owner_object: Address) -> Address {
    let made = c_api::make(owner_object);
    if live() {
        STATE.made.set(made);
    }
    made
}

/// A scoped call follows its player. World stories and unscoped hails use X4's player one.
fn unowned(scope: u32, slots: u32, world: bool, ai: bool) -> u32 {
    if (1..=slots).contains(&scope) { scope } else { u32::from(scope == 0 && (world || ai)) }
}

/// Choose the visible client without changing the owner used by the simulation, and say why it is that one.
fn present(owner: u32) -> (u32, Why) {
    if owner != 0 {
        return (owner, Why::Own);
    }
    let command = c_api::present_slot();
    let scope = c_api::scope_slot();
    if command != 0 {
        STATE.present_cmd.fetch_add(1, SeqCst);
        return (command, Why::Command);
    }
    let world = scope == 0 && c_api::world_frame() != 0;
    let ai = scope == 0 && !world && c_api::ai_frame() != 0;
    let slot = unowned(scope, c_api::player_slots(), world, ai);
    if slot == 0 {
        return (0, Why::All);
    }
    let (counter, why) = if ai {
        (&STATE.present_ai, Why::Pilot)
    } else if world {
        (&STATE.present_world, Why::World)
    } else {
        (&STATE.present_scope, Why::Scope)
    };
    counter.fetch_add(1, SeqCst);
    (slot, why)
}

/// Client selection outside an owned mission frame.
#[cfg(test)]
mod presentation_tests {
    use super::*;

    /// Invalid scopes do not borrow an unrelated player's call.
    #[test]
    fn story_scope() {
        assert_eq!(unowned(0, 8, true, false), 1);
        assert_eq!(unowned(0, 8, false, false), 0);
        assert_eq!(unowned(8, 8, true, false), 8);
        assert_eq!(unowned(9, 8, true, false), 0);
    }

    /// A pilot talking to the canonical player outside every scope has only one audience.
    #[test]
    fn pilot_hail() {
        assert_eq!(unowned(0, 8, false, true), 1);
        assert_eq!(unowned(3, 8, false, true), 3);
        assert_eq!(unowned(9, 8, false, true), 0);
        assert_eq!(unowned(0, 8, false, false), 0);
    }
}
