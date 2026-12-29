//! The entry stubs, encoded by hand in machine code as the C writes them: the whole reader in Rust (paint,
//! illegal), the clothing choice in Rust with X4's own frame and paths behind it, and the getters' faction ID
//! argument rewritten in its saved register before the entry's own first instructions. Nothing of ours stays on
//! the stack while X4's code runs.
use x4::hook::Code;
use x4::{data, image};

use super::answers_resolve::{
    avail_themes, clothing_for, faction_argument, illegal_to, paint_for, repaint, theme_avail_faction,
    theme_faction,
};
use super::c_api;
use super::types::{
    AVAIL_TRAMP_LEN, ArgumentFn, AvailThemesFn, ClothingFn, HOOK_ARG0, HOOK_AVAIL_THEMES, HOOK_CLOTHING,
    HOOK_ILLEGAL, HOOK_PAINT, HOOK_REPAINT, HOOK_THEME_AVAIL, HOOK_THEME_MOD, IllegalFn, PaintFn, RepaintFn,
    STUB, ThemeAvailFn, ThemeFactionFn,
};

/// `movups [rsp+0x20..0x50], xmm0..3`.
const SAVE_XMM: [u8; 20] = [
    0x0f, 0x11, 0x44, 0x24, 0x20, 0x0f, 0x11, 0x4c, 0x24, 0x30, 0x0f, 0x11, 0x54, 0x24, 0x40, 0x0f, 0x11,
    0x5c, 0x24, 0x50,
];
/// `movups xmm0..3, [rsp+0x20..0x50]`.
const LOAD_XMM: [u8; 20] = [
    0x0f, 0x10, 0x44, 0x24, 0x20, 0x0f, 0x10, 0x4c, 0x24, 0x30, 0x0f, 0x10, 0x54, 0x24, 0x40, 0x0f, 0x10,
    0x5c, 0x24, 0x50,
];
/// The whole reader's head: push r9..r11, sub rsp 0x80, xmm4 and xmm5 kept.
const WHOLE_HEAD: [u8; 23] = [
    0x41, 0x51, 0x41, 0x52, 0x41, 0x53, 0x48, 0x81, 0xec, 0x80, 0, 0, 0, 0x0f, 0x11, 0x64, 0x24, 0x60, 0x0f,
    0x11, 0x6c, 0x24, 0x70,
];
/// The whole reader's tail: xmm4 and xmm5 back, add rsp 0x80, pop r11..r9, ret.
const WHOLE_TAIL: [u8; 24] = [
    0x0f, 0x10, 0x64, 0x24, 0x60, 0x0f, 0x10, 0x6c, 0x24, 0x70, 0x48, 0x81, 0xc4, 0x80, 0, 0, 0, 0x41, 0x5b,
    0x41, 0x5a, 0x41, 0x59, 0xc3,
];
/// The clothing choice's head: push rcx rdx r8 r9, sub rsp 0x28.
const CHOICE_HEAD: [u8; 10] = [0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x48, 0x83, 0xec, 0x28];
/// The clothing choice's tail: the registers back; 0 -> X4's own path; else X4's frame (mov [rsp+8],rbx; push
/// rdi; sub rsp 0x20; rbx = rdx; rdi = rcx); 1 -> the default path; else r9 = the theme -> the theme path.
const CHOICE_TAIL: [u8; 40] = [
    0x48, 0x83, 0xc4, 0x28, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59, 0x48, 0x85, 0xc0, 0x74, 0x25, 0x48, 0x89,
    0x5c, 0x24, 0x08, 0x57, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0xda, 0x48, 0x8b, 0xf9, 0x48, 0x83, 0xf8,
    0x01, 0x74, 0x09, 0x4c, 0x8b, 0xc8,
];
/// The argument rewrite's head: push rcx rdx r8 r9, sub rsp 0x68.
const ARGUMENT_HEAD: [u8; 10] = [0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x48, 0x83, 0xec, 0x68];
/// The argument rewrite's tail: add rsp 0x68, pop r9 r8 rdx rcx.
const ARGUMENT_TAIL: [u8; 10] = [0x48, 0x83, 0xc4, 0x68, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59];
/// Theme::GetPaintMod's first 7 bytes (sub rsp, 0x28; mov r10, rcx).
const THEME_MOD_ORIG: [u8; 7] = [0x48, 0x83, 0xec, 0x28, 0x4c, 0x8b, 0xd1];
/// GetAvailablePaintThemes' first 10 bytes (push rdi; push r12; push r13; sub rsp, 0x50).
const AVAIL_THEMES_ORIG: [u8; 10] = [0x40, 0x57, 0x41, 0x54, 0x41, 0x55, 0x48, 0x83, 0xec, 0x50];
/// Theme::IsAvailable's dispatch after ARGUMENT_TAIL: 0 -> .go, 1 -> .ret0, ptr -> mov r8, rax.
const THEME_AVAIL_DISPATCH: [u8; 14] =
    [0x48, 0x85, 0xc0, 0x74, 0x09, 0x48, 0x83, 0xf8, 0x01, 0x74, 0x0e, 0x49, 0x89, 0xc0];
