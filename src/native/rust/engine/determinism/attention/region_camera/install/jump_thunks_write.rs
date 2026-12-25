//! Region camera jump stubs. The replayed instructions and register saves are part of the patch ABI.
//! Only the region branches depend on the stub's location, which can differ from the output buffer.
use x4::data::highway_flight_control_model::proposed::site as highway;
use x4::data::mass_traffic::proposed::site as traffic;
use x4::data::region::proposed as region;
use x4::{Address, image, patch};

use super::super::c_api;
use super::super::sites::forms_read;
use super::super::types::group;
use super::super::x4_needs::JUMP_SITES;

/// Save xmm0 and pass the runtime ID from rbp.
const SPEED_HEAD: [u8; 15] =
    [0x48, 0x83, 0xec, 0x30, 0xf3, 0x0f, 0x11, 0x44, 0x24, 0x20, 0x48, 0x89, 0xe9, 0x48, 0xb8];
/// Replace rbp with the seed, restore xmm0 and load the original multiplier into rax.
const SPEED_TAIL: [u8; 31] = [
    0xff, 0xd0, 0x48, 0x89, 0xc5, 0xf3, 0x0f, 0x10, 0x44, 0x24, 0x20, 0x48, 0x83, 0xc4, 0x30, 0x48, 0xb8,
    0x2d, 0x7f, 0x95, 0x4c, 0x2d, 0xf4, 0x51, 0x58, 0xff, 0x25, 0, 0, 0, 0,
];
/// Preserve xmm1 and read the runtime ID through rax.
const WOBBLE_HEAD: [u8; 16] =
    [0x48, 0x83, 0xec, 0x30, 0xf3, 0x0f, 0x7f, 0x4c, 0x24, 0x20, 0x48, 0x8b, 0x48, 0x08, 0x48, 0xb8];
/// Store the seed in the stack slot of the wobble state and restore xmm1.
const WOBBLE_TAIL: [u8; 23] = [
    0xff, 0xd0, 0xf3, 0x0f, 0x6f, 0x4c, 0x24, 0x20, 0x48, 0x89, 0x44, 0x24, 0x68, 0x48, 0x83, 0xc4, 0x30,
    0xff, 0x25, 0, 0, 0, 0,
];
/// Save xmm4 and read the runtime ID through rcx.
const BUMP_HEAD: [u8; 16] =
    [0x48, 0x83, 0xec, 0x30, 0xf3, 0x0f, 0x7f, 0x64, 0x24, 0x20, 0x48, 0x8b, 0x49, 0x08, 0x48, 0xb8];
/// Return the seed in rdx, restore xmm4, zero xmm1 and set the flags for the sign test.
const BUMP_TAIL: [u8; 27] = [
    0xff, 0xd0, 0x48, 0x89, 0xc2, 0xf3, 0x0f, 0x6f, 0x64, 0x24, 0x20, 0x0f, 0x57, 0xc9, 0x48, 0x83, 0xc4,
    0x30, 0x48, 0x85, 0xd2, 0xff, 0x25, 0, 0, 0, 0,
];
/// Pass the cluster, position and frame from rdi, r13 and rsi.
const MINING_HEAD: [u8; 15] =
    [0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xf9, 0x4c, 0x89, 0xea, 0x49, 0x89, 0xf0, 0x48, 0xb8];
/// Keep the mining result in ebx and replay the no-reference state before resuming.
const MINING_TAIL: [u8; 43] = [
    0xff, 0xd0, 0x48, 0x83, 0xc4, 0x20, 0x0f, 0xb6, 0xd8, 0x41, 0xbc, 0x02, 0, 0, 0, 0x41, 0xbe, 0x17, 0, 0,
    0, 0x44, 0x89, 0xb5, 0xe8, 0x01, 0, 0, 0x48, 0xc7, 0x44, 0x24, 0x60, 0, 0, 0, 0, 0xff, 0x25, 0, 0, 0, 0,
];
/// Save rax, rcx, rdx and r8 before passing the zone from rsi.
const SECTOR_HEAD: [u8; 29] = [
    0x48, 0x83, 0xec, 0x40, 0x48, 0x89, 0x44, 0x24, 0x20, 0x48, 0x89, 0x4c, 0x24, 0x28, 0x48, 0x89, 0x54,
    0x24, 0x30, 0x4c, 0x89, 0x44, 0x24, 0x38, 0x48, 0x89, 0xf1, 0x48, 0xb8,
];
/// Use the answer in r9 or replay the native test. The four displacements are filled in last.
const SECTOR_AFTER: [u8; 75] = [
    0xff, 0xd0, 0x49, 0x89, 0xc1, 0x48, 0x8b, 0x44, 0x24, 0x20, 0x48, 0x8b, 0x4c, 0x24, 0x28, 0x48, 0x8b,
    0x54, 0x24, 0x30, 0x4c, 0x8b, 0x44, 0x24, 0x38, 0x48, 0x83, 0xc4, 0x40, 0x49, 0x83, 0xf9, 0x01, 0x72,
    0x12, 0x74, 0x0b, 0x4c, 0x89, 0xcb, 0x41, 0xb4, 0x01, 0xe9, 0, 0, 0, 0, 0xe9, 0, 0, 0, 0, 0xf7, 0x84,
    0x30, 0x1c, 0x01, 0, 0, 0, 0, 0x01, 0, 0x0f, 0x84, 0, 0, 0, 0, 0xe9, 0, 0, 0, 0,
];
/// Save the zone and bank offset for the native removal test.
const KEPT_HEAD: [u8; 19] = [
    0x48, 0x83, 0xec, 0x30, 0x48, 0x89, 0x44, 0x24, 0x20, 0x48, 0x89, 0x4c, 0x24, 0x28, 0x48, 0x89, 0xc1,
    0x48, 0xb8,
];
/// Choose the generation path from rdx or test the native removal flag.
const KEPT_AFTER: [u8; 58] = [
    0xff, 0xd0, 0x48, 0x89, 0xc2, 0x48, 0x8b, 0x44, 0x24, 0x20, 0x48, 0x8b, 0x4c, 0x24, 0x28, 0x48, 0x83,
    0xc4, 0x30, 0x48, 0x83, 0xfa, 0x01, 0x72, 0x0b, 0x0f, 0x87, 0, 0, 0, 0, 0xe9, 0, 0, 0, 0, 0xf7, 0x84,
    0x01, 0x1c, 0x01, 0, 0, 0, 0, 0x04, 0, 0x0f, 0x85, 0, 0, 0, 0, 0xe9, 0, 0, 0, 0,
];

