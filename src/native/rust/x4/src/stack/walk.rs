//! One guarded walk from a saved context. A fault preserves the frame and hit counts already reached.
use core::ptr;
use core::sync::atomic::{AtomicI32, AtomicI64, AtomicPtr, Ordering, fence};

use crate::data::teb::proposed::{STACK_BASE, STACK_LIMIT};
use crate::guard::{self, Filter, FrameWalk, Scope};
use crate::{Address, Ptr, Register, os, tls};

use super::learn::{self, ExtraSnapshot, Observed, REGISTERS, Sources};
use super::runtime::{
    Entry, Recipe, Runtime, increment, x4uw_unwind_entry_of, x4uw_unwind_fast_find,
    x4uw_unwind_fast_slot, x4uw_unwind_lookup, x4uw_unwind_return_plausible,
};

pub(super) const DEPTH: u32 = 128;
/// Primary C table slot count (matches `UNWIND_FAST_SLOTS` in `x4/unwind/c_shared.h`).
const PRIMARY_SLOTS: usize = 8192;
/// Primary C table probe count (matches `UNWIND_FAST_PROBES` in `x4/unwind/b5.h`).
const PRIMARY_PROBES: usize = 4;

/// Cached pointer to `&unwind_fast[0]` so hot frame hits bypass all cross-crate/C FFI calls.
static FAST_TABLE: AtomicPtr<Recipe> = AtomicPtr::new(ptr::null_mut());

/// Only these three values escape a fault. Keep the writes visible across the SEH scope.
#[derive(Default)]
struct Progress {
    frames: u16,
    hits: i32,
    misses: i32,
}

/// Advance a local count before the next instruction that may fault.
fn advance<T: Copy>(count: &mut T, next: T) {
    // SAFETY: a live local word shared with the code after the exception handler.
    unsafe { ptr::write_volatile(count, next) };
}

/// A walk uses one epoch, even if a stub is added while it is traversing the stack.
struct Walk<'a> {
    state: &'a Runtime,
    low: u64,
    high: u64,
    epoch: i32,
    fast: bool,
    quiet: bool,
}

/// Resolve and cache `&unwind_fast[0]` once (`slot(0, 0)` always addresses index 0).
#[inline]
fn fast_table() -> *mut Recipe {
    let cached = FAST_TABLE.load(Ordering::Relaxed);
    if !cached.is_null() {
        return cached;
    }
    let base = x4uw_unwind_fast_slot(0, 0);
    if !base.is_null() {
        FAST_TABLE.store(base, Ordering::Relaxed);
    }
    base
}

/// Zero-FFI inline seqlock lookup in C's `unwind_fast[8192]` (falls back to FFI only if uninitialized).
#[inline]
fn find_primary(rip: u64, epoch: i32) -> Option<(Recipe, *mut Recipe)> {
    let table = fast_table();
    if table.is_null() {
        let mut recipe = Recipe::default();
        let mut slot = ptr::null_mut();
        // SAFETY: fallback to the engine's exported finder when table base is unavailable.
        let found = unsafe { x4uw_unwind_fast_find(rip, epoch, &mut recipe, &mut slot) };
        return (found != 0).then_some((recipe, slot));
    }
    let first = (rip.wrapping_mul(0x9e3779b97f4a7c15) >> 40) as usize;
    for probe in 0..PRIMARY_PROBES {
        // SAFETY: `table` points to the permanent `unwind_fast[8192]` array; index is masked to `0..8192`.
        let candidate = unsafe { table.add(first.wrapping_add(probe) & (PRIMARY_SLOTS - 1)) };
        // SAFETY: `seq` and `rip` are permanent fields of `Recipe` (layout asserted in `runtime.rs`).
        unsafe {
            let seq_atom = AtomicI32::from_ptr(&raw mut (*candidate).seq);
            let s1 = seq_atom.load(Ordering::Acquire);
            if s1 & 1 != 0 {
                continue;
            }
            let cand_rip = (&raw const (*candidate).rip).read_volatile();
            if cand_rip != rip {
                if cand_rip == 0 {
                    return None;
                }
                continue;
            }
            let recipe = ptr::read_volatile(candidate);
            fence(Ordering::Acquire);
            if seq_atom.load(Ordering::Acquire) != s1 || recipe.rip != rip || recipe.epoch != epoch {
                continue;
            }
            return Some((recipe, candidate));
        }
    }
    None
}