/// `int3`, the stub's filler.
const INT3: u8 = 0xcc;
/// The ModRM byte of `call [rip+d32]`.
const CALL_RIP: u8 = 0x15;
/// The ModRM byte of `jmp [rip+d32]`.
const JUMP_RIP: u8 = 0x25;

/// A stub being written: its bytes and the length so far.
struct StubBytes {
    /// The stub's room, int3 where nothing is written.
    bytes: [u8; STUB as usize],
    /// The bytes written so far.
    length: usize,
}

impl StubBytes {
    /// `bytes` at the end (pss_put).
    fn put(&mut self, bytes: &[u8]) {
        self.bytes[self.length..self.length + bytes.len()].copy_from_slice(bytes);
        self.length += bytes.len();
    }

    /// `call` or `jmp [rip+d]` (ModRM `op`) to the address kept at stub offset `slot` (pss_abs).
    fn put_indirect(&mut self, op: u8, slot: usize) {
        self.put(&[0xff, op]);
        let displacement = (slot as u32).wrapping_sub(self.length as u32 + 4) as i32;
        self.put(&displacement.to_le_bytes());
    }

    /// The 8-byte address `value` at stub offset `at`.
    fn write_word(&mut self, at: usize, value: usize) {
        self.bytes[at..at + 8].copy_from_slice(&(value as u64).to_le_bytes());
    }
}

/// The address X4's code runs at for the 9.00 RVA `rva` (X4B(pnat_base, rva)).
fn x4_code(rva: u32) -> usize {
    image::address_in(c_api::image_base(), rva).value()
}

/// Hook `hook`'s stub bytes: the whole reader, the clothing choice or a getter's argument (pss_write_stub).
pub fn stub(hook: u32) -> [u8; STUB as usize] {
    let mut stub = StubBytes { bytes: [INT3; STUB as usize], length: 0 };
    if hook == HOOK_PAINT || hook == HOOK_ILLEGAL || hook == HOOK_REPAINT || hook == HOOK_AVAIL_THEMES {
        // The whole function in Rust: r9..r11 and xmm0..5 kept as the native ones leave them.
        stub.put(&WHOLE_HEAD);
        stub.put(&SAVE_XMM);
        stub.put_indirect(CALL_RIP, 0x68);
        stub.put(&LOAD_XMM);
        stub.put(&WHOLE_TAIL);
        let reader = if hook == HOOK_PAINT {
            Code::of::<PaintFn>(paint_for).address().value()
        } else if hook == HOOK_ILLEGAL {
            Code::of::<IllegalFn>(illegal_to).address().value()
        } else if hook == HOOK_REPAINT {
            Code::of::<RepaintFn>(repaint).address().value()
        } else {
            Code::of::<AvailThemesFn>(avail_themes).address().value()
        };
        stub.write_word(0x68, reader);
    } else if hook == HOOK_CLOTHING {
        // The choice in Rust, then X4's own frame and body: the theme path, the default path or X4's own.
        stub.put(&CHOICE_HEAD);
        stub.put_indirect(CALL_RIP, 0x60);
        stub.put(&CHOICE_TAIL);
        stub.put_indirect(JUMP_RIP, 0x68); // the theme path
        stub.put_indirect(JUMP_RIP, 0x70); // the default path
        stub.put(&c_api::hook_original(HOOK_CLOTHING)); // X4's first instruction, mov [rsp+8],rbx
        stub.put_indirect(JUMP_RIP, 0x78); // X4's own path behind it
        stub.write_word(0x60, Code::of::<ClothingFn>(clothing_for).address().value());
        let paths = &data::npc::proposed::site::CLOTHING_THEME_FOR_FACTION_THEME_PATH;
        stub.write_word(0x68, x4_code(paths.rva));
        stub.write_word(
            0x70,
            x4_code(data::npc::proposed::site::CLOTHING_THEME_FOR_FACTION_DEFAULT_PATH.rva),
        );
        stub.write_word(0x78, x4_code(data::npc::proposed::site::CLOTHING_THEME_FOR_FACTION_AFTER_ENTRY.rva));
    } else if hook == HOOK_THEME_AVAIL {
        // Theme::IsAvailable(rcx=theme, rdx=bp, r8=faction, r9b=permit): filter hidden tag and alias r8.
        stub.put(&ARGUMENT_HEAD);
        stub.put(&SAVE_XMM);
        stub.put(&[0x4c, 0x89, 0xc2]); // mov rdx, r8
        stub.put_indirect(CALL_RIP, 0x70);
        stub.put(&LOAD_XMM);
        stub.put(&ARGUMENT_TAIL);
        stub.put(&THEME_AVAIL_DISPATCH);
        stub.put(&c_api::hook_original(HOOK_THEME_AVAIL)); // mov [rsp+8], rbx
        stub.put_indirect(JUMP_RIP, 0x78);
        stub.put(&[0x31, 0xc0, 0xc3]); // xor eax, eax; ret
        stub.write_word(0x70, Code::of::<ThemeAvailFn>(theme_avail_faction).address().value());
        stub.write_word(0x78, x4_code(data::theme::proposed::function::IS_AVAILABLE.rva) + 5);
    } else if hook == HOOK_THEME_MOD {
        // Theme::GetPaintMod(rcx=theme, rdx=faction): rewrite rdx through theme_faction.
        stub.put(&ARGUMENT_HEAD);
        stub.put(&SAVE_XMM);
        stub.put(&[0x48, 0x8b, 0x8c, 0x24, 0x78, 0, 0, 0]); // mov rcx, [rsp+0x78]
        stub.put_indirect(CALL_RIP, 0x70);
        stub.put(&[0x48, 0x89, 0x84, 0x24, 0x78, 0, 0, 0]); // mov [rsp+0x78], rax
        stub.put(&LOAD_XMM);
        stub.put(&ARGUMENT_TAIL);
        stub.put(&THEME_MOD_ORIG);
        stub.put_indirect(JUMP_RIP, 0x78);
        stub.write_word(0x70, Code::of::<ThemeFactionFn>(theme_faction).address().value());
        stub.write_word(
            0x78,
            x4_code(data::theme::proposed::function::GET_PAINT_MOD.rva) + THEME_MOD_ORIG.len(),
        );
    } else {
        // The faction ID argument rewritten in its saved register, then the entry's first instructions.
        let getter = c_api::getter(hook - HOOK_ARG0);
        let saved = (0x68 + if getter.argument_in_rdx { 0x10 } else { 0x18 }) as u8;
        stub.put(&ARGUMENT_HEAD);
        stub.put(&SAVE_XMM);
        stub.put(&[0x48, 0x8b, 0x8c, 0x24, saved, 0, 0, 0]); // mov rcx, [rsp+saved]
        stub.put_indirect(CALL_RIP, 0x70);
        stub.put(&[0x48, 0x89, 0x84, 0x24, saved, 0, 0, 0]); // mov [rsp+saved], rax
        stub.put(&LOAD_XMM);
        stub.put(&ARGUMENT_TAIL);
        stub.put(&getter.prologue[..getter.prologue_length]);
        stub.put_indirect(JUMP_RIP, 0x78);
        stub.write_word(0x70, Code::of::<ArgumentFn>(faction_argument).address().value());
        stub.write_word(0x78, x4_code(getter.rva) + getter.prologue_length);
    }
    stub.bytes
}

