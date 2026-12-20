//! X4 9.00 RVAs, expected instruction bytes, and the 8-byte patch words for `CutsceneManager::destroy`.
//! All RVAs below are mapped in `x4/build_table.h` on both build 611726 (delta 0) and 634655 (+0x120 code, 0 data).

/// `CutsceneManager::~CutsceneManager` entry RVA (9.00; +0x120 on 634655).
pub const DESTROY_RVA: u32 = 0x10f_0c10;
/// `lea rcx, [rdi+0x60]` immediately preceding the list-free call before map clearing.
pub const BEFORE_RVA: u32 = 0x10f_0c9e;
/// `call rel32` to the list-free helper (`0x110a3d0` on 9.00, `0x110a4f0` on 634655).
pub const CALL_RVA: u32 = 0x10f_0ca2;
/// Target of the list-free call before map clearing.
pub const LIST_FREE_TARGET: u32 = 0x110_a3d0;
/// Patch site: first instruction of the movie-lengths map clear (`lea rax, [rsp+0x20]`).
pub const SITE_RVA: u32 = 0x10f_0ca7;
/// `mov rcx, [rip+d32]` loading the static movie-lengths map root inside the clear loop.
pub const ROOT_LOAD_RVA: u32 = 0x10f_0cc7;
/// End of the node-free loop (`test rbx, rbx; jne back`).
pub const AFTER_RVA: u32 = 0x10f_0d95;
/// Destructor continuation target after the map clear (`mov rcx, [rdi+0xd8]`).
pub const TARGET_RVA: u32 = 0x10f_0d9a;
/// Static movie-lengths map root RVA (`0x31bf248`, delta 0 on both 611726 and 634655).
pub const ROOT_RVA: u32 = 0x31b_f248;

/// X4's bytes at `BEFORE_RVA`: `lea rcx, [rdi+0x60]; call ...`.
pub const BEFORE_BYTES: [u8; 5] = [0x48, 0x8d, 0x4f, 0x60, 0xe8];
/// X4's bytes at `AFTER_RVA` through `TARGET_RVA`: `test rbx, rbx; jne back; mov rcx, [rdi+0xd8]`.
pub const AFTER_BYTES: [u8; 12] = [0x48, 0x85, 0xdb, 0x75, 0xd6, 0x48, 0x8b, 0x8f, 0xd8, 0x00, 0x00, 0x00];

/// X4's bytes at `SITE_RVA`: `48 8d 44 24 20 | 48 89 44` (`lea rax, [rsp+0x20]; mov [rsp+..], rax`).
pub const ORIGINAL: u64 = 0x4489_4820_2444_8d48;
/// Patched word: `e9 ee 00 00 00` (`jmp +0xee` to `TARGET_RVA`), preserving X4's upper three bytes.
pub const PATCHED: u64 = 0x4489_4800_0000_eee9;
/// x86 length of `call rel32`.
pub const CALL_SIZE: u32 = 5;
/// x86 prefix + opcode + ModRM of `mov rcx, [rip+d32]`.
pub const ROOT_LOAD_PREFIX: [u8; 3] = [0x48, 0x8b, 0x0d];
/// x86 length of `mov rcx, [rip+d32]` (d32 starts at +3).
pub const LOAD_SIZE: usize = 7;
