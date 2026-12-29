//! Install and restore (C: ofd_pins, ofd_alloc_page, ofd_abs_jump, ofd_write_map_stub, ofd_install,
//! ofd_restore, ofd_intact): X4's offer entry jumps to a page near it, whose stub jumps to ofd_entry and whose
//! trampoline runs the entry's first instructions and jumps back into X4; UniverseMapBehavior's accepted-mission
//! loop calls the map stub on the same page to filter foreign missions during local presentation.
use x4::patch::{CodePage, UnwindOp, add_unwind, call_bytes, jump_bytes, rel32};
use x4::{Address, CText, image};

use super::c_api;
use super::types::{
    HEAD, HEAD_BYTES, MAP_HEAD_BYTES, MAP_PATCH, MAP_SITE, MAP_STUB, MAP_STUB_SIZE, PAGE, PATCH, ROUTINE,
    STUB, TRAMPOLINE,
};

/// The page search stops before this distance.
const SEARCH_SPAN: usize = 0x7000_0000;
/// Bytes of `mov rax, target; jmp rax`.
const ABSOLUTE_JUMP: usize = 12;

/// X4's entry of the routine.
fn routine() -> Address {
    Address::new(image::p(ROUTINE) as usize)
}

/// X4's accepted-mission loop site in UniverseMapBehavior (`0xdd9fd4`).
fn map_site() -> Address {
    Address::new(image::p(MAP_SITE) as usize)
}

/// X4's code as pinned (the routine, its two predicates, the memory add, the map loop), and the two patched sites.
pub fn pins() -> bool {
    c_api::image_loaded()
        && c_api::routine_pinned()
        && x4::c::slice(routine().as_c().cast_const(), HEAD) == HEAD_BYTES
        && c_api::predicates_pinned()
        && c_api::map_loop_pinned()
        && x4::c::slice(map_site().as_c().cast_const(), MAP_PATCH) == MAP_HEAD_BYTES
}

/// A page within half a 32-bit jump's reach of the routine, for the stub and the trampoline; null when none.
fn alloc_page() -> *mut u8 {
    let reach = |page: CodePage<PAGE>| {
        let d = (page.as_c() as i64).wrapping_sub(routine().value() as i64);
        d > i64::from(i32::MIN / 2) && d < i64::from(i32::MAX / 2)
    };
    let base = Address::new(image::base() as usize);
    CodePage::<PAGE>::near_in(base, ROUTINE, SEARCH_SPAN, reach).map_or(core::ptr::null_mut(), CodePage::as_c)
}

/// `mov rax, target; jmp rax`.
fn absolute_jump(target: usize) -> [u8; ABSOLUTE_JUMP] {
    let mut bytes = [0u8; ABSOLUTE_JUMP];
    bytes[..2].copy_from_slice(&[0x48, 0xb8]);
    bytes[2..10].copy_from_slice(&(target as u64).to_le_bytes());
    bytes[10..].copy_from_slice(&[0xff, 0xe0]);
    bytes
}

/// Called from `MAP_SITE` (`lea r15,[rdi+r8]; test r15,r15`): `sub rsp,0x28; lea rcx,[rdi+r8]; mov rax,target;
/// call rax; add rsp,0x28; mov r15,rax; test r15,r15; ret` (31 bytes).
fn map_stub_bytes(target: usize) -> [u8; MAP_STUB_SIZE] {
    const HEAD_OP: [u8; 10] = [0x48, 0x83, 0xec, 0x28, 0x4a, 0x8d, 0x0c, 0x07, 0x48, 0xb8];
    const TAIL_OP: [u8; 13] = [0xff, 0xd0, 0x48, 0x83, 0xc4, 0x28, 0x49, 0x89, 0xc7, 0x4d, 0x85, 0xff, 0xc3];
    let mut bytes = [0u8; MAP_STUB_SIZE];
    bytes[..10].copy_from_slice(&HEAD_OP);
    bytes[10..18].copy_from_slice(&(target as u64).to_le_bytes());
    bytes[18..].copy_from_slice(&TAIL_OP);
    bytes
}

/// Seven-byte replacement at `MAP_SITE`: `call rel32; nop2` (66 90).
fn map_patch_bytes(rel: i64) -> [u8; MAP_PATCH] {
    let mut bytes = [0u8; MAP_PATCH];
    bytes[..5].copy_from_slice(&call_bytes(rel));
    bytes[5] = 0x66;
    bytes[6] = 0x90;
    bytes
}

