//! The two stubs and the sites' patched bytes, byte for byte as C's emitters (sbody_write_stubs, sbody_emit_ask,
//! sbody_emit_jump, sbody_site_bytes). Stub 1 (anchor-zone site): X4's `cmp rbx, rdi`, `jne` X4's second test,
//! else the question. Stub 2 (far site, the comiss's flags): `ja` the question, else X4's yes. The stack is
//! 16-aligned at both sites, so the question calls the rule directly.
use x4::data::ship::proposed::site;
use x4::{Address, image, patch};

use super::c_api;
use super::types::*;

/// `jmp [rip+0]; dq to` (sbody_emit_jump).
fn jump_absolute(to: Address) -> [u8; JUMP_ABSOLUTE_BYTES] {
    let mut bytes = [0u8; JUMP_ABSOLUTE_BYTES];
    bytes[..JUMP_ABSOLUTE_HEAD.len()].copy_from_slice(&JUMP_ABSOLUTE_HEAD);
    bytes[JUMP_ABSOLUTE_HEAD.len()..].copy_from_slice(&(to.value() as u64).to_le_bytes());
    bytes
}

/// The question in the image at `base`: call the rule with the ship (rsi), then X4's no or yes (sbody_emit_ask).
fn ask_bytes(base: Address) -> [u8; ASK_BYTES] {
    let rule = c_api::rule_code().address().value() as u64;
    let mut bytes = [0u8; ASK_BYTES];
    let mut at = 0;
    for part in [
        &ASK_HEAD[..],
        &rule.to_le_bytes(),
        &ASK_TAIL,
        &jump_absolute(image::address_in(base, site::WANTS_BODIES_ANSWER_NO.rva)),
        &jump_absolute(image::address_in(base, site::WANTS_BODIES_ANSWER_YES.rva)),
    ] {
        bytes[at..at + part.len()].copy_from_slice(part);
        at += part.len();
    }
    bytes
}

/// Stub 1, for the page's start: X4's compare, `jne` over the question to the jump to X4's second test.
/// `is_shared`, the PCs share the sectors out by the rule `near`: `jne` to the question itself. X4's second test begins with the
/// place its first one found and adds to it, so with a player who is not turned it says yes to any ship, however far (READ,
/// 0x7d8262 and 0x7d82d1); and it asks about player 1's copy, which the PCs then have at different places.
pub fn zone_stub(base: Address, is_shared: bool) -> [u8; ZONE_STUB_BYTES] {
    let mut bytes = [0u8; ZONE_STUB_BYTES];
    let ask_at = ZONE_HEAD.len() + 1;
    let goon_at = ask_at + ASK_BYTES;
    bytes[..ZONE_HEAD.len()].copy_from_slice(&ZONE_HEAD);
    bytes[ZONE_HEAD.len()] = if is_shared { 0 } else { (goon_at - ask_at) as u8 };
    bytes[ask_at..goon_at].copy_from_slice(&ask_bytes(base));
    bytes[goon_at..]
        .copy_from_slice(&jump_absolute(image::address_in(base, site::WANTS_BODIES_SECOND_TEST.rva)));
    bytes
}

/// Stub 2, for FAR_STUB_OFFSET: `ja` over X4's yes to the question.
pub fn far_stub(base: Address) -> [u8; FAR_STUB_BYTES] {
    let mut bytes = [0u8; FAR_STUB_BYTES];
    let yes_at = FAR_HEAD.len();
    let ask_at = yes_at + JUMP_ABSOLUTE_BYTES;
    bytes[..yes_at].copy_from_slice(&FAR_HEAD);
    bytes[yes_at..ask_at]
        .copy_from_slice(&jump_absolute(image::address_in(base, site::WANTS_BODIES_ANSWER_YES.rva)));
    bytes[ask_at..].copy_from_slice(&ask_bytes(base));
    bytes
}

/// Both stubs into `page` (a page of PAGE_BYTES; only the stubs' bytes are written), jumping into the image at
/// `base` (sbody_write_stubs).
pub fn stubs_write(page: &mut [u8], base: Address) {
    page[..ZONE_STUB_BYTES].copy_from_slice(&zone_stub(base, false));
    let far = FAR_STUB_OFFSET as usize;
    page[far..far + FAR_STUB_BYTES].copy_from_slice(&far_stub(base));
}

/// The anchor-zone site's new bytes: `jmp rel32` to `to`, then a 4-byte nop (sbody_site_bytes, 9 bytes).
pub fn zone_site_bytes(to: Address) -> [u8; ZONE_SITE_BYTES] {
    let site_at = image::address(site::WANTS_BODIES_PLAYER_IN_ANCHOR_ZONE_SITE.rva);
    let mut bytes = [0u8; ZONE_SITE_BYTES];
    bytes[..REL32_JUMP_BYTES].copy_from_slice(&patch::jump_bytes(patch::rel32(site_at, to)));
    bytes[REL32_JUMP_BYTES..].copy_from_slice(&NOP4);
    bytes
}

/// The far site's new bytes: `jmp rel32` to `to`, then a nop (sbody_site_bytes, 6 bytes).
pub fn far_site_bytes(to: Address) -> [u8; FAR_SITE_BYTES] {
    let site_at = image::address(site::WANTS_BODIES_PLAYER_FAR_SITE.rva);
    let mut bytes = [0u8; FAR_SITE_BYTES];
    bytes[..REL32_JUMP_BYTES].copy_from_slice(&patch::jump_bytes(patch::rel32(site_at, to)));
    bytes[REL32_JUMP_BYTES] = NOP;
    bytes
}
