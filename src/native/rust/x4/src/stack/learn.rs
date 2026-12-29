//! Learn a recipe only from the observed results of a full Windows unwind in the guarded scope.
use core::cell::UnsafeCell;
use core::ptr;
use core::sync::atomic::{AtomicI32, AtomicI64, AtomicU32, AtomicU64, Ordering, fence};

use crate::guard::{FrameWalk, Scope};
use crate::thunk::registration::Function;
use crate::{Address, Register, mem, os};

use super::directory;
use super::runtime::{
    Entry, Recipe, Runtime, increment, x4uw_unwind_fast_frame_register, x4uw_unwind_fast_index,
    x4uw_unwind_fast_slot,
};

/// The slots of unwind_fast_reg, in the order in which the C cache stores them.
pub(super) const REGISTERS: [Register; 8] = [
    Register::Rbx,
    Register::Rbp,
    Register::Rsi,
    Register::Rdi,
    Register::R12,
    Register::R13,
    Register::R14,
    Register::R15,
];

/// Power-of-two capacity of the Rust-owned secondary overflow and dynamic-frame-pointer cache.
const EXTRA_SLOTS: usize = 16384;
/// Quadratic probe count in `EXTRA_FAST` (offsets 0, 1, 3, 6, 10, 15, 21, 28 — no primary clustering).
const EXTRA_PROBES: usize = 8;

/// KNONVOLATILE_CONTEXT_POINTERS, including the preceding sixteen floating register pointers.
#[derive(Default)]
#[repr(C)]
pub(super) struct Sources {
    floating: [u64; 16],
    integer: [u64; 16],
}

/// Before and after one RtlVirtualUnwind call, with the code's permanent registration if it has one.
pub(super) struct Observed<'a> {
    pub rip: u64,
    pub sp: u64,
    pub before: [u64; 8],
    pub after: &'a FrameWalk,
    pub sources: &'a Sources,
    pub base: u64,
    pub function: *mut Function,
    pub entry: *mut Entry,
    pub high: u64,
    pub epoch: i32,
}

/// Value snapshot of a secondary (`EXTRA_FAST`) recipe supporting both SP-relative and frame-register-relative unwinds.
#[derive(Clone, Copy)]
pub(super) struct ExtraSnapshot {
    pub epoch: i32,
    pub rip: u64,
    pub delta: i32,
    pub guard_delta: i32,
    pub offsets: [i32; 8],
    pub mask: u8,
    pub guard: u8,
    /// When `true`, `delta` and `offsets` are signed displacements from `REGISTERS[guard]` instead of `sp`.
    pub fp_rel: bool,
    pub entry: *mut Entry,
    pub code: [u8; 32],
}

impl Default for ExtraSnapshot {
    fn default() -> Self {
        Self {
            epoch: 0,
            rip: 0,
            delta: 0,
            guard_delta: 0,
            offsets: [0; 8],
            mask: 0,
            guard: 0xff,
            fp_rel: false,
            entry: ptr::null_mut(),
            code: [0; 32],
        }
    }
}

/// One seqlock-protected slot in the Rust-owned secondary cache (`EXTRA_FAST`).
struct ExtraSlot {
    seq: AtomicI32,
    memo: AtomicI64,
    data: UnsafeCell<ExtraSnapshot>,
}

// SAFETY: `data` is only mutated by the exclusive seqlock writer (odd `seq`) and verified by readers with `Acquire` loads.
unsafe impl Sync for ExtraSlot {}

impl ExtraSlot {
    const fn new() -> Self {
        Self {
            seq: AtomicI32::new(0),
            memo: AtomicI64::new(0),
            data: UnsafeCell::new(ExtraSnapshot {
                epoch: 0,
                rip: 0,
                delta: 0,
                guard_delta: 0,
                offsets: [0; 8],
                mask: 0,
                guard: 0xff,
                fp_rel: false,
                entry: ptr::null_mut(),
                code: [0; 32],
            }),
        }
    }
}

/// Rust-owned overflow + multi-variant + frame-register-relative recipe cache (zero C ABI impact).
static EXTRA_FAST: [ExtraSlot; EXTRA_SLOTS] = [const { ExtraSlot::new() }; EXTRA_SLOTS];