/// The trampoline of GetAvailablePaintThemes: first 10 bytes + abs jump to +10 (pss_write_avail_tramp).
pub fn avail_tramp() -> [u8; AVAIL_TRAMP_LEN] {
    let mut bytes = [INT3; AVAIL_TRAMP_LEN];
    bytes[..AVAIL_THEMES_ORIG.len()].copy_from_slice(&AVAIL_THEMES_ORIG);
    bytes[10] = 0xff;
    bytes[11] = JUMP_RIP;
    bytes[12..16].copy_from_slice(&0i32.to_le_bytes());
    let target =
        x4_code(data::lua::proposed::function::GET_AVAILABLE_PAINT_THEMES.rva) + AVAIL_THEMES_ORIG.len();
    bytes[16..24].copy_from_slice(&(target as u64).to_le_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avail_themes_trampoline_layout_matches_x4_prologue() {
        let mut bytes = [INT3; AVAIL_TRAMP_LEN];
        bytes[..AVAIL_THEMES_ORIG.len()].copy_from_slice(&AVAIL_THEMES_ORIG);
        bytes[10] = 0xff;
        bytes[11] = JUMP_RIP;
        bytes[12..16].copy_from_slice(&0i32.to_le_bytes());
        assert_eq!(&bytes[..10], &[0x40, 0x57, 0x41, 0x54, 0x41, 0x55, 0x48, 0x83, 0xec, 0x50]);
        assert_eq!(&bytes[10..16], &[0xff, 0x25, 0, 0, 0, 0]);
        assert_eq!(AVAIL_TRAMP_LEN, 24);
    }

    #[test]
    fn theme_avail_dispatch_offsets_match_stub_layout() {
        // test rax, rax (3) + je +9 (2) skips cmp rax,1 (4) + je +14 (2) + mov r8,rax (3) = 9 bytes.
        // je +14 skips mov r8,rax (3) + mov [rsp+8],rbx (5) + jmp [rip+d32] (6) = 14 bytes to xor eax,eax; ret.
        assert_eq!(THEME_AVAIL_DISPATCH.len(), 14);
        assert_eq!(THEME_AVAIL_DISPATCH[4], 9);
        assert_eq!(THEME_AVAIL_DISPATCH[10], 14);
        let code_len = ARGUMENT_HEAD.len()
            + SAVE_XMM.len()
            + 3
            + 6
            + LOAD_XMM.len()
            + ARGUMENT_TAIL.len()
            + THEME_AVAIL_DISPATCH.len()
            + 5
            + 6
            + 3;
        assert_eq!(code_len, 97);
        assert!(code_len <= 0x70, "stub must stay below pointer slots at 0x70..0x80");
    }
}
