//! The rule: a cancel from a menu-open call site answers from the conversation's owner; X4's own calls (any other
//! caller, another thread, a stopped session) run X4's code by the trampoline.
use x4::c::Opaque;
use x4::os;

use super::c_api;
use super::state::{STATE, bump};
use super::types::{CancelFn, PAGE_STEPS, RULE_KEPT, RULE_OWNER, RULE_PASSED, SITES, TRAMPOLINE};

/// The menu site of this cancel, if any.
fn site_of(ret_rva: usize) -> Option<usize> {
    (0..SITES).find(|&i| ret_rva == c_api::site_rva(i as u32) as usize)
}

/// A local cancel or menu open belongs to the current conversation's owner.
pub fn resolve_rule(ret_rva: usize) -> i32 {
    if c_api::session_active() == 0 || os::thread_id() != c_api::ui_thread() {
        return RULE_PASSED;
    }
    if site_of(ret_rva).is_none() && super::dialog_apply::phase().is_none() {
        return RULE_PASSED;
    }
    i32::from(owned_elsewhere())
}

/// An unknown conversation or client slot falls back to slot one.
pub fn owned_elsewhere() -> bool {
    // C's `cvo_owner_now() ? cvo_owner_now() : 1u` asks the owner twice.
    let owner = if c_api::owner_now() != 0 { c_api::owner_now() } else { 1 };
    let own = if c_api::own_slot() != 0 { c_api::own_slot() } else { 1 };
    owner != own
}

/// The talk of this client's player asks for its page (conversation_owner's menu slot). X4 only notes that; its Lua shows the
/// page behind the step, and shuts the menu that stood there.
pub fn page_asked() {
    STATE.page_until.set(c_api::step_now() + PAGE_STEPS);
}

/// An end of the talk by `site` in step `now` comes from that menu's closing: it opens X4's small menu, by Lua's OpenMenu.
fn page_comes(site: Option<usize>, now: u64, until: u64) -> bool {
    until != 0 && now <= until && site == Some(0)
}

/// The owner's menu can open only after its cancel has entered replay.
fn queue_cancel(rule: i32, send: impl FnOnce() -> i32) -> bool {
    rule == RULE_OWNER && send() != 0
}

/// Kept and refused calls answer without X4's cancel; every other call runs X4's code (cvc_dispatch).
pub fn resolve_cancel(ret_rva: usize, manager: Opaque, force: u8) -> u8 {
    let rule = resolve_rule(ret_rva);
    if rule >= 0 {
        if let Some(site) = site_of(ret_rva) {
            bump(&STATE.sites[site]);
        } else if let Some(phase) = super::dialog_apply::phase() {
            bump(&STATE.phases[phase]);
        }
    }
    if rule == RULE_KEPT {
        bump(&STATE.kept);
        return 1;
    }
    if rule == RULE_OWNER && page_comes(site_of(ret_rva), c_api::step_now(), STATE.page_until.get()) {
        bump(&STATE.page_kept);
        return 1;
    }
    if queue_cancel(rule, || c_api::send_kind(super::types::KINDS[1])) {
        bump(&STATE.sent);
        return 1;
    }
    if rule == RULE_OWNER {
        bump(&STATE.refused);
        return 0;
    }
    bump(&STATE.passed);
    let original = STATE.original_test.get().unwrap_or_else(trampoline);
    original(manager, force)
}

/// The page's trampoline as X4's cancel (C's cast of cvc_page + CVC_TRAMPOLINE; C calls it unchecked).
fn trampoline() -> CancelFn {
    STATE
        .page
        .get()
        .and_then(|page| page.address_at(TRAMPOLINE))
        .and_then(|at| at.as_c_fn::<CancelFn>())
        .expect("cvc_page")
}

#[cfg(test)]
mod tests {
    use super::{RULE_KEPT, RULE_OWNER, RULE_PASSED, page_comes, queue_cancel};

    /// Only Lua's OpenMenu, only while the page comes up, and never without a page.
    #[test]
    fn the_talks_own_page_ends_no_talk() {
        assert!(page_comes(Some(0), 100, 102) && page_comes(Some(0), 102, 102));
        assert!(!page_comes(Some(0), 103, 102) && !page_comes(Some(0), 0, 0));
        assert!(!page_comes(Some(1), 100, 102) && !page_comes(None, 100, 102));
    }

    /// The other menu paths must never attempt to send a cancel.
    #[test]
    fn only_the_owner_sends_and_a_refusal_stays_refused() {
        assert!(!queue_cancel(RULE_KEPT, || panic!()));
        assert!(!queue_cancel(RULE_PASSED, || panic!()));
        assert!(!queue_cancel(RULE_OWNER, || 0));
        assert!(queue_cancel(RULE_OWNER, || 1));
    }
}
