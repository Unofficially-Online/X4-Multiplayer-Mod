//! One guarded walk from a saved context. A fault preserves the frame and hit counts already reached.
use core::ptr;
use core::sync::atomic::{AtomicI64, Ordering};

use crate::data::teb::proposed::{STACK_BASE, STACK_LIMIT};
use crate::guard::{self, Filter, FrameWalk, Scope};
use crate::{Address, Ptr, Register, os, tls};

use super::learn::{Observed, REGISTERS, Sources};
use super::runtime::{
    Entry, Recipe, Runtime, increment, x4uw_unwind_entry_of, x4uw_unwind_fast_find, x4uw_unwind_lookup,
    x4uw_unwind_return_plausible,
};

pub(super) const DEPTH: u32 = 128;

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

/// A cache hit must pass every range check before changing the first register.
fn cached(scope: &Scope, context: &mut FrameWalk, walk: &Walk<'_>) -> Option<(*mut Entry, *mut Recipe)> {
    let sp = context.rsp();
    let rip = context.rip();
    let mut recipe = Recipe::default();
    let mut slot = ptr::null_mut();
    // SAFETY: the engine copies a validated snapshot into our record and gives its permanent slot on success.
    if unsafe { x4uw_unwind_fast_find(rip, walk.epoch, &mut recipe, &mut slot) } == 0 {
        return None;
    }
    if recipe.guard != 0xff {
        let register = REGISTERS.get(recipe.guard as usize).copied().unwrap_or(Register::R15);
        if context.register(register).wrapping_sub(sp) as i64 != i64::from(recipe.guard_delta) {
            return None;
        }
    }
    let next = sp.wrapping_add(recipe.delta as u64);
    if sp < walk.low || next > walk.high {
        return None;
    }
    let mut code = [0; 32];
    scope.copy(&mut code, Address::new(rip as usize));
    if code != recipe.code {
        return None;
    }
    let mut bits = recipe.mask;
    while bits != 0 {
        let i = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        if sp.wrapping_add(recipe.offsets[i] as u64).wrapping_add(8) > walk.high {
            return None;
        }
    }
    let mut bits = recipe.mask;
    while bits != 0 {
        let i = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        let at = sp.wrapping_add(recipe.offsets[i] as u64);
        context.set_register(REGISTERS[i], scope.read(Address::new(at as usize)));
    }
    context.set_register(Register::Rsp, next);
    context.set_rip(scope.read(Address::new(next.wrapping_sub(8) as usize)));
    Some((recipe.entry, slot))
}

/// The full walk always checks the return. A cached crossing reuses only the last matching address.
fn plausible(entry: *mut Entry, rip: u64, slot: *mut Recipe) -> bool {
    // SAFETY: entry and the optional cache slot come from permanent tables. Only memo is changed here.
    unsafe {
        if slot.is_null() {
            return x4uw_unwind_return_plausible(entry, rip) != 0;
        }
        let memo = AtomicI64::from_ptr(&raw mut (*slot).memo);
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
    fn crossed(&self, entry: *mut Entry, rip: u64, slot: *mut Recipe) {
        if self.quiet || entry.is_null() {
            return;
        }
        // SAFETY: only permanent records have a non-null entry. Both counters are interlocked.
        unsafe { increment(&(*entry).crossed) };
        if rip != 0 && !plausible(entry, rip, slot) {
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
            && let Some((entry, slot)) = cached(scope, context, self)
        {
            progress.hits = progress.hits.wrapping_add(1);
            self.crossed(entry, context.rip(), slot);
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
        self.crossed(entry, context.rip(), ptr::null_mut());
        if !self.valid(context, sp) {
            return false;
        }
        if self.fast && sp >= self.low {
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
        true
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
