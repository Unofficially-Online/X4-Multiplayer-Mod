//! What the C unit sees of pilot stock view while its neighbours are C (tools/dev/rust_shell.py): the install,
//! check and restore pilot_native calls, the sample and the replay pilot_stock calls, the replayed view
//! region_camera reads, the status fields, the four stubs X4 calls through the trampolines (under their C names:
//! the tests take their addresses) and the patch helpers about twenty modules use (pview_cas, pview_abs_jump,
//! pview_mov_rax); the C it reads: its own state and the five sites' table (C in both builds:
//! pilot_stock_view/types.h, pilot_stock_view/c_shared.h), the issued tick, the slot scope, the threads, the
//! image stand-in and pilot_native's player, mode and Universe slot, the UI replay's families, read_local.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::Address;
use x4::c::*;
use crate::win_ffi::{c_long, c_ulong};
use x4::hook::Code;
use x4::mem::Plain;

use super::sample_replay::{external_view, of, replay, sample, slot_count, soft_target};
use super::sites_install::{add_unwinds, alloc_page, install, intact, swap, trampoline_at, uninstall};
use super::status_write::status;
use super::trampoline_bytes::{ABSOLUTE_JUMP, MOV_RAX, absolute_jump, mov_rax, trampoline};
use super::types::{
    CALL, ENGINE, FOV, JUMP, MISSILE, ORIGINAL, PAGE, PATCH, PILOT_SLOTS, SHIP, SITES, TICK_MASK, TRAMP,
    WEAPON,
};
use super::view_answer::{cockpit_stub, external_stub, floating_stub, fov_stub};

/// The FOV stub's type (X4's float read).
type FovStub = extern "C" fn() -> f32;
/// The other stubs' type (X4's byte tests).
type TestStub = extern "C" fn() -> u8;

/// The exported stub site `site`'s trampoline calls or jumps to (the address C's `(void *)pview_*_stub` is).
pub fn stub_address(site: usize) -> usize {
    let code = match site {
        FOV => Code::of::<FovStub>(c_functions::pview_fov_stub),
        ENGINE => Code::of::<TestStub>(c_functions::pview_cockpit_stub),
        SHIP => Code::of::<TestStub>(c_functions::pview_external_stub),
        _ => Code::of::<TestStub>(c_functions::pview_floating_stub),
    };
    code.as_c() as usize
}

/// The installed flag (C's pview_installed != 0).
pub fn installed() -> bool {
    installed_c() != 0
}

/// The installed flag as C keeps it (an int: the status row prints it).
pub fn installed_value() -> i32 {
    installed_c()
}

/// The installed flag set (C's 1 or 0).
pub fn installed_set(on: bool) {
    installed_set_c(flag(on));
}

/// Slot index `i`'s packed view (read by compare-and-swap, as every thread reads it).
pub fn view_state(i: u32) -> u64 {
    view_state_c(i)
}

/// Slot index `i`'s packed view replaced (InterlockedExchange64).
pub fn view_state_set(i: u32, packed: u64) {
    view_state_set_c(i, packed);
}

/// One read of `site` counted in total and in `phase` (Interlocked).
pub fn count_call(site: usize, phase: usize) {
    count_call_c(site as c_uint, phase as c_uint);
}

/// Reads of `site` so far.
pub fn calls(site: usize) -> i64 {
    calls_c(site as c_uint)
}

/// Reads of `site` in `phase` so far.
pub fn thread_calls(phase: usize, site: usize) -> i64 {
    thread_calls_c(phase as c_uint, site as c_uint)
}

/// The frame thread is rendering a slot (render_rng's flag).
pub fn rendering_in_slot() -> bool {
    rendering_in_slot_c() != 0
}

/// The main thread's ID.
pub fn main_thread() -> u32 {
    main_thread_c()
}

/// X4's FOV and floating functions are both set (pilot_native sets them; the tests set their own).
pub fn fns_set() -> bool {
    fns_set_c() != 0
}

/// X4's floating-view test.
pub fn floating() -> bool {
    floating_c() != 0
}

/// The UI replay replays the target family (the slot's target then comes from the replay, not this client).
pub fn target_family_replayed() -> bool {
    target_family_replayed_c() != 0
}

/// Stock piloting is armed (pilot_native in its stock mode).
pub fn stock_armed() -> bool {
    stock_armed_c() != 0
}

/// `out` read from `from` as read_local reads (a guarded copy); false when the read failed.
pub fn read_local<T: Plain>(from: Address, out: &mut T) -> bool {
    read_local_c(from, (out as *mut T).cast(), size_of::<T>()) != 0
}

/// Site `i`'s 9.00 RVA.
pub fn site_rva(i: usize) -> u32 {
    site_rva_c(i as c_uint)
}

