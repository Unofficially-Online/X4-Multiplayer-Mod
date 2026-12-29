//! The per-call decision: on the MoveWorker in an admitted step the pose comes from the simulation (X4's
//! GetTransformRelativeTo at the thread's game time); X4's own answer is computed too, for the comparison
//! (C's bpose_call_using, bpose_near and bpose_active_disagree).
use x4::data::{component, thread_state};
use x4::guard::{self, Filter};
use x4::{Address, AtomicI64, Ordering, gate};

use super::c_api::{self, GtrFn, HierFn};
use super::rows_write::row_write;
use super::state::{STATE, stage_set};
use super::types::{
    AlignedMatrix, Matrix, Mode, NEAR_METRES, SITE_CREATE, SITE_GREET, SITE_NAV_SHIP, SITE_NPC, SITES,
    VIEW_ACTIVE_BIT, row_kind,
};

/// The gate's boot phase of admitted steps.
pub(super) const BOOT_RUNNING: i32 = 3;

/// One call of a site as X4 made it: GetWorldTransform (a, out, b, flag); `out` is 16 floats.
#[derive(Clone, Copy)]
pub struct Call {
    /// Which site (index into SITE_CALLS; any other: CreateBody's).
    pub site: u32,
    /// The component whose transform is asked.
    pub a: Address,
    /// The 16 floats X4 passed: the input and the result.
    pub out: Address,
    /// The frame it is asked in.
    pub b: Address,
    /// X4's flag argument (a low byte set: a call this module leaves alone).
    pub flag: u64,
}

/// Where a call runs: on the MoveWorker or not, its TLS block, X4's two transforms (or a test's).
#[derive(Clone, Copy)]
pub struct Context {
    /// The calling thread is the MoveWorker (the UI thread).
    pub moveworker: bool,
    /// The calling thread's TLS block, NULL none.
    pub tls: Address,
    /// X4's hierarchy transform.
    pub native: HierFn,
    /// X4's GetTransformRelativeTo.
    pub gtr: GtrFn,
}

/// The sites divert (C's bpose_on: an interlocked read of the active word).
pub fn is_on() -> bool {
    STATE.active.load(Ordering::SeqCst) != 0
}

/// One more of a counter.
fn count(counter: &AtomicI64) {
    counter.fetch_add(1, Ordering::SeqCst);
}

/// X4's call on the call's own arguments: its result.
fn native(context: &Context, call: &Call) -> Address {
    c_api::hier_call(context.native, call.a, call.out, call.b, call.flag)
}

/// Bitwise equality of two matrices (C's memcmp).
fn same_bits(a: &Matrix, b: &Matrix) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| x.to_bits() == y.to_bits())
}

/// A greeting site's answer within NEAR_METRES (the first row's three floats, as C reads them).
fn is_near(m: &Matrix) -> bool {
    m[0] * m[0] + m[1] * m[1] + m[2] * m[2] < NEAR_METRES * NEAR_METRES
}

/// The thread's game time from its TLS block: None when the block is missing, not initialised, unreadable or
/// the time is not finite.
fn tls_time(tls: Address) -> Option<f64> {
    if tls.is_null() {
        return None;
    }
    let ready = tls.offset(thread_state::INITIALIZED).read::<u8>()?;
    if ready == 0 {
        return None;
    }
    tls.offset(thread_state::GAME_TIME).read::<f64>().filter(|time| time.is_finite())
}

/// Which of a component's two view-cache banks this thread reads, as bytes from bank 0; None when a read fails.
pub fn view_bank(tls: Address) -> Option<usize> {
    if tls.is_null() {
        return None;
    }
    let moveworker = tls.offset(thread_state::VIEW_SELECTOR).read::<u32>()?;
    let bank_global = if moveworker != 0 {
        &component::global::VIEW_CACHE_LATEST_INDEX
    } else {
        &component::global::VIEW_CACHE_INDEX
    };
    let bank = x4::image::read_global::<u32>(bank_global)?;
    (bank <= 1).then_some(bank as usize * component::VIEW_CACHE_STRIDE)
}

/// The npc site: the other's published active bit (the bank the stock test reads) against its live in-universe
/// byte; true when they disagree, false when a read fails.
pub fn active_disagrees(other: Address, tls: Address) -> bool {
    if other.is_null() {
        return false;
    }
    let Some(bank) = view_bank(tls) else {
        return false;
    };
    let flags_at = component::VIEW_BANK_FLAGS + bank;
    let Some(word) = other.offset(flags_at).read::<u32>() else {
        return false;
    };
    let Some(live) = other.offset(component::IN_UNIVERSE.offset).read::<u8>() else {
        return false;
    };
    (word & VIEW_ACTIVE_BIT == 0) != (live == 0)
}