/// Quadratic probe index into `EXTRA_FAST`.
#[inline(always)]
fn extra_index(rip: u64, probe: usize) -> usize {
    let first = (rip.wrapping_mul(0x9e3779b97f4a7c15) >> 39) as usize;
    let step = (probe * (probe + 1)) >> 1;
    first.wrapping_add(step) & (EXTRA_SLOTS - 1)
}

/// Look up a matching recipe in `EXTRA_FAST` for `(rip, sp, context, epoch)`.
///
/// Matches either a frame-register-relative recipe (`fp_rel == true`, valid for any `sp`), an unguarded
/// overflow recipe (`guard == 0xff`), or a guarded recipe whose `guard_delta` matches `reg - sp`.
pub(super) fn find_extra(
    rip: u64,
    sp: u64,
    context: &FrameWalk,
    epoch: i32,
) -> Option<(ExtraSnapshot, *const AtomicI64)> {
    find_extra_with(rip, epoch, |guard| context.register(REGISTERS[guard]).wrapping_sub(sp) as i64)
}

/// Core `EXTRA_FAST` lookup parameterized by register-to-SP delta reader (testable without a full Win64 context).
fn find_extra_with(
    rip: u64,
    epoch: i32,
    guard_delta_of: impl Fn(usize) -> i64,
) -> Option<(ExtraSnapshot, *const AtomicI64)> {
    for probe in 0..EXTRA_PROBES {
        let slot = &EXTRA_FAST[extra_index(rip, probe)];
        let s1 = slot.seq.load(Ordering::Acquire);
        if s1 & 1 != 0 {
            continue;
        }
        // SAFETY: seqlock reader copies plain fields and re-checks `seq` before trusting any value.
        let snap = unsafe { ptr::read_volatile(slot.data.get()) };
        fence(Ordering::Acquire);
        if slot.seq.load(Ordering::Acquire) != s1 {
            continue;
        }
        if snap.rip != rip {
            if snap.rip == 0 {
                return None;
            }
            continue;
        }
        if snap.epoch != epoch {
            continue;
        }
        if !snap.fp_rel && snap.guard != 0xff {
            let g = snap.guard as usize;
            if g >= REGISTERS.len() || guard_delta_of(g) != i64::from(snap.guard_delta) {
                continue;
            }
        }
        return Some((snap, ptr::from_ref(&slot.memo)));
    }
    None
}

/// Publish `snap` into `EXTRA_FAST` using the seqlock protocol (returns `true` if stored).
fn publish_extra(snap: &ExtraSnapshot) -> bool {
    let mut target: Option<&ExtraSlot> = None;
    for probe in 0..EXTRA_PROBES {
        let slot = &EXTRA_FAST[extra_index(snap.rip, probe)];
        let s = slot.seq.load(Ordering::Acquire);
        if s & 1 != 0 {
            continue;
        }
        // SAFETY: seqlock snapshot read to choose an empty, stale-epoch, or matching slot.
        let cur = unsafe { ptr::read_volatile(slot.data.get()) };
        if slot.seq.load(Ordering::Acquire) != s {
            continue;
        }
        if cur.rip == 0 || cur.epoch != snap.epoch {
            target = Some(slot);
            break;
        }
        if cur.rip == snap.rip {
            if cur.fp_rel && snap.fp_rel && cur.code == snap.code {
                return false;
            }
            if !cur.fp_rel
                && !snap.fp_rel
                && cur.guard == snap.guard
                && (cur.guard == 0xff || cur.guard_delta == snap.guard_delta)
                && cur.code == snap.code
            {
                return false;
            }
            // Upgrade an existing non-fp_rel entry for the same rip to fp_rel in place when possible.
            if !cur.fp_rel && snap.fp_rel {
                target = Some(slot);
                break;
            }
        }
    }
    let Some(slot) = target else {
        return false;
    };
    let s = slot.seq.load(Ordering::Relaxed);
    if s & 1 != 0
        || slot.seq.compare_exchange(s, s.wrapping_add(1), Ordering::SeqCst, Ordering::SeqCst).is_err()
    {
        return false;
    }
    // SAFETY: we exclusively own the odd seqlock sequence for this slot.
    unsafe {
        (*slot.data.get()).rip = 0;
        ptr::write_volatile(slot.data.get(), *snap);
    }
    slot.memo.store(0, Ordering::Relaxed);
    slot.seq.store(s.wrapping_add(2), Ordering::Release);
    true
}