/// Points the routine's entry and map mission loop at the page; true when both are ours, else false with ofd_why.
pub fn install() -> bool {
    if c_api::installed() {
        return true;
    }
    if !pins() {
        c_api::why_set(CText::of(c"pins"));
        return false;
    }
    if c_api::page().is_null() {
        c_api::page_set(alloc_page());
    }
    let Some(page) = CodePage::<PAGE>::from_c(c_api::page()) else {
        c_api::why_set(CText::of(c"page"));
        return false;
    };
    let written = page.write(|w| {
        w.fill_int3(0, PAGE as u32)
            && w.copy(STUB as u32, &absolute_jump(c_api::entry_address()))
            && w.copy(TRAMPOLINE as u32, &HEAD_BYTES)
            && w.copy((TRAMPOLINE + HEAD) as u32, &absolute_jump(routine().value() + HEAD))
            && w.copy(MAP_STUB as u32, &map_stub_bytes(c_api::map_mission_address()))
    });
    if !written {
        c_api::why_set(CText::of(c"page"));
        return false;
    }
    let map_stub = Address::new(page.as_c() as usize + MAP_STUB);
    let base = Address::new(image::base() as usize);
    if !add_unwind(
        base,
        c"offer_discovery map",
        map_stub,
        MAP_STUB_SIZE as u32,
        0,
        &[UnwindOp::alloc(4, 0x28)],
    ) {
        c_api::why_set(CText::of(c"unwind"));
        return false;
    }
    let stub = Address::new(page.as_c() as usize + STUB);
    let patched: [u8; PATCH] = jump_bytes(rel32(routine(), stub));
    c_api::patched_set(&patched);
    let map_patched = map_patch_bytes(rel32(map_site(), map_stub));
    c_api::map_patched_set(&map_patched);
    c_api::counters_clear();
    if !c_api::entry_swap(&HEAD_BYTES[..PATCH], &patched) {
        c_api::why_set(CText::of(c"entry"));
        return false;
    }
    if !c_api::map_swap(&MAP_HEAD_BYTES, &map_patched) {
        let _ = c_api::entry_swap(&patched, &HEAD_BYTES[..PATCH]);
        c_api::why_set(CText::of(c"map"));
        return false;
    }
    c_api::installed_set(true);
    c_api::why_set(CText::of(c"-"));
    true
}

/// X4's entries back; ofd_why says "restore" when the bytes were not ours any more.
pub fn restore() {
    if !c_api::installed() {
        return;
    }
    let ok_fn = c_api::entry_swap(&c_api::patched(), &HEAD_BYTES[..PATCH]);
    let ok_map = c_api::map_swap(&c_api::map_patched(), &MAP_HEAD_BYTES);
    if ok_fn && ok_map {
        c_api::installed_set(false);
        c_api::why_set(CText::of(c"off"));
    } else {
        c_api::why_set(CText::of(c"restore"));
    }
}

/// Both patched entries are ours, or the hook is off.
pub fn intact() -> bool {
    !c_api::installed()
        || (x4::c::slice(routine().as_c().cast_const(), PATCH) == c_api::patched()
            && x4::c::slice(map_site().as_c().cast_const(), MAP_PATCH) == c_api::map_patched())
}

#[cfg(test)]
mod tests {
    use super::{MAP_PATCH, MAP_STUB_SIZE, map_patch_bytes, map_stub_bytes};

    /// The map stub encodes sub rsp,0x28; lea rcx,[rdi+r8]; mov rax,target; call rax; add rsp,0x28; mov r15,rax; test r15,r15; ret.
    #[test]
    fn map_stub_and_patch_encode_expected_x64_bytes() {
        let target: usize = 0x1122_3344_5566_7788;
        let stub = map_stub_bytes(target);
        assert_eq!(stub.len(), MAP_STUB_SIZE);
        assert_eq!(&stub[..4], &[0x48, 0x83, 0xec, 0x28]);
        assert_eq!(&stub[4..8], &[0x4a, 0x8d, 0x0c, 0x07]);
        assert_eq!(&stub[8..10], &[0x48, 0xb8]);
        assert_eq!(&stub[10..18], &(target as u64).to_le_bytes());
        assert_eq!(&stub[18..20], &[0xff, 0xd0]);
        assert_eq!(&stub[20..24], &[0x48, 0x83, 0xc4, 0x28]);
        assert_eq!(&stub[24..27], &[0x49, 0x89, 0xc7]);
        assert_eq!(&stub[27..30], &[0x4d, 0x85, 0xff]);
        assert_eq!(stub[30], 0xc3);

        let patch = map_patch_bytes(0x1234);
        assert_eq!(patch.len(), MAP_PATCH);
        assert_eq!(patch[0], 0xe8);
        assert_eq!(&patch[1..5], &0x1234i32.to_le_bytes());
        assert_eq!(&patch[5..7], &[0x66, 0x90]);
    }
}
