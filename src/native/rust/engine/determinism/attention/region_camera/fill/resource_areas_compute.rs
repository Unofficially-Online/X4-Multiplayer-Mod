//! Resource area lookup, position-keyed yield rolls, and ResourceAreaActivatedEvent RNG isolation:
//! - Stub 42 (`0xee6d32` in `0xee6a80`, C's `rc_fill_area_tls`/`rc_fill_area`): seeds `TLS+0x318` from the
//!   record's position for `0x78a690`, restores `TLS+0x318`, and arms the thread-local yield seed when an
//!   area is returned so the immediately following `vfunc18` (`0xee6da1`) draw is also position-keyed.
//! - Stub 43 (`0xeeb98a` in `0xeeb650`, C's `rc_fill_render_refresh`): skips X4's render-pass refresh when
//!   the fill runs, and clears the thread-local yield flag around native refresh.
//! - Stub 71 (`0xedfa93` in `ResourceObjectField::vfunc18` `0xedfa60`, C's `rc_fill_yield_float`): consumes
//!   the armed thread-local yield seed on a local word without mutating `TLS+0x318`.
//! - Stub 72 (`0xeef06b` in `0xeeee60`, C's `rc_area_activate_tls`/`rc_area_activate`): scopes `0xedd610`
//!   with per-call area/cell context and saves/restores `TLS+0x318`.
//! - Stubs 73 & 74 (`0xedd6a0` & `0xedd8a8` in `0xedd610`, C's `rc_area_rec_prob`/`rc_area_obj_prob`): key
//!   both probability draws and arm the follow-up `vfunc18` yield seed from per-item coordinates + cell center
//!   + area position + tick, removing all `Field*`/`Zone*` heap-pointer order dependence.
use core::ffi::{c_char, c_uint, c_void};

use x4::c::Opaque;
use x4::data::{component, random, thread_state};
use x4::{Address, guard, image, lockstep, tls};

use super::super::c_api::{self, call_float_state, call_target, issued_tick, stub_count};
use super::super::state::{RandFn, STATE};
use super::super::transform_get::IDENTITY;
use super::super::types::{
    AREA_ACTIVATE_CALL, AREA_OBJ_PROB_CALL, AREA_OBJ_PROB_DOMAIN, AREA_OBJ_YIELD_DOMAIN, AREA_REC_PROB_CALL,
    AREA_REC_PROB_DOMAIN, AREA_REC_YIELD_DOMAIN, AreaActivateFn, AreaTransformFn, FILL_AREA_CALL,
    FILL_AREA_DOMAIN, FILL_REFRESH_CALL, FILL_YIELD_CALL, FILL_YIELD_DOMAIN, YieldCtx,
};
use super::field_fill_calls::FillCalls;

/// A 16-byte aligned PosRot scratch buffer for `0x3dde10` (published transform).
#[repr(C, align(16))]
struct AlignedPosRot([f32; 16]);

/// The area call's arguments after the sector and the position (C's wares, a, b, c, d, e, factor).
#[derive(Clone, Copy)]
pub struct AreaArgs {
    /// The wares.
    pub wares: Opaque,
    /// The four byte flags a..d.
    pub flags: [c_char; 4],
    /// The word e.
    pub e: c_uint,
    /// The factor out.
    pub factor: Address,
}

/// Clear the calling thread's armed yield flag (used around `x4_region_entry_refresh`).
pub fn clear_yield_armed() {
    c_api::YIELD_CTX.modify(|ctx| ctx.yield_armed = 0);
}

/// Resolve Random::FloatState (test override or X4's 0x14ddc90).
fn float_state_fn() -> RandFn {
    STATE.yield_float_native.get().unwrap_or_else(|| {
        image::address(random::function::FLOAT_RANGE.rva).as_c_fn().expect("Random::FloatState")
    })
}

/// Compute the 5 seed words shared by the probability and yield rolls of one item in `0xedd610`.
fn item_seed_words(item_pos: [u32; 3], ctx: &YieldCtx) -> (u64, u64, u64, u64, u64) {
    let a = (u64::from(item_pos[0]) << 32) | u64::from(item_pos[1]);
    let b = (u64::from(item_pos[2]) << 32) | u64::from(ctx.cell_pos[0]);
    let c = (u64::from(ctx.cell_pos[1]) << 32) | u64::from(ctx.cell_pos[2]);
    let d = (u64::from(ctx.area_pos[0]) << 32) | u64::from(ctx.area_pos[1]);
    let e = (u64::from(ctx.area_pos[2]) << 32) ^ ctx.area_tick;
    (a, b, c, d, e)
}