/// Apply an SP-relative recipe (`Recipe` or `ExtraSnapshot` with `fp_rel == false`).
#[inline]
#[allow(clippy::too_many_arguments)]
fn apply_sp_relative(
    scope: &Scope,
    context: &mut FrameWalk,
    walk: &Walk<'_>,
    sp: u64,
    rip: u64,
    delta: i32,
    mask: u8,
    offsets: &[i32; 8],
    expected_code: &[u8; 32],
) -> bool {
    let next = sp.wrapping_add(delta as u64);
    if sp < walk.low || next > walk.high {
        return false;
    }
    let mut code = [0; 32];
    scope.copy(&mut code, Address::new(rip as usize));
    if &code != expected_code {
        return false;
    }
    let mut bits = mask;
    while bits != 0 {
        let i = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        if sp.wrapping_add(offsets[i] as u64).wrapping_add(8) > walk.high {
            return false;
        }
    }
    let mut bits = mask;
    while bits != 0 {
        let i = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        let at = sp.wrapping_add(offsets[i] as u64);
        context.set_register(REGISTERS[i], scope.read(Address::new(at as usize)));
    }
    context.set_register(Register::Rsp, next);
    context.set_rip(scope.read(Address::new(next.wrapping_sub(8) as usize)));
    true
}

/// Apply a frame-register-relative recipe (`ExtraSnapshot` with `fp_rel == true`).
#[inline]
fn apply_fp_relative(
    scope: &Scope,
    context: &mut FrameWalk,
    walk: &Walk<'_>,
    sp: u64,
    rip: u64,
    snap: &ExtraSnapshot,
) -> bool {
    let Some(&reg) = REGISTERS.get(snap.guard as usize) else {
        return false;
    };
    let base_reg = context.register(reg);
    if sp < walk.low || base_reg < sp || base_reg >= walk.high {
        return false;
    }
    let next = base_reg.wrapping_add_signed(i64::from(snap.delta));
    if next < sp.wrapping_add(8) || next > walk.high {
        return false;
    }
    let mut code = [0; 32];
    scope.copy(&mut code, Address::new(rip as usize));
    if code != snap.code {
        return false;
    }
    let mut bits = snap.mask;
    while bits != 0 {
        let i = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        let at = base_reg.wrapping_add_signed(i64::from(snap.offsets[i]));
        if at < walk.low || at.wrapping_add(8) > walk.high {
            return false;
        }
    }
    let mut bits = snap.mask;
    while bits != 0 {
        let i = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        let at = base_reg.wrapping_add_signed(i64::from(snap.offsets[i]));
        context.set_register(REGISTERS[i], scope.read(Address::new(at as usize)));
    }
    context.set_register(Register::Rsp, next);
    context.set_rip(scope.read(Address::new(next.wrapping_sub(8) as usize)));
    true
}

/// A cache hit must pass every range check before changing the first register.
/// Checks primary C `unwind_fast[8192]` first (zero FFI), then Rust's `EXTRA_FAST` on miss or `guard_delta` mismatch.
fn cached(scope: &Scope, context: &mut FrameWalk, walk: &Walk<'_>) -> Option<(*mut Entry, *const AtomicI64)> {
    let sp = context.rsp();
    let rip = context.rip();
    if let Some((recipe, slot)) = find_primary(rip, walk.epoch) {
        let guard_ok = recipe.guard == 0xff
            || REGISTERS
                .get(recipe.guard as usize)
                .is_some_and(|&reg| context.register(reg).wrapping_sub(sp) as i64 == i64::from(recipe.guard_delta));
        if guard_ok {
            if apply_sp_relative(
                scope,
                context,
                walk,
                sp,
                rip,
                recipe.delta,
                recipe.mask,
                &recipe.offsets,
                &recipe.code,
            ) {
                // SAFETY: `slot` is a permanent entry in `unwind_fast`; `memo` is an aligned 64-bit atomic word.
                let memo = unsafe { AtomicI64::from_ptr(&raw mut (*slot).memo) as *const AtomicI64 };
                return Some((recipe.entry, memo));
            }
            return None;
        }
        // `guard_delta` differed (e.g. `and rsp, -32` / `alloca`): fall through to `EXTRA_FAST`.
    }
    let (extra, memo) = learn::find_extra(rip, sp, context, walk.epoch)?;
    let applied = if extra.fp_rel {
        apply_fp_relative(scope, context, walk, sp, rip, &extra)
    } else {
        apply_sp_relative(
            scope,
            context,
            walk,
            sp,
            rip,
            extra.delta,
            extra.mask,
            &extra.offsets,
            &extra.code,
        )
    };
    applied.then_some((extra.entry, memo))
}