/// Every recipe loads the hook address into rax between its setup and the indirect call.
fn emit<const H: usize, const T: usize>(out: Address, head: [u8; H], hook: Address, tail: [u8; T]) -> usize {
    out.store_plain(head);
    out.offset(H).store_plain(hook);
    out.offset(H + 8).store_plain(tail);
    H + 8 + T
}

/// Highway and mining jump through the absolute address following the last instruction.
fn resume_at(out: Address, length: usize, resume: Address) -> u32 {
    out.offset(length).store_plain(resume);
    (length + 8) as u32
}

/// Seed the speed multiplier and resume at the multiplication.
pub fn speed(out: Address, resume: Address) -> u32 {
    resume_at(out, emit(out, SPEED_HEAD, c_api::seed_entry(), SPEED_TAIL), resume)
}

/// Seed the tube wobble without changing its floating point range.
pub fn wobble(out: Address, resume: Address) -> u32 {
    resume_at(out, emit(out, WOBBLE_HEAD, c_api::seed_entry(), WOBBLE_TAIL), resume)
}

/// Seed the bump and preserve the sign flags across the final jump.
pub fn bump(out: Address, resume: Address) -> u32 {
    resume_at(out, emit(out, BUMP_HEAD, c_api::seed_entry(), BUMP_TAIL), resume)
}

/// Relocate from the real stub, including when building a scratch copy for an ownership check.
fn relocate(out: Address, at: Address, base: usize, branches: [(usize, u32); 4]) {
    for (field, rva) in branches {
        let offset = base + field;
        // rel32 measures five bytes from the last opcode byte, ending just past this four-byte field.
        let delta = patch::rel32(at.offset(offset - 1), image::address(rva));
        out.offset(offset).store_plain(delta as i32);
    }
}

/// Preserve the native sector walk and both ways to leave an entry untested.
pub fn sector(out: Address, at: Address) -> u32 {
    let length = emit(out, SECTOR_HEAD, c_api::sector_entry(), SECTOR_AFTER);
    let found = region::GENERATE_ENTRY_ZONE_SECTOR_FOUND;
    let untested = region::GENERATE_ENTRY_ZONE_SECTOR_UNTESTED;
    let walk = region::GENERATE_ENTRY_ZONE_SECTOR_WALK;
    let branches = [(44, found), (49, untested), (66, untested), (71, walk)];
    relocate(out, at, length - SECTOR_AFTER.len(), branches);
    length as u32
}

/// Patch both pairs of destinations for the simulated and native removal tests.
pub fn kept(out: Address, at: Address) -> u32 {
    let length = emit(out, KEPT_HEAD, c_api::kept_entry(), KEPT_AFTER);
    let skip = region::pin::GENERATE_ENTRY_ZONE_REMOVED_SKIP.rva;
    let keep = region::GENERATE_ENTRY_ZONE_REMOVED_KEEP;
    let branches = [(27, skip), (32, keep), (49, skip), (54, keep)];
    relocate(out, at, length - KEPT_AFTER.len(), branches);
    length as u32
}

/// Scene membership takes precedence over the site address. The original fallback is the mining test.
pub fn write(i: u32, out: Address, resume: Address) -> u32 {
    let jump = JUMP_SITES.at(i as usize);
    let rva = jump.rva;
    if u32::from(jump.group) == group::VIEW_SCENES {
        c_api::scene_jump(out, resume)
    } else if rva == traffic::RENDER_EARLY_QUEUE_SITE.rva {
        c_api::queue_jump(out)
    } else if rva == traffic::RENDER_HOOK_SITE.rva {
        c_api::traffic_jump(out)
    } else if rva == traffic::RENDER_START_TIME_SITE.rva {
        c_api::traffic_start_jump(out)
    } else if rva == traffic::RENDER_END_TIME_SITE.rva {
        c_api::traffic_end_jump(out)
    } else if rva == highway::INIT_SPEED_MULTIPLIER_SITE.rva {
        speed(out, resume)
    } else if rva == highway::STEP_WOBBLE_SEED_SITE.rva {
        wobble(out, resume)
    } else if rva == highway::STEP_BUMP_SEED_SITE.rva {
        bump(out, resume)
    } else if rva == region::site::GENERATE_ENTRY_ZONE_SECTOR_SITE.rva {
        sector(out, forms_read::jump_stub(i).unwrap_or(Address::NULL))
    } else if rva == region::site::GENERATE_ENTRY_ZONE_REMOVED_SITE.rva {
        kept(out, forms_read::jump_stub(i).unwrap_or(Address::NULL))
    } else {
        resume_at(out, emit(out, MINING_HEAD, c_api::mining_entry(), MINING_TAIL), resume)
    }
}