/// Pure helper for stub 71: consume an armed yield seed from `ctx`, or fall back to `state`.
fn yield_float_with_ctx(ctx: &mut YieldCtx, native: RandFn, state: *mut c_void, range: f32) -> f32 {
    if ctx.yield_armed != 0 {
        ctx.yield_armed = 0;
        let mut word = ctx.yield_seed;
        return call_float_state(native, &mut word, range);
    }
    native(state, range)
}

/// Pure helper for stubs 73 & 74: roll probability on a local word and arm the follow-up yield seed.
fn item_prob_with_ctx(
    ctx: &mut YieldCtx,
    native: RandFn,
    range: f32,
    item_pos: [u32; 3],
    prob_domain: u64,
    yield_domain: u64,
) -> f32 {
    let (a, b, c, d, e) = item_seed_words(item_pos, ctx);
    let mut prob_word = lockstep::seed(prob_domain, a, b, c, d, e);
    ctx.yield_seed = lockstep::seed(yield_domain, a, b, c, d, e);
    ctx.yield_armed = 1;
    call_float_state(native, &mut prob_word, range)
}

/// X4's resource area of `pos` in `sector`; with a thread block `tls` its random word (+0x318) is the position's
/// for the call and the caller's again after, and when an area is returned the follow-up vfunc18 yield draw is
/// armed from the same position (C's rc_fill_area_tls).
pub fn area_tls(tls: Address, sector: Opaque, pos: Address, args: AreaArgs) -> Opaque {
    let area = FillCalls::now().area.expect("rc_fill_calls().area");
    let [a, b, c, d] = args.flags;
    let call = || area(sector, pos.as_c().cast(), args.wares, a, b, c, d, args.e, args.factor.as_c().cast());
    if tls.is_null() {
        clear_yield_armed();
        return call();
    }
    let bits = pos.load_plain::<[u32; 3]>();
    let hi = (u64::from(bits[0]) << 32) | u64::from(bits[1]);
    let word = lockstep::seed(FILL_AREA_DOMAIN, hi, u64::from(bits[2]), 0, 0, 0);
    let at = tls.offset(thread_state::RNG_STATE);
    let saved = at.load_plain::<u64>();
    at.store_plain(word);
    let answer = call();
    at.store_plain(saved);
    c_api::YIELD_CTX.modify(|ctx| {
        if !answer.is_null() {
            ctx.yield_seed = lockstep::seed(FILL_YIELD_DOMAIN, hi, u64::from(bits[2]), 0, 0, 0);
            ctx.yield_armed = 1;
        } else {
            ctx.yield_armed = 0;
        }
    });
    answer
}

/// Stub 42 (0xee6d32 in the refresh 0xee6a80): the resource area on this thread's X4 block (C's rc_fill_area).
pub fn area(sector: Opaque, pos: Address, args: AreaArgs) -> Opaque {
    stub_count(FILL_AREA_CALL);
    area_tls(tls::x4_block(), sector, pos, args)
}

/// Stub 71 (0xedfa93 in ResourceObjectField::vfunc18 0xedfa60): position/item-keyed yield draw (C's
/// rc_fill_yield_float).
pub fn yield_float(state: *mut c_void, range: f32) -> f32 {
    stub_count(FILL_YIELD_CALL);
    let native = float_state_fn();
    let mut ctx = c_api::YIELD_CTX.get();
    let value = yield_float_with_ctx(&mut ctx, native, state, range);
    c_api::YIELD_CTX.set(ctx);
    value
}

/// Wrap `0xedd610` with per-item area/cell context and preserve `tls + 0x318` (C's rc_area_activate_tls).
pub fn area_activate_tls(
    tls: Address,
    field: Opaque,
    area: Opaque,
    list_ptr: Opaque,
    cell: Opaque,
    aabb: Opaque,
) {
    let native: AreaActivateFn = STATE.area_activate_native.get().unwrap_or_else(|| {
        call_target(AREA_ACTIVATE_CALL).as_c_fn().expect("rc_calls[RC_AREA_ACTIVATE_CALL]")
    });
    let prev = c_api::YIELD_CTX.get();
    let mut next = YieldCtx::default();
    if !area.is_null() && !aabb.is_null() {
        let area_addr = Address::new(area.value());
        let aabb_addr = Address::new(aabb.value());
        next.area_active = 1;
        next.area_tick = issued_tick();
        next.area_sector = area_addr.offset(0x38).load_plain::<*mut c_void>();
        next.area_pos = area_addr.offset(0x40).load_plain::<[u32; 3]>();
        next.cell_pos = aabb_addr.offset(0x10).load_plain::<[u32; 3]>();
    }
    c_api::YIELD_CTX.set(next);
    let saved_rng =
        if tls.is_null() { None } else { Some(tls.offset(thread_state::RNG_STATE).load_plain::<u64>()) };
    guard::finally(
        || native(field, area, list_ptr, cell, aabb),
        || {
            if let Some(saved) = saved_rng {
                tls.offset(thread_state::RNG_STATE).store_plain(saved);
            }
            c_api::YIELD_CTX.set(prev);
        },
    );
}