/// The full walk always checks the return. A cached crossing reuses only the last matching address.
fn plausible(entry: *mut Entry, rip: u64, memo_ptr: *const AtomicI64) -> bool {
    // SAFETY: entry and the optional cache memo word come from permanent tables.
    unsafe {
        if memo_ptr.is_null() {
            return x4uw_unwind_return_plausible(entry, rip) != 0;
        }
        let memo = &*memo_ptr;
        let last = memo.load(Ordering::Relaxed);
        if (last >> 1) as u64 == rip && last != 0 {
            return last & 1 != 0;
        }
        let ok = x4uw_unwind_return_plausible(entry, rip) != 0;
        memo.swap(((rip << 1) | u64::from(ok)) as i64, Ordering::SeqCst);
        ok
    }
}

impl Walk<'_> {
    /// Account for the crossing before the common return-address and stack bounds checks.
    fn crossed(&self, entry: *mut Entry, rip: u64, memo: *const AtomicI64) {
        if self.quiet || entry.is_null() {
            return;
        }
        // SAFETY: only permanent records have a non-null entry. Both counters are interlocked.
        unsafe { increment(&(*entry).crossed) };
        if rip != 0 && !plausible(entry, rip, memo) {
            // SAFETY: as above, no borrow was held during the plausibility check.
            unsafe { increment(&(*entry).odd) };
        }
    }

    /// Return addresses must advance the frame strictly and stay below StackBase.
    fn valid(&self, context: &FrameWalk, sp: u64) -> bool {
        context.rip() != 0 && context.rsp() > sp && context.rsp() >= self.low && context.rsp() < self.high
    }

    /// Use a matching cached recipe or ask Windows. Missing tables terminate the walk.
    fn step(&self, scope: &Scope, context: &mut FrameWalk, progress: &mut Progress) -> bool {
        let sp = context.rsp();
        let rip = context.rip();
        if self.fast
            && let Some((entry, memo)) = cached(scope, context, self)
        {
            progress.hits = progress.hits.wrapping_add(1);
            self.crossed(entry, context.rip(), memo);
            return self.valid(context, sp);
        }
        let mut base = 0;
        // SAFETY: the lookup receives the original Rip and a live base output word.
        let function = unsafe { x4uw_unwind_lookup(rip, &mut base) };
        if function.is_null() {
            return false;
        }
        let mut data = ptr::null_mut();
        let mut establisher = 0;
        let mut sources = Sources::default();
        let before = REGISTERS.map(|reg| context.register(reg));
        // SAFETY: the Windows lookup supplied this entry. The aligned context and all outputs are local,
        // and the entire operation is within the walk's exception scope.
        unsafe {
            os::RtlVirtualUnwind(
                0,
                base,
                rip,
                function.cast(),
                context.context_mut(),
                &mut data,
                &mut establisher,
                (&raw mut sources).cast(),
            );
        }
        progress.misses = progress.misses.wrapping_add(1);
        let entry = x4uw_unwind_entry_of(function);
        self.crossed(entry, context.rip(), ptr::null());
        let valid = self.valid(context, sp);
        // Also learn clean terminal frames (e.g. `ntdll!RtlUserThreadStart` where `after.rip() == 0` or `after.rsp() == high`)
        // so subsequent walks terminate from the fast recipe cache instead of hitting `RtlLookupFunctionEntry` every capture.
        let learnable_stop = context.rsp() >= sp.wrapping_add(8)
            && context.rsp() <= self.high
            && (context.rip() == 0 || context.rsp() == self.high);
        if self.fast && sp >= self.low && (valid || learnable_stop) {
            Observed {
                rip,
                sp,
                before,
                after: context,
                sources: &sources,
                base,
                function,
                entry,
                high: self.high,
                epoch: self.epoch,
            }
            .learn(self.state, scope);
        }
        valid
    }
}

