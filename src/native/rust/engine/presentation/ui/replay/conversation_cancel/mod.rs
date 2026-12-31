//! A local menu or dialog key can only end its owner's conversation, at replay on every client.
//! Outside input capture, X4's own cancels run through the trampoline. Armed with conversation_owner.
//! History: docs/native/history/conversation_cancel.md
mod c_api;
mod cancels_resolve;
mod dialog_apply;
mod entry_install;
mod entry_restore;
mod entry_verify;
mod pins_verify;
mod state;
mod stubs_encode;
mod types;
mod x4_needs;

/// The talk is another player's than this client's, one nobody owns player 1's (talk_menus).
pub(crate) fn is_anothers() -> bool {
    cancels_resolve::owned_elsewhere()
}

/// `mov rax, target; jmp rax` (talk_menus).
pub(crate) fn jump_to(target: x4::Address) -> [u8; stubs_encode::ABSOLUTE_JUMP] {
    stubs_encode::encode_jump(target.value())
}
