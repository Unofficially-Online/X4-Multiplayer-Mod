//! The module's own numbers and X4's cancel function type.
use x4::c::Opaque;

/// The entry's first bytes the trampoline copies (CVC_HEAD: push rbx; sub rsp, 0x30).
pub const HEAD: usize = 6;
/// The menu-open call sites whose cancel answers from the owner (CVC_SITES).
pub const SITES: usize = 8;
/// So many steps the menu change for the talk's own page may take (CVC_PAGE_STEPS): X4's Lua shows it behind the step that asks.
pub const PAGE_STEPS: u64 = 2;
/// The bytes of our page (C's 0x1000 page).
pub const PAGE_BYTES: usize = 4096;
/// The stub's offset on the page: our hook's absolute jump (CVC_STUB).
pub const STUB: u32 = 0;
/// The trampoline's offset on the page: the entry's first bytes, then on in X4's code (CVC_TRAMPOLINE).
pub const TRAMPOLINE: u32 = 32;
/// The bytes of the jump at the entry (C's cvc_patched[5]).
pub const PATCHED: usize = 5;

/// X4's ConversationManager::CancelConversation(manager, force) and the tests' stand-in (cvc_fn).
pub type CancelFn = extern "C" fn(Opaque, u8) -> u8;

/// The rule's answer: a menu open that keeps another player's conversation (cvc_rule 1).
pub const RULE_KEPT: i32 = 1;
/// The owner must queue this cancel, or refuse it if the queue is closed (cvc_rule 0).
pub const RULE_OWNER: i32 = 0;
/// The rule's answer: X4's own call, run by X4's code (cvc_rule -1).
pub const RULE_PASSED: i32 = -1;

/// Input dispatch, UI, presentation and render.
pub const PHASES: usize = 4;
/// Back, close and skip, in status order.
pub const KEYS: usize = 3;
/// Kept, sent, refused and passed to the original handler.
pub const OUTCOMES: usize = 4;
/// Wire numbers of SelectBackOption, CancelConversation and the native skip.
pub const KINDS: [u32; KEYS] = [8, 5, 18];
/// The dialog input entry, after its pin has been checked.
pub type DialogFn = extern "C" fn(i32);