/// Stub 72 (0xeef06b in 0xeeee60): wrap ResourceObjectField resource-area activation (C's rc_area_activate).
pub fn area_activate(field: Opaque, area: Opaque, list_ptr: Opaque, cell: Opaque, aabb: Opaque) {
    stub_count(AREA_ACTIVATE_CALL);
    area_activate_tls(tls::x4_block(), field, area, list_ptr, cell, aabb);
}

/// Stub 73 (0xedd6a0 in 0xedd610 Loop 1): unspawned record probability roll (C's rc_area_rec_prob).
pub fn area_rec_prob(state: *mut c_void, range: f32, node: Opaque, area: Opaque) -> f32 {
    stub_count(AREA_REC_PROB_CALL);
    let native = float_state_fn();
    let mut ctx = c_api::YIELD_CTX.get();
    if ctx.area_active == 0 || node.is_null() || area.is_null() {
        ctx.yield_armed = 0;
        c_api::YIELD_CTX.set(ctx);
        return native(state, range);
    }
    let rec_pos = Address::new(node.value()).offset(0x10).load_plain::<[u32; 3]>();
    let value =
        item_prob_with_ctx(&mut ctx, native, range, rec_pos, AREA_REC_PROB_DOMAIN, AREA_REC_YIELD_DOMAIN);
    c_api::YIELD_CTX.set(ctx);
    value
}

/// Stub 74 (0xedd8a8 in 0xedd610 Loop 2): spawned live object probability roll (C's rc_area_obj_prob).
pub fn area_obj_prob(state: *mut c_void, range: f32, node: Opaque, area: Opaque) -> f32 {
    stub_count(AREA_OBJ_PROB_CALL);
    let native = float_state_fn();
    let mut ctx = c_api::YIELD_CTX.get();
    if ctx.area_active == 0 || node.is_null() || area.is_null() {
        ctx.yield_armed = 0;
        c_api::YIELD_CTX.set(ctx);
        return native(state, range);
    }
    let obj = Opaque::of_value(Address::new(node.value()).offset(0x10).load_plain::<usize>());
    if obj.is_null() {
        ctx.yield_armed = 0;
        c_api::YIELD_CTX.set(ctx);
        return native(state, range);
    }
    let transform: AreaTransformFn = STATE.area_transform_native.get().unwrap_or_else(|| {
        image::address(component::proposed::function::GET_WORLD_TRANSFORM.rva)
            .as_c_fn()
            .expect("x4_get_world_transform 0x3dde10")
    });
    let mut posrot = AlignedPosRot(IDENTITY);
    transform(obj, posrot.0.as_mut_ptr(), Opaque::of_value(ctx.area_sector as usize), 0);
    let obj_pos = [posrot.0[0].to_bits(), posrot.0[1].to_bits(), posrot.0[2].to_bits()];
    let value =
        item_prob_with_ctx(&mut ctx, native, range, obj_pos, AREA_OBJ_PROB_DOMAIN, AREA_OBJ_YIELD_DOMAIN);
    c_api::YIELD_CTX.set(ctx);
    value
}