/// Site `i`'s first instruction's length (the bytes checked before the install).
pub fn site_length(i: usize) -> usize {
    site_length_c(i as c_uint) as usize
}

/// Site `i`'s kind (JUMP or CALL).
pub fn site_kind(i: usize) -> u32 {
    site_kind_c(i as c_uint)
}

/// Site `i`'s first continuation's 9.00 RVA (a call site's: the function it called).
pub fn site_resume_a(i: usize) -> u32 {
    site_resume_a_c(i as c_uint)
}

/// Site `i`'s second continuation's 9.00 RVA (0: none).
pub fn site_resume_b(i: usize) -> u32 {
    site_resume_b_c(i as c_uint)
}

/// Site `i`'s original bytes as the running build has them (PVIEW_ORIGINAL) into `out`.
pub fn site_original(i: usize, out: &mut [u8; ORIGINAL]) {
    site_original_c(i as c_uint, out.as_mut_ptr());
}

/// pview_sample for C: `*fov` written as C writes it (before its finiteness check), `*bits` and `*target` on
/// success only.
fn sample_c(bits: *mut u8, fov: *mut f32, target: *mut u64) -> c_int {
    let mut factor = get(fov);
    let sampled = sample(&mut factor);
    put(fov, factor);
    let Some(sampled) = sampled else {
        return 0;
    };
    put(bits, sampled.bits);
    put(target, sampled.target);
    1
}

/// pview_of for C: the view and the soft target written only for a slot while installed.
fn of_c(slot: c_uint, cockpit: *mut u8, floating: *mut u8, fov: *mut f32, target: *mut u64) -> c_int {
    let Some((view, soft)) = of(slot) else {
        return 0;
    };
    put(cockpit, view.cockpit);
    put(floating, view.floating);
    put(fov, view.fov);
    put(target, soft);
    1
}