/// Sample the thread bounds before entering the guard. A quiet comparison has no visible counters.
/// Returns `(frames, hits, misses)` so the caller records hit/miss totals in its chosen counter sink.
pub(super) fn walk(
    state: &Runtime,
    context: &mut FrameWalk,
    skip: u32,
    capacity: u32,
    frames: *mut Ptr,
    fast: bool,
    quiet: bool,
) -> (u16, i32, i32) {
    let teb = tls::teb();
    let walk = Walk {
        state,
        low: teb.offset(STACK_LIMIT as usize).load_plain(),
        high: teb.offset(STACK_BASE).load_plain(),
        epoch: state.epoch.load(Ordering::Relaxed),
        fast,
        quiet,
    };
    let mut progress = Progress::default();
    let result = guard::catch_scope(Filter::Any, |scope| {
        for frame in 0..DEPTH.wrapping_add(skip) {
            if u32::from(progress.frames) >= capacity || !walk.step(scope, context, &mut progress) {
                break;
            }
            if frame >= skip {
                let i = progress.frames;
                advance(&mut progress.frames, i.wrapping_add(1));
                // SAFETY: the caller supplies capacity pointer slots. A fault ends this guarded walk.
                unsafe { frames.wrapping_add(i as usize).write(context.rip() as Ptr) };
            }
        }
    });
    if result.is_err() && !quiet {
        increment(state.faults);
    }
    let (hits, misses) = if fast && !quiet { (progress.hits, progress.misses) } else { (0, 0) };
    (progress.frames, hits, misses)
}

/// Debug-only verification that unwinding the real live Windows thread stack terminates at a learnable
/// terminal frame (`after.rip() == 0 && after.rsp() >= sp + 8 && after.rsp() <= high && *(next-8) == 0`).
#[cfg(all(windows, debug_assertions))]
pub(super) fn verify_live_terminal_frame() {
    let mut context = FrameWalk::here();
    let teb = tls::teb();
    let low: u64 = teb.offset(STACK_LIMIT as usize).load_plain();
    let high: u64 = teb.offset(STACK_BASE).load_plain();
    let mut saw_terminal = false;
    let mut frames = 0u32;
    for _ in 0..DEPTH {
        let sp = context.rsp();
        let rip = context.rip();
        let mut base = 0u64;
        // SAFETY: standard Windows lookup for our own live thread stack.
        let func = unsafe { os::RtlLookupFunctionEntry(rip, &mut base, ptr::null_mut()) };
        if func.is_null() {
            break;
        }
        let mut data = ptr::null_mut();
        let mut establisher = 0u64;
        let mut sources = Sources::default();
        // SAFETY: unwinding our own live thread context.
        unsafe {
            os::RtlVirtualUnwind(
                0,
                base,
                rip,
                func,
                context.context_mut(),
                &mut data,
                &mut establisher,
                (&raw mut sources).cast(),
            );
        }
        frames += 1;
        let next = context.rsp();
        if context.rip() == 0 {
            assert!(next >= sp.wrapping_add(8), "terminal next {next:#x} < sp+8 {sp:#x}");
            assert!(next <= high, "terminal next {next:#x} > high {high:#x}");
            let saved_ret = Address::new(next.wrapping_sub(8) as usize).load_plain::<u64>();
            assert_eq!(saved_ret, 0, "terminal return slot should hold 0");
            saw_terminal = true;
            break;
        }
        if next <= sp || next < low || next >= high {
            break;
        }
    }
    assert!(frames >= 3, "expected at least 3 frames, got {frames}");
    assert!(saw_terminal, "live Windows thread walk should reach a learnable rip==0 terminal frame");
}
