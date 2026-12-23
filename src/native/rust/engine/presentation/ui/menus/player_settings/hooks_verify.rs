//! Where each hook stands: its entry in X4, the bytes X4 has there, and whether an entry and its stub are ours as
//! written.
use x4::{data, image};

use super::c_api;
use super::state::STATE;
use super::stubs_encode::{avail_tramp, stub};
use super::types::{
    AVAIL_TRAMP_AT, ENTRY_BYTES, HOOK_ARG0, HOOK_AVAIL_THEMES, HOOK_CLOTHING, HOOK_ILLEGAL, HOOK_PAINT,
    HOOK_REPAINT, HOOK_THEME_AVAIL, HOOK_THEME_MOD, HOOKS, STUB,
};

/// Where an entry stands: X4's bytes, our jump, or anything else.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// X4's own first bytes (C's 0).
    X4,
    /// Our jump to the stub (C's 1).
    Ours,
    /// Unreadable or someone else's (C's -1).
    Foreign,
}

/// Hook `hook`'s entry in X4, a 9.00 RVA (pss_hook_rva).
pub fn hook_rva(hook: u32) -> u32 {
    match hook {
        HOOK_PAINT => data::component::proposed::function::PAINT_THEME_FOR_FACTION.rva,
        HOOK_CLOTHING => data::npc::proposed::function::CLOTHING_THEME_FOR_FACTION.rva,
        HOOK_ILLEGAL => data::ware::proposed::function::IS_ILLEGAL_TO.rva,
        HOOK_REPAINT => data::component::proposed::function::REPAINT_DEFAULT_PAINT_MOD.rva,
        HOOK_THEME_MOD => data::theme::proposed::function::GET_PAINT_MOD.rva,
        HOOK_THEME_AVAIL => data::theme::proposed::function::IS_AVAILABLE.rva,
        HOOK_AVAIL_THEMES => data::lua::proposed::function::GET_AVAILABLE_PAINT_THEMES.rva,
        _ => c_api::getter(hook - HOOK_ARG0).rva,
    }
}

/// Where hook `hook`'s entry stands now (pss_state_of): its first bytes read guarded.
pub fn entry_of(hook: u32) -> Entry {
    let mut now = [0u8; ENTRY_BYTES];
    if !image::address_in(c_api::image_base(), hook_rva(hook)).read_into(&mut now) {
        return Entry::Foreign;
    }
    if now == c_api::hook_original(hook) {
        return Entry::X4;
    }
    if !STATE.page.get().is_null() && now == STATE.patched.at(hook as usize) {
        return Entry::Ours;
    }
    Entry::Foreign
}

/// Every entry holds our jump and every stub is as written (pss_intact).
pub fn intact() -> bool {
    (0..HOOKS).all(|hook| {
        let want = stub(hook);
        entry_of(hook) == Entry::Ours && c_api::page().is_some_and(|page| page.holds(STUB * hook, &want))
    }) && c_api::page().is_some_and(|page| page.holds(AVAIL_TRAMP_AT, &avail_tramp()))
}