/// 'observe': X4's call, the composed pose compared with its answer; X4's result stays.
fn observe(context: &Context, call: &Call, site: u32, sim: &Matrix, time: f64) -> Address {
    let result = native(context, call);
    let out = call.out.load_plain::<Matrix>();
    if !same_bits(sim, &out) {
        count(&STATE.counts.differs);
        count(&STATE.counts.site_differs[site as usize]);
        row_write(site, row_kind::OBSERVE, call.a, call.b, time, Some(sim), &out);
    } else if matches!(site, SITE_GREET | SITE_NPC) && is_near(sim) {
        row_write(site, row_kind::NEAR, call.a, call.b, time, Some(sim), &out);
    }
    result
}

/// 'sim': X4's call into a copy, the composed pose written to `out`; the answer is `out`.
fn divert(context: &Context, call: &Call, site: u32, sim: &Matrix, time: f64) -> Address {
    let mut stock = AlignedMatrix(call.out.load_plain::<Matrix>());
    c_api::hier_call_into(context.native, call.a, &mut stock, call.b, call.flag);
    count(&STATE.counts.diverted);
    count(&STATE.counts.site_diverted[site as usize]);
    call.out.store_plain::<Matrix>(*sim);
    if !same_bits(sim, &stock.0) {
        count(&STATE.counts.differs);
        count(&STATE.counts.site_differs[site as usize]);
        row_write(site, row_kind::SIM, call.a, call.b, time, Some(sim), &stock.0);
    } else if matches!(site, SITE_GREET | SITE_NPC) && is_near(sim) {
        row_write(site, row_kind::NEAR, call.a, call.b, time, Some(sim), &stock.0);
    }
    call.out
}

/// One call of a site in its context: X4's answer or the simulation's (C's bpose_call_using).
pub fn call_resolve(call: &Call, context: &Context) -> Address {
    count(&STATE.counts.calls);
    let site = if call.site >= SITES as u32 { SITE_CREATE } else { call.site };
    if !is_on() || !gate::active() || gate::boot_phase() != BOOT_RUNNING {
        count(&STATE.counts.outside);
        return native(context, call);
    }
    // NavCtrl::slot33 passes flag=1 (b is known ancestor) on nav_ship; compose via live chain anyway.
    if ((call.flag & 0xff != 0) && !(site == SITE_NAV_SHIP && (call.flag & 0xff) == 1))
        || call.a.is_null()
        || call.b.is_null()
        || call.a == call.b
        || call.out.is_null()
    {
        count(&STATE.counts.trivial);
        return native(context, call);
    }
    if !context.moveworker {
        count(&STATE.counts.other);
        let result = native(context, call);
        row_write(site, row_kind::OTHER, call.a, call.b, 0.0, None, &call.out.load_plain::<Matrix>());
        return result;
    }
    let Some(time) = tls_time(context.tls) else {
        stage_set(c"tls_time");
        count(&STATE.counts.failures);
        return native(context, call);
    };
    let mut sim = AlignedMatrix(call.out.load_plain::<Matrix>());
    let composed =
        guard::catch(Filter::Any, || c_api::gtr_call(context.gtr, call.a, &mut sim, time, call.b)).is_ok();
    if !composed {
        stage_set(c"compose");
        count(&STATE.counts.failures);
        return native(context, call);
    }
    STATE.last_time.set(time);
    if site == SITE_NPC && active_disagrees(call.a, context.tls) {
        count(&STATE.counts.active_differs);
    }
    if STATE.mode.get() == Mode::OBSERVE {
        return observe(context, call, site, &sim.0, time);
    }
    divert(context, call, site, &sim.0, time)
}

/// The call X4 made at site `site`, in the calling thread's context (C's bpose_hook_at).
pub fn call_from_x4(call: &Call) -> Address {
    let test_tls = STATE.tests.tls.get();
    let tls = if test_tls.is_null() { x4::tls::x4_block() } else { test_tls };
    let context = Context {
        moveworker: gate::on_frame_thread(),
        tls,
        native: c_api::hier_function(),
        gtr: c_api::gtr_function(),
    };
    call_resolve(call, &context)
}
