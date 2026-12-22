//! The call of a site: the decision (transforms_compose), then the call's dock row and its window row.
use x4::data::pathing_manager;
use x4::{Address, Ordering, gate};

use super::c_api;
use super::rows_write::{CallRow, call_row_write, dock_row_write};
use super::state::STATE;
use super::transforms_compose::{Context, NativeFn, call_compose};
use super::types::{CHAIN_FRAMES, CHAIN_LOOK, Call, MATRIX, Matrix, Outcome, SITE_AVOID, SITE_DOCK, SITE_FORMATION};

/// Outcomes that left the call to X4's view caches (the 'rows_all' window rows them).
fn is_fallback(outcome: Outcome) -> bool {
    outcome == Outcome::OUTSIDE
        || outcome == Outcome::NAV
        || outcome == Outcome::NOT_ANCESTOR
        || outcome == Outcome::FAILURE
}

/// The call falls into the row window: the formation and dock sites (every site's fallback with 'rows_all'), a
/// tick inside [from, to], and an `out` to show.
fn in_window(call: &Call, outcome: Outcome) -> bool {
    let rows = &STATE.rows;
    let tick = gate::tick();
    (call.site == SITE_FORMATION
        || call.site >= SITE_DOCK
        || (rows.window_all.is_set() && is_fallback(outcome)))
        && rows.window_to.get() != 0
        && tick >= rows.window_from.get()
        && tick <= rows.window_to.get()
        && !call.out.is_null()
}

/// A window row: the call's result and the first image frames of the return chain, bit for bit in `native`.
#[inline(always)]
fn window_row_write(call: &Call, class: u32, outcome: Outcome) {
    let m = call.out.load_plain::<Matrix>();
    let mut frames = [0u32; CHAIN_LOOK];
    let found = x4::stack::capture_rvas(1, &mut frames);
    let mut chain = [u32::MAX; MATRIX];
    let kept = found.min(CHAIN_FRAMES);
    chain[..kept].copy_from_slice(&frames[..kept]);
    let chain_bits = chain.map(f32::from_bits);
    call_row_write(&CallRow {
        site: call.site,
        a: call.a,
        b: call.b,
        object: Address::NULL,
        ctrl_vt: class,
        time: STATE.last_time.get(),
        sim: &m,
        native: Some(&chain_bits),
        differs: false,
        win: outcome.value() + 1,
    });
}

/// One call with its context (C's ptf_call_using; C tests call it with their stand-ins).
pub fn call_resolve(call: &Call, context: &Context) -> Address {
    STATE.counts.site_calls[call.site as usize].fetch_add(1, Ordering::SeqCst);
    let mut outcome = Outcome::OUTSIDE;
    let result = call_compose(context, call, &mut outcome);
    if call.site >= SITE_DOCK && call.site < SITE_AVOID && STATE.rows.dock_rows.is_set() && !call.out.is_null() {
        let out = call.out.load_plain::<Matrix>();
        dock_row_write(call.site, call.a, call.b, &out, context.class, outcome);
    }
    if in_window(call, outcome) {
        window_row_write(call, context.class, outcome);
    }
    result
}

/// The hooks' common body: the thread's class and TLS block, X4's functions (or the tests'), the
/// PathingManager (C's ptf_call).
pub fn call_from_x4(call: &Call) -> Address {
    let test_tls = STATE.tests.tls.get();
    let tls = if test_tls.is_null() { x4::tls::x4_block() } else { test_tls };
    let context = Context {
        class: c_api::thread_class(),
        tls,
        native: NativeFn::Hier(c_api::hier_function()),
        gtr: c_api::gtr_function(),
        manager: x4::image::load_global(&pathing_manager::global::INSTANCE),
    };
    call_resolve(call, &context)
}

/// The 6-arg `0x3df3f0` hook body (ChaseBehaviour: velocity output unused; native fallback forwards all 6).
pub fn call_from_x4_frame(call: &Call, vel: Address, include_vel: u8) -> Address {
    let test_tls = STATE.tests.tls.get();
    let tls = if test_tls.is_null() { x4::tls::x4_block() } else { test_tls };
    let context = Context {
        class: c_api::thread_class(),
        tls,
        native: NativeFn::Frame { func: c_api::frame_function(), vel, include_vel },
        gtr: c_api::gtr_function(),
        manager: x4::image::load_global(&pathing_manager::global::INSTANCE),
    };
    call_resolve(call, &context)
}