/// pview_cas for C: `n` bytes at `expected` and `value`.
fn cas_c(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int {
    flag(swap(rva, slice(expected, n as usize), slice(value, n as usize)))
}

/// pview_abs_jump for C: `jmp [rip+0]; dq target` at `p`; its length.
fn abs_jump_c(p: *mut u8, target: *const c_void) -> c_uint {
    slice_mut(p, ABSOLUTE_JUMP).copy_from_slice(&absolute_jump(target as usize));
    ABSOLUTE_JUMP as c_uint
}

/// pview_write_tramp for C: site `site`'s trampoline, 0x40 bytes, at `p` (the unwind test writes its own).
fn write_tramp_c(site: c_uint, p: *mut u8) {
    slice_mut(p, TRAMP).copy_from_slice(&trampoline(site as usize));
}

/// pview_mov_rax for C: `mov rax, value` at `p`; its length.
fn mov_rax_c(p: *mut u8, value: *const c_void) -> c_uint {
    slice_mut(p, MOV_RAX).copy_from_slice(&mov_rax(value as usize));
    MOV_RAX as c_uint
}

x4::c_api! {
    module "players/input/pilot_stock_view" prefix x4pview;
    functions {
        fn pview_alloc_page() -> *mut u8 = alloc_page();
        fn pview_install() -> c_int = flag(install());
        fn pview_intact() -> c_int = flag(intact());
        fn pview_uninstall() -> c_int = flag(uninstall());
        fn pview_sample(bits: *mut u8, fov: *mut f32, target: *mut u64) -> c_int = sample_c(bits, fov, target);
        fn pview_replay(slot: c_uint, tick: u64, valid: c_int, bits: u8, fov: f32, target: u64) =
            replay(slot, tick, valid != 0, bits, fov, target);
        fn pview_of(slot: c_uint, cockpit: *mut u8, floating: *mut u8, fov: *mut f32, target: *mut u64) -> c_int =
            of_c(slot, cockpit, floating, fov, target);
        fn vpl_slot_count() -> c_uint = slot_count();
        fn vpl_soft_target(k: c_uint) -> u64 = soft_target(k);
        fn vpl_external_view(k: c_uint) -> c_int = flag(external_view(k));
        fn pview_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status);
        #[hook] fn pview_fov_stub() -> f32 = fov_stub();
        #[hook] fn pview_cockpit_stub() -> u8 = cockpit_stub();
        #[hook] fn pview_external_stub() -> u8 = external_stub();
        #[hook] fn pview_floating_stub() -> u8 = floating_stub();
        fn pview_cas(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int =
            cas_c(rva, expected, value, n);
        fn pview_abs_jump(p: *mut u8, target: *const c_void) -> c_uint = abs_jump_c(p, target);
        fn pview_mov_rax(p: *mut u8, value: *const c_void) -> c_uint = mov_rax_c(p, value);
        fn pview_tramp(site: c_uint) -> *mut u8 = trampoline_at(site as usize).as_c();
        fn pview_write_tramp(site: c_uint, p: *mut u8) = write_tramp_c(site, p);
        fn pview_unwind() -> c_int = flag(add_unwinds());
    }
    imports {
        fn base() -> Address = "pnat_base";
        fn page() -> *mut u8 = "pview_page";
        fn page_set(page: *mut u8) = "(void)(pview_page = page)";
        fn installed_c() -> c_int = "pview_installed";
        fn installed_set_c(on: c_int) = "(void)(pview_installed = on)";
        fn view_state_c(i: c_uint) -> u64 = "(uint64_t)InterlockedCompareExchange64(&pview_state[i], 0, 0)";
        fn view_state_set_c(i: c_uint, packed: u64) = "(void)InterlockedExchange64(&pview_state[i], (LONG64)packed)";
        fn target_replay(i: c_uint) -> u64 = "pview_target_replay[i]";
        fn target_replay_set(i: c_uint, target: u64) = "(void)(pview_target_replay[i] = target)";
        fn target_tick(i: c_uint) -> u64 = "pview_target_tick[i]";
        fn target_tick_set(i: c_uint, tick: u64) = "(void)(pview_target_tick[i] = tick)";
        fn count_call_c(site: c_uint, phase: c_uint) =
            "(void)(InterlockedIncrement64(&pview_calls[site]), InterlockedIncrement64(&pview_thread_calls[phase][site]))";
        fn count_neutral() = "(void)InterlockedIncrement64(&pview_neutral)";
        fn count_sample() = "(void)InterlockedIncrement64(&pview_samples)";
        fn count_unportable() = "(void)InterlockedIncrement64(&pview_unportable)";
        fn calls_c(site: c_uint) -> i64 = "pview_calls[site]";
        fn thread_calls_c(phase: c_uint, site: c_uint) -> i64 = "pview_thread_calls[phase][site]";
        fn neutral() -> i64 = "pview_neutral";
        fn samples() -> i64 = "pview_samples";
        fn unportable() -> i64 = "pview_unportable";
        fn issued() -> u64 = "stats.issued";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn present_open() -> c_int = "(int)InterlockedCompareExchange(&pres_open, 0, 0)";
        fn main_thread_c() -> c_ulong = "main_thread";
        fn rendering_in_slot_c() -> c_long = "render_rng_in_slot";
        fn slot_player() -> Address = "pview_slot_player";
        fn slot_target() -> u64 = "pview_slot_target";
        fn local_player() -> Address = "pnat_player()";
        fn fns_set_c() -> c_int = "pview_fn.fov && pview_fn.floating";
        fn camera_fov(camera: Address) -> f32 = "pview_fn.fov(camera)";
        fn floating_c() -> u8 = "pview_fn.floating()";
        fn portable(runtime: u64) -> u64 = "pview_fn.portable ? pview_fn.portable(runtime) : 0";
        fn read_local_c(from: Address, to: *mut c_void, bytes: usize) -> c_int = "read_local(from, to, bytes)";
        fn universe_slot() -> Address = "X4B(pnat_base, PNAT_UNIVERSE)";
        fn target_family_replayed_c() -> c_int = "(uirep_families & UIREP_FAMILY_TARGET) != 0";
        fn stock_armed_c() -> c_int = "pnat_armed && pnat_mode == PNAT_MODE_STOCK";
        fn pilot_slot_count() -> c_uint = "pilot_slot_count";
        fn site_rva_c(i: c_uint) -> c_uint = "pview_sites[i].rva";
        fn site_length_c(i: c_uint) -> c_uint = "pview_sites[i].length";
        fn site_kind_c(i: c_uint) -> c_uint = "pview_sites[i].kind";
        fn site_resume_a_c(i: c_uint) -> c_uint = "pview_sites[i].resume_a";
        fn site_resume_b_c(i: c_uint) -> c_uint = "pview_sites[i].resume_b";
        fn site_original_c(i: c_uint, out: *mut u8) =
            "(void)memcpy(out, PVIEW_ORIGINAL(&pview_sites[i]), sizeof pview_sites[i].original)";
    }
    constants {
        PVIEW_SITES = SITES;
        PVIEW_PAGE = PAGE;
        PVIEW_PATCH = PATCH;
        PVIEW_JUMP = JUMP;
        PVIEW_CALL = CALL;
        PVIEW_FOV = FOV;
        PVIEW_ENGINE = ENGINE;
        PVIEW_SHIP = SHIP;
        PVIEW_WEAPON = WEAPON;
        PVIEW_MISSILE = MISSILE;
        PVIEW_TICK_MASK = TICK_MASK;
        PILOT_SLOTS = PILOT_SLOTS;
    }
}