/// Unwind code slot width in 2-byte units for Win64 version-1 unwind codes (`0` = unsupported).
#[inline]
fn unwind_code_slots(code: &[u8]) -> usize {
    let Some(&op_info) = code.get(1) else {
        return 0;
    };
    match op_info & 15 {
        0 | 2 | 3 | 10 => 1,
        1 if (op_info >> 4) == 0 => 2,
        4 | 8 => 2,
        1 | 5 | 9 => 3,
        _ => 0,
    }
}

/// Check whether a version-1 unchained `UNWIND_INFO` establishes `FrameRegister` with no prior `PUSH_NONVOL`
/// or `PUSH_MACHFRAME` and `rip` is strictly past the prologue (guaranteeing `RtlVirtualUnwind` depends only
/// on the frame register, never on input `RSP` — even under `and rsp, -32` or `alloca`).
fn is_pure_frame_reg_bytes(func_begin: u32, func_end: u32, rva: u64, head: [u8; 4], codes: &[u8]) -> bool {
    let version = head[0] & 7;
    let flags = head[0] >> 3;
    let prolog = head[1];
    let frame_reg = head[3] & 15;
    // Version 1, unchained (bit 2 of flags is UNW_FLAG_CHAININFO), non-zero frame register (not RSP=4).
    if version != 1 || (flags & 4) != 0 || frame_reg == 0 || frame_reg == Register::Rsp.number() {
        return false;
    }
    if rva < u64::from(func_begin) || rva >= u64::from(func_end) {
        return false;
    }
    if rva - u64::from(func_begin) < u64::from(prolog) {
        return false;
    }
    let mut i = 0usize;
    while i < codes.len() {
        let slots = unwind_code_slots(&codes[i..]);
        let bytes = slots * 2;
        if bytes == 0 || i + bytes > codes.len() {
            return false;
        }
        let op = codes[i + 1] & 15;
        if op == 3 {
            // Reached UWOP_SET_FPREG before any op that reads input RSP: unwind is purely frame-register-relative.
            return true;
        }
        if op == 0 || op == 10 {
            // UWOP_PUSH_NONVOL or UWOP_PUSH_MACHFRAME executed after SET_FPREG would pop from input RSP.
            return false;
        }
        i += bytes;
    }
    false
}

/// Read `UNWIND_INFO` for `(base, function, rip)` and test `is_pure_frame_reg_bytes`.
fn is_pure_frame_reg(base: u64, function: *const Function, rip: u64) -> bool {
    if function.is_null() {
        return false;
    }
    // SAFETY: `function` is the live RUNTIME_FUNCTION just returned by `unwind_lookup`.
    let f = unsafe { *function };
    if f.data & 1 != 0 {
        return false;
    }
    let mut head = [0u8; 4];
    let info_addr = (base as usize).wrapping_add(f.data as usize) as *const u8;
    if !mem::read_bytes(info_addr, &mut head) {
        return false;
    }
    let code_bytes = 2 * usize::from(head[2]);
    let mut codes = [0u8; 2 * 256];
    if code_bytes > codes.len() || !mem::read_bytes(info_addr.wrapping_add(4), &mut codes[..code_bytes]) {
        return false;
    }
    is_pure_frame_reg_bytes(f.begin, f.end, rip.wrapping_sub(base), head, &codes[..code_bytes])
}

/// A permanent system, CRT, or core Lua DLL whose base/span stay mapped for the lifetime of the process.
struct PinnedModule {
    name: &'static [u16],
    base: AtomicU64,
    span: AtomicU64,
}

impl PinnedModule {
    const fn new(name: &'static [u16]) -> Self {
        Self { name, base: AtomicU64::new(0), span: AtomicU64::new(0) }
    }
}