/// Stub 43 (0xeeb98a in the render pass 0xeeb650): X4's refresh of `entry`, skipped while the fill runs ('view'):
/// it has refreshed this frame's already (C's rc_fill_render_refresh).
pub fn render_refresh(entry: Opaque) {
    stub_count(FILL_REFRESH_CALL);
    if STATE.fill_view.get() == 0 {
        clear_yield_armed();
        FillCalls::now().refresh.expect("rc_fill_calls().refresh")(entry);
        clear_yield_armed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicU64, Ordering};

    static LAST_WORD: AtomicU64 = AtomicU64::new(0);

    extern "C" fn fake_float(state: *mut c_void, range: f32) -> f32 {
        let addr = Address::new(state as usize);
        let word = addr.load_plain::<u64>();
        LAST_WORD.store(word, Ordering::SeqCst);
        // Simulate X4 mutating the state word in place so we verify callers' TLS+0x318 is untouched.
        addr.store_plain(word.wrapping_add(1));
        ((word as u32) as f32 / (u32::MAX as f32)) * range
    }

    #[test]
    fn yield_float_consumes_armed_seed_and_preserves_caller_state() {
        let mut ctx = YieldCtx { yield_seed: 0x1234_5678_9abc_def0, yield_armed: 1, ..YieldCtx::default() };
        let mut tls_word: u64 = 0xfeed_face_cafe_babe;
        let _ = yield_float_with_ctx(&mut ctx, fake_float, (&mut tls_word as *mut u64).cast(), 0.25);
        assert_eq!(LAST_WORD.load(Ordering::SeqCst), 0x1234_5678_9abc_def0);
        assert_eq!(ctx.yield_armed, 0);
        assert_eq!(tls_word, 0xfeed_face_cafe_babe);

        // Second call without re-arming falls through cleanly to caller's state word.
        let _ = yield_float_with_ctx(&mut ctx, fake_float, (&mut tls_word as *mut u64).cast(), 0.25);
        assert_eq!(LAST_WORD.load(Ordering::SeqCst), 0xfeed_face_cafe_babe);
        assert_eq!(tls_word, 0xfeed_face_cafe_babe + 1);
    }

    #[test]
    fn item_prob_and_yield_are_order_independent_and_domain_separated() {
        let ctx_template = YieldCtx {
            area_tick: 118800,
            cell_pos: [100.0f32.to_bits(), (-200.0f32).to_bits(), 300.0f32.to_bits()],
            area_pos: [10.0f32.to_bits(), 20.0f32.to_bits(), 30.0f32.to_bits()],
            area_active: 1,
            ..YieldCtx::default()
        };
        let pos_a = [1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()];
        let pos_b = [4.0f32.to_bits(), 5.0f32.to_bits(), 6.0f32.to_bits()];
        let mut dummy_tls: u64 = 0x5555;

        // Order A then B
        let mut ctx1 = ctx_template;
        let pa1 = item_prob_with_ctx(
            &mut ctx1,
            fake_float,
            1.0,
            pos_a,
            AREA_REC_PROB_DOMAIN,
            AREA_REC_YIELD_DOMAIN,
        );
        let prob_word_a = LAST_WORD.load(Ordering::SeqCst);
        let ya1 = yield_float_with_ctx(&mut ctx1, fake_float, (&mut dummy_tls as *mut u64).cast(), 0.5);
        let yield_word_a = LAST_WORD.load(Ordering::SeqCst);
        let pb1 = item_prob_with_ctx(
            &mut ctx1,
            fake_float,
            1.0,
            pos_b,
            AREA_REC_PROB_DOMAIN,
            AREA_REC_YIELD_DOMAIN,
        );
        let yb1 = yield_float_with_ctx(&mut ctx1, fake_float, (&mut dummy_tls as *mut u64).cast(), 0.5);

        // Reversed order B then A
        let mut ctx2 = ctx_template;
        let pb2 = item_prob_with_ctx(
            &mut ctx2,
            fake_float,
            1.0,
            pos_b,
            AREA_REC_PROB_DOMAIN,
            AREA_REC_YIELD_DOMAIN,
        );
        let yb2 = yield_float_with_ctx(&mut ctx2, fake_float, (&mut dummy_tls as *mut u64).cast(), 0.5);
        let pa2 = item_prob_with_ctx(
            &mut ctx2,
            fake_float,
            1.0,
            pos_a,
            AREA_REC_PROB_DOMAIN,
            AREA_REC_YIELD_DOMAIN,
        );
        let ya2 = yield_float_with_ctx(&mut ctx2, fake_float, (&mut dummy_tls as *mut u64).cast(), 0.5);

        assert_eq!(pa1.to_bits(), pa2.to_bits());
        assert_eq!(ya1.to_bits(), ya2.to_bits());
        assert_eq!(pb1.to_bits(), pb2.to_bits());
        assert_eq!(yb1.to_bits(), yb2.to_bits());
        assert_ne!(prob_word_a, yield_word_a);
        assert_eq!(dummy_tls, 0x5555);
    }
}