const NTDLL_W: &[u16] = &[
    b'n' as u16,
    b't' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const KERNEL32_W: &[u16] = &[
    b'k' as u16,
    b'e' as u16,
    b'r' as u16,
    b'n' as u16,
    b'e' as u16,
    b'l' as u16,
    b'3' as u16,
    b'2' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const KERNELBASE_W: &[u16] = &[
    b'k' as u16,
    b'e' as u16,
    b'r' as u16,
    b'n' as u16,
    b'e' as u16,
    b'l' as u16,
    b'b' as u16,
    b'a' as u16,
    b's' as u16,
    b'e' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const LUA51_W: &[u16] = &[
    b'l' as u16,
    b'u' as u16,
    b'a' as u16,
    b'5' as u16,
    b'1' as u16,
    b'_' as u16,
    b'6' as u16,
    b'4' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const UCRTBASE_W: &[u16] = &[
    b'u' as u16,
    b'c' as u16,
    b'r' as u16,
    b't' as u16,
    b'b' as u16,
    b'a' as u16,
    b's' as u16,
    b'e' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const MSVCP140_W: &[u16] = &[
    b'm' as u16,
    b's' as u16,
    b'v' as u16,
    b'c' as u16,
    b'p' as u16,
    b'1' as u16,
    b'4' as u16,
    b'0' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const VCRUNTIME140_W: &[u16] = &[
    b'v' as u16,
    b'c' as u16,
    b'r' as u16,
    b'u' as u16,
    b'n' as u16,
    b't' as u16,
    b'i' as u16,
    b'm' as u16,
    b'e' as u16,
    b'1' as u16,
    b'4' as u16,
    b'0' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const VCRUNTIME140_1_W: &[u16] = &[
    b'v' as u16,
    b'c' as u16,
    b'r' as u16,
    b'u' as u16,
    b'n' as u16,
    b't' as u16,
    b'i' as u16,
    b'm' as u16,
    b'e' as u16,
    b'1' as u16,
    b'4' as u16,
    b'0' as u16,
    b'_' as u16,
    b'1' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const MSVCRT_W: &[u16] = &[
    b'm' as u16,
    b's' as u16,
    b'v' as u16,
    b'c' as u16,
    b'r' as u16,
    b't' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const USER32_W: &[u16] = &[
    b'u' as u16,
    b's' as u16,
    b'e' as u16,
    b'r' as u16,
    b'3' as u16,
    b'2' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const WIN32U_W: &[u16] = &[
    b'w' as u16,
    b'i' as u16,
    b'n' as u16,
    b'3' as u16,
    b'2' as u16,
    b'u' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const GDI32_W: &[u16] = &[
    b'g' as u16,
    b'd' as u16,
    b'i' as u16,
    b'3' as u16,
    b'2' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];
const SECHOST_W: &[u16] = &[
    b's' as u16,
    b'e' as u16,
    b'c' as u16,
    b'h' as u16,
    b'o' as u16,
    b's' as u16,
    b't' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];

/// Whitelisted never-unloaded system, CRT, and core Lua DLLs cached once on miss.
static PINNED: [PinnedModule; 13] = [
    PinnedModule::new(NTDLL_W),
    PinnedModule::new(KERNEL32_W),
    PinnedModule::new(KERNELBASE_W),
    PinnedModule::new(LUA51_W),
    PinnedModule::new(UCRTBASE_W),
    PinnedModule::new(MSVCP140_W),
    PinnedModule::new(VCRUNTIME140_W),
    PinnedModule::new(VCRUNTIME140_1_W),
    PinnedModule::new(MSVCRT_W),
    PinnedModule::new(USER32_W),
    PinnedModule::new(WIN32U_W),
    PinnedModule::new(GDI32_W),
    PinnedModule::new(SECHOST_W),
];

/// Negative cache of non-whitelisted module bases so misses avoid repeated GetModuleHandleW lookups.
static NON_PINNED: [AtomicU64; 32] = [const { AtomicU64::new(0) }; 32];
static NON_PINNED_NEXT: AtomicU32 = AtomicU32::new(0);

/// Check whether `(base, end)` lies inside one of the whitelisted permanent system/CRT/Lua DLLs.
fn pinned_contains(base: u64, end: u64) -> bool {
    let mut unresolved = false;
    for module in &PINNED {
        let b = module.base.load(Ordering::Acquire);
        if b == 0 {
            unresolved = true;
        } else if b == base {
            return end <= module.span.load(Ordering::Relaxed);
        }
    }
    if !unresolved {
        return false;
    }
    for slot in &NON_PINNED {
        if slot.load(Ordering::Relaxed) == base {
            return false;
        }
    }
    for module in &PINNED {
        if module.base.load(Ordering::Acquire) != 0 {
            continue;
        }
        if let Some(handle) = os::module_handle(module.name)
            && let Some(span) = directory::image_size(handle.as_c())
        {
            let b = handle.value() as u64;
            module.span.store(span, Ordering::Relaxed);
            module.base.store(b, Ordering::Release);
            if b == base {
                return end <= span;
            }
        }
    }
    let idx = (NON_PINNED_NEXT.fetch_add(1, Ordering::Relaxed) as usize) & (NON_PINNED.len() - 1);
    NON_PINNED[idx].store(base, Ordering::Relaxed);
    false
}

impl Observed<'_> {
    /// A stub must stay on one page. Otherwise the bytes must belong to the active image, this module,
    /// or a whitelisted permanent system/CRT/Lua DLL.
    fn permanent(&self, state: &Runtime) -> bool {
        if state.own_state.load(Ordering::Relaxed) == 0 {
            directory::prepare_own(state);
        }
        if !self.entry.is_null() {
            return (self.rip & 0xfff) <= 4096 - 32;
        }
        let end = self.rip.wrapping_sub(self.base).wrapping_add(32);
        // SAFETY: only read the permanent base and span after the corresponding cache is ready.
        unsafe {
            if state.image_state.load(Ordering::Acquire) == 1 && self.base == state.image_base.read() {
                return end <= state.image_span.read();
            }
            if state.own_state.load(Ordering::Acquire) == 1 && self.base == state.own_base.read() {
                return end <= state.own_span.read();
            }
        }
        pinned_contains(self.base, end)
    }

    /// If a frame register participates, the distance to the original Rsp must fit the signed guard.
    fn guard(&self) -> Option<(u8, i32)> {
        // SAFETY: this is the function record just used by the guarded Windows walk.
        let reg = unsafe { x4uw_unwind_fast_frame_register(self.base, self.function) };
        if reg < 0 || reg == i32::from(Register::Rsp.number()) {
            return None;
        }
        if reg == 0 {
            return Some((0xff, 0));
        }
        let i = usize::try_from(x4uw_unwind_fast_index(reg as u32)).ok()?;
        let delta = self.before[i].wrapping_sub(self.sp) as i64;
        Some((i as u8, i32::try_from(delta).ok()?))
    }

    /// Keep only restorations from known stack words. A changed register without a source refuses the frame.
    fn restored(&self, scope: &Scope, recipe: &mut Recipe) -> Option<()> {
        for (reg, &at) in self.sources.integer.iter().enumerate() {
            let index = usize::try_from(x4uw_unwind_fast_index(reg as u32)).ok();
            if at == 0 {
                if let Some(i) = index
                    && self.after.register(REGISTERS[i]) != self.before[i]
                {
                    return None;
                }
                continue;
            }
            let i = index?;
            if at < self.sp || at.wrapping_add(8) > self.high {
                return None;
            }
            let offset = i32::try_from(at - self.sp).ok()?;
            if scope.read::<u64>(Address::new(at as usize)) != self.after.register(REGISTERS[i]) {
                return None;
            }
            recipe.mask |= 1 << i;
            recipe.offsets[i] = offset;
        }
        Some(())
    }

    /// The return word and every reported source must reproduce the Windows result before reading code.
    fn recipe(&self, scope: &Scope) -> Option<Recipe> {
        let (guard, guard_delta) = self.guard()?;
        let next = self.after.rsp();
        if next < self.sp.wrapping_add(8) {
            return None;
        }
        let delta = i32::try_from(next.wrapping_sub(self.sp)).ok()?;
        if next > self.high
            || scope.read::<u64>(Address::new(next.wrapping_sub(8) as usize)) != self.after.rip()
        {
            return None;
        }
        let mut recipe = Recipe {
            epoch: self.epoch,
            rip: self.rip,
            delta,
            guard_delta,
            guard,
            entry: self.entry,
            ..Recipe::default()
        };
        self.restored(scope, &mut recipe)?;
        scope.copy(&mut recipe.code, Address::new(self.rip as usize));
        Some(recipe)
    }

    /// Build a secondary `EXTRA_FAST` snapshot, upgrading pure `UWOP_SET_FPREG` frames to frame-register-relative mode.
    fn extra_snapshot(&self, recipe: &Recipe) -> ExtraSnapshot {
        if recipe.guard != 0xff && is_pure_frame_reg(self.base, self.function, self.rip) {
            let g = recipe.guard as usize;
            let base_reg = self.before[g];
            let next = self.after.rsp();
            if base_reg >= self.sp
                && base_reg < self.high
                && let Ok(fp_delta) = i32::try_from(next.wrapping_sub(base_reg) as i64)
            {
                let mut offsets = [0i32; 8];
                let mut ok = true;
                let mut bits = recipe.mask;
                while bits != 0 {
                    let i = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let at = self.sp.wrapping_add(recipe.offsets[i] as u64);
                    match i32::try_from(at.wrapping_sub(base_reg) as i64) {
                        Ok(off) => offsets[i] = off,
                        Err(_) => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    return ExtraSnapshot {
                        epoch: recipe.epoch,
                        rip: recipe.rip,
                        delta: fp_delta,
                        guard_delta: 0,
                        offsets,
                        mask: recipe.mask,
                        guard: recipe.guard,
                        fp_rel: true,
                        entry: recipe.entry,
                        code: recipe.code,
                    };
                }
            }
        }
        ExtraSnapshot {
            epoch: recipe.epoch,
            rip: recipe.rip,
            delta: recipe.delta,
            guard_delta: recipe.guard_delta,
            offsets: recipe.offsets,
            mask: recipe.mask,
            guard: recipe.guard,
            fp_rel: false,
            entry: recipe.entry,
            code: recipe.code,
        }
    }

    /// Publish into the primary C cache; on 4-probe overflow or dynamic `guard_delta`, publish into `EXTRA_FAST`.
    pub(super) fn learn(&self, state: &Runtime, scope: &Scope) {
        if !self.permanent(state) {
            return;
        }
        let Some(recipe) = self.recipe(scope) else {
            return;
        };
        if let Some(slot) = candidate(&recipe) {
            if publish(slot, &recipe) {
                increment(state.learned);
            }
            return;
        }
        // Primary 4-probe bucket was full OR `rip` already existed in primary with another `guard_delta`.
        let extra = self.extra_snapshot(&recipe);
        if publish_extra(&extra) {
            increment(state.learned);
        }
    }
}

/// Skip odd slots. A matching live code sequence already learned at another frame distance wins in primary.
fn candidate(recipe: &Recipe) -> Option<*mut Recipe> {
    for probe in 0..4 {
        let slot = x4uw_unwind_fast_slot(recipe.rip, probe);
        // SAFETY: the engine returns one permanent slot per probe. Take snapshots, never borrow the slot.
        unsafe {
            let seq = AtomicI32::from_ptr(&raw mut (*slot).seq);
            if seq.load(Ordering::Acquire) & 1 != 0 {
                continue;
            }
            let rip = (&raw const (*slot).rip).read_volatile();
            if rip == recipe.rip {
                if (&raw const (*slot).epoch).read_volatile() == recipe.epoch
                    && (&raw const (*slot).code).read_volatile() == recipe.code
                {
                    return None;
                }
                return Some(slot);
            }
            if rip == 0 || (&raw const (*slot).epoch).read_volatile() != recipe.epoch {
                return Some(slot);
            }
        }
    }
    None
}

/// Claim the exact sequence, clear Rip, fill the recipe and publish Rip just before the next even sequence.
fn publish(slot: *mut Recipe, recipe: &Recipe) -> bool {
    // SAFETY: the sequence word is interlocked. Only the successful claimant writes the record's fields.
    unsafe {
        let seq = AtomicI32::from_ptr(&raw mut (*slot).seq);
        let s = seq.load(Ordering::Relaxed);
        if s & 1 != 0
            || seq.compare_exchange(s, s.wrapping_add(1), Ordering::SeqCst, Ordering::SeqCst).is_err()
        {
            return false;
        }
        (&raw mut (*slot).rip).write_volatile(0);
        (*slot).epoch = recipe.epoch;
        (*slot).delta = recipe.delta;
        (*slot).guard_delta = recipe.guard_delta;
        (*slot).offsets = recipe.offsets;
        (*slot).mask = recipe.mask;
        (*slot).guard = recipe.guard;
        (*slot).entry = recipe.entry;
        AtomicI64::from_ptr(&raw mut (*slot).memo).store(0, Ordering::Relaxed);
        (*slot).code = recipe.code;
        (&raw mut (*slot).rip).write_volatile(recipe.rip);
        seq.swap(s.wrapping_add(2), Ordering::SeqCst);
    }
    true
}

#[cfg(any(test, debug_assertions))]
/// Run self-tests for `is_pure_frame_reg_bytes` and `EXTRA_FAST` (compiled out of release builds;
/// avoids calling C's `x4c_read` which is stubbed out in Rust-only `cstubs` unit tests).
pub(super) fn self_test() {
    // Version 1, prolog 12, count 3 codes, frame reg = RBP (5):
    //   code 0: ALLOC_SMALL (op=2) at offset 12
    //   code 1: SET_FPREG (op=3) at offset 4
    //   code 2: PUSH_NONVOL RBP (op=0, info=5) at offset 1
    let head = [1u8, 12, 3, 5];
    let clean_codes = [12, 0x32, 4, 0x03, 1, 0x50];
    assert!(is_pure_frame_reg_bytes(0x1000, 0x1100, 0x1020, head, &clean_codes));
    assert!(!is_pure_frame_reg_bytes(0x1000, 0x1100, 0x1008, head, &clean_codes));
    assert!(!is_pure_frame_reg_bytes(0x1000, 0x1100, 0x1020, [1 | 0x20, 12, 3, 5], &clean_codes));
    assert!(!is_pure_frame_reg_bytes(0x1000, 0x1100, 0x1020, [2, 12, 3, 5], &clean_codes));
    let bad_codes = [12, 0x30, 4, 0x03, 1, 0x50];
    assert!(!is_pure_frame_reg_bytes(0x1000, 0x1100, 0x1020, head, &bad_codes));

    // Frame-register-relative recipe matches arbitrary RBP-RSP deltas (`and rsp, -32` / `alloca`).
    let rip_fp = 0x7ff7_1234_0010u64;
    let snap_fp = ExtraSnapshot {
        epoch: 7,
        rip: rip_fp,
        delta: 16,
        guard_delta: 0,
        offsets: [0; 8],
        mask: 0,
        guard: 1,
        fp_rel: true,
        entry: ptr::null_mut(),
        code: [0x90; 32],
    };
    assert!(publish_extra(&snap_fp));
    assert!(find_extra_with(rip_fp, 7, |_| 0x40).is_some());
    assert!(find_extra_with(rip_fp, 7, |_| 0x50).is_some());
    assert!(find_extra_with(rip_fp, 7, |_| 0x1230).is_some());
    assert!(find_extra_with(rip_fp, 8, |_| 0x40).is_none());

    // Multi-guard_delta coexistence for the same RIP (version 2 / chained fallback).
    let rip_v2 = 0x7ff7_1234_0080u64;
    let v1 = ExtraSnapshot {
        epoch: 7,
        rip: rip_v2,
        delta: 0x30,
        guard_delta: 0x20,
        offsets: [0; 8],
        mask: 0,
        guard: 1,
        fp_rel: false,
        entry: ptr::null_mut(),
        code: [0xcc; 32],
    };
    let v2 = ExtraSnapshot { delta: 0x40, guard_delta: 0x30, ..v1 };
    assert!(publish_extra(&v1));
    assert!(publish_extra(&v2));
    assert_eq!(find_extra_with(rip_v2, 7, |_| 0x20).expect("v1").0.delta, 0x30);
    assert_eq!(find_extra_with(rip_v2, 7, |_| 0x30).expect("v2").0.delta, 0x40);
    assert!(find_extra_with(rip_v2, 7, |_| 0x50).is_none());

    // Bulk insertion of 256 distinct overflow PCs succeeds with 100% hit rate in EXTRA_FAST.
    for k in 0u64..256 {
        let rip = 0x7ff7_9000_0000u64 + k * 0x10;
        let snap = ExtraSnapshot {
            epoch: 7,
            rip,
            delta: 0x28 + (k as i32) * 8,
            guard_delta: 0,
            offsets: [0; 8],
            mask: 0,
            guard: 0xff,
            fp_rel: false,
            entry: ptr::null_mut(),
            code: [k as u8; 32],
        };
        assert!(publish_extra(&snap), "EXTRA_FAST insert failed at k={k}");
    }
    for k in 0u64..256 {
        let rip = 0x7ff7_9000_0000u64 + k * 0x10;
        let (found, _) = find_extra_with(rip, 7, |_| 0).expect("EXTRA_FAST lookup");
        assert_eq!(found.delta, 0x28 + (k as i32) * 8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_fast_and_pinned_self_test() {
        self_test();
    }
}
