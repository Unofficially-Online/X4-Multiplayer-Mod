//! The decision for one call of a site and the composition: on a pathing job inside a joined pass, the
//! transform is composed up the live parent chain at the pass's game time ('sim'), by X4's own pathing walk for the
//! dock sites, or compared with X4's view-cache result ('observe'); every other call keeps X4's. The route
//! calculator's two calls (its own thread) compose a chain holding an object without an Agent at the pass's time.
use x4::data::{pathing_manager, thread_state};
use x4::guard::{self, Filter};
use x4::{Address, AtomicI64, Ordering, gate};

use super::c_api::{self, GtrFn, HierFn};
use super::chains_read::{Chain, ChainObject, chain_read, is_ancestor, overlaid, published_differs};
use super::rows_write::{CallRow, call_row_write};
use super::state::{STATE, stage_set};
use super::types::{Call, DEPTH, IDENTITY, MATRIX, Matrix, Mode, Outcome, SITE_DOCK, SITE_ROUTE};
use crate::perf::picture::tripwire;
use crate::presentation::render::render_display;

/// The gate's boot phase of admitted frames (C's `boot_phase != 3`: outside).
const ADMITTED_PHASE: i32 = 3;

/// What a call needs besides its arguments: the thread's class and TLS block, X4's functions, the manager.
#[derive(Clone, Copy)]
pub struct Context {
    /// The thread's pathing class (path_thread_class).
    pub class: u32,
    /// The thread's TLS block, NULL none.
    pub tls: Address,
    /// X4's hierarchy transform (or a test's).
    pub native: HierFn,
    /// X4's GetTransformRelativeTo (or a test's).
    pub gtr: GtrFn,
    /// The PathingManager, NULL none.
    pub manager: Address,
}

/// The sites divert only while this is set; the restore clears it first (C's ptf_on).
pub fn is_on() -> bool {
    STATE.active.load(Ordering::SeqCst) != 0
}

/// X4's own call on the call's arguments: its result.
fn native(context: &Context, call: &Call) -> Address {
    c_api::hier_call(context.native, call)
}

/// Count `counter`, set the outcome and keep X4's call.
fn keep_native(
    context: &Context,
    call: &Call,
    outcome: &mut Outcome,
    kind: Outcome,
    counter: &x4::AtomicI64,
) -> Address {
    *outcome = kind;
    counter.fetch_add(1, Ordering::SeqCst);
    native(context, call)
}

/// A failed composition: its stage, the failure counted, X4's call kept.
fn fail(context: &Context, call: &Call, outcome: &mut Outcome, stage: &'static core::ffi::CStr) -> Address {
    *outcome = Outcome::FAILURE;
    stage_set(stage);
    STATE.counts.failures.fetch_add(1, Ordering::SeqCst);
    native(context, call)
}

/// The pass's game time (manager + PASS_TIME), None when there is no manager, it is unreadable or not finite.
fn pass_time(manager: Address) -> Option<f64> {
    if manager.is_null() {
        return None;
    }
    manager.offset(pathing_manager::PASS_TIME).read::<f64>().filter(|time| time.is_finite())
}

/// 'all+outside': calls outside a joined pass that went on to the composition, on a thread without a view.
static OUTSIDE_COMPOSED: AtomicI64 = AtomicI64::new(0);
/// 'all+outside': calls outside a joined pass that went on to the composition, on a thread with a view.
static OUTSIDE_COMPOSED_VIEW: AtomicI64 = AtomicI64::new(0);

/// The status row's counts of 'all+outside': (calls without a view, calls with a view).
pub fn outside_composed() -> (i64, i64) {
    (OUTSIDE_COMPOSED.load(Ordering::SeqCst), OUTSIDE_COMPOSED_VIEW.load(Ordering::SeqCst))
}

// (the answer of a client that does not view the object: so it is every client's answer)
/// 'all+outside': the thread's game time (TLS) for a pathing site's call outside a joined pass in admitted
/// frames, None when it stays X4's; a client that does not view the object composes it at this time.
fn outside_time(context: &Context, call: &Call) -> Option<f64> {
    if STATE.mode.get() != Mode::ALL_OUTSIDE
        || call.site >= SITE_DOCK
        || !is_on()
        || !gate::active()
        || gate::boot_phase() != ADMITTED_PHASE
        || context.tls.is_null()
    {
        return None;
    }
    context.tls.offset(thread_state::GAME_TIME).read::<f64>().filter(|time| time.is_finite())
}

/// One of the route calculator's two calls (the request's component, then each obstacle).
fn is_route(call: &Call) -> bool {
    call.site == SITE_ROUTE || call.site == SITE_ROUTE + 1
}

/// A route call's time in admitted frames: the pass's game time (the calculator runs at the spline phase's points,
/// where every client has the same pass), None when it stays X4's.
fn route_time(context: &Context) -> Option<f64> {
    if !is_on() || !gate::active() || gate::boot_phase() != ADMITTED_PHASE {
        return None;
    }
    pass_time(context.manager)
}

/// The time a call is composed at: a route's, the pass's, or outside a pass the thread's ('all+outside').
fn call_time(context: &Context, call: &Call) -> Option<f64> {
    if is_route(call) {
        route_time(context)
    } else if in_joined_pass(context) {
        pass_time(context.manager)
    } else {
        outside_time(context, call)
    }
}

/// The matrix X4 passed in `out` (C's plain memcpy).
fn matrix_load(out: Address) -> Matrix {
    out.load_plain::<Matrix>()
}

/// Bitwise equality of two matrices (C's memcmp).
fn same_bits(a: &Matrix, b: &Matrix) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| x.to_bits() == y.to_bits())
}

/// 'observe': X4's call, the composed result compared with it; a row when `row_when` holds or they differ.
fn observe(
    context: &Context,
    call: &Call,
    outcome: &mut Outcome,
    sim: &Matrix,
    found: ChainObject,
    time: f64,
    row_when: bool,
) -> Address {
    *outcome = Outcome::OBSERVE;
    let result = native(context, call);
    let x4_result = matrix_load(call.out);
    let differs = !same_bits(sim, &x4_result);
    if differs {
        STATE.counts.differs.fetch_add(1, Ordering::SeqCst);
    }
    if row_when || differs {
        call_row_write(&CallRow {
            site: call.site,
            a: call.a,
            b: call.b,
            object: found.object,
            ctrl_vt: found.ctrl_vt,
            time,
            sim,
            native: Some(&x4_result),
            differs,
            win: 0,
        });
    }
    result
}

/// The composed result replaces X4's: counted, written to `out`, a row when the chain held an object.
fn divert(call: &Call, outcome: &mut Outcome, sim: &Matrix, found: ChainObject, time: f64) -> Address {
    *outcome = Outcome::DIVERTED;
    STATE.counts.diverted.fetch_add(1, Ordering::SeqCst);
    call.out.store_plain::<Matrix>(*sim);
    if !found.object.is_null() {
        call_row_write(&CallRow {
            site: call.site,
            a: call.a,
            b: call.b,
            object: found.object,
            ctrl_vt: found.ctrl_vt,
            time,
            sim,
            native: None,
            differs: false,
            win: 0,
        });
    }
    call.out
}

/// A dock site's call, the chain known to reach b (`agent`: it holds an Agent's object): X4's pathing walk
/// (C's ptf_dock_core).
fn dock_compose(
    context: &Context,
    call: &Call,
    found: ChainObject,
    agent: bool,
    outcome: &mut Outcome,
) -> Address {
    let Some(time) = pass_time(context.manager) else {
        return fail(context, call, outcome, c"pass_time");
    };
    let mut sim = matrix_load(call.out);
    let walk = c_api::walk_function();
    c_api::dock_depth_set(c_api::dock_depth().wrapping_add(1));
    let walked = guard::catch(Filter::Any, || c_api::walk_call(walk, &mut sim, call.a, call.b)).is_ok();
    c_api::dock_depth_set(c_api::dock_depth().wrapping_sub(1));
    if !walked {
        return fail(context, call, outcome, c"dock_walk");
    }
    STATE.last_time.set(time);
    if agent {
        STATE.counts.dock_agents.fetch_add(1, Ordering::SeqCst);
    }
    if !found.object.is_null() {
        STATE.counts.objects.fetch_add(1, Ordering::SeqCst);
    }
    if STATE.mode.get() == Mode::OBSERVE {
        return observe(context, call, outcome, &sim, found, time, !found.object.is_null() || agent);
    }
    divert(call, outcome, &sim, found, time)
}

/// The first common live ancestor of a and b within DEPTH links each, NULL none.
fn common_ancestor(a: Address, b: Address) -> Address {
    let mut above = [Address::NULL; DEPTH];
    let mut n = 0;
    let mut link = a;
    while !link.is_null() && n < DEPTH {
        above[n] = link;
        // An unreadable parent ends the list before this link is counted (C's break before n++).
        match link.offset(x4::data::component::PARENT.offset).read::<Address>() {
            Some(parent) => link = parent,
            None => break,
        }
        n += 1;
    }
    let mut link = b;
    let mut depth = 0;
    while !link.is_null() && depth < DEPTH {
        if above[..n].contains(&link) {
            return link;
        }
        match link.offset(x4::data::component::PARENT.offset).read::<Address>() {
            Some(parent) => link = parent,
            None => break,
        }
        depth += 1;
    }
    Address::NULL
}

/// The chain from `x` to the common ancestor `c` (C's `!c ? 0 : x == c ? 1 : ptf_chain(x, c, ..)`).
fn chain_to(x: Address, c: Address) -> (Chain, ChainObject) {
    if c.is_null() {
        (Chain::NotAncestor, ChainObject::NONE)
    } else if x == c {
        (Chain::Ancestor, ChainObject::NONE)
    } else {
        chain_read(x, c)
    }
}

/// a's transform in b's frame from a's and b's transforms in their common ancestor's frame.
fn sibling_matrix(ta: &Matrix, tb: &Matrix) -> Matrix {
    let mut sim = [0.0f32; MATRIX];
    let d = [ta[0] - tb[0], ta[1] - tb[1], ta[2] - tb[2]];
    for j in 0..3 {
        sim[j] = d[0] * tb[4 + 4 * j] + d[1] * tb[5 + 4 * j] + d[2] * tb[6 + 4 * j];
    }
    sim[3] = ta[3];
    for i in 0..3 {
        for j in 0..3 {
            sim[4 + 4 * i + j] =
                ta[4 + 4 * i] * tb[4 + 4 * j] + ta[5 + 4 * i] * tb[5 + 4 * j] + ta[6 + 4 * i] * tb[6 + 4 * j];
        }
        sim[7 + 4 * i] = ta[7 + 4 * i];
    }
    sim
}

/// b is not above a ('all', 'observe'): both chains composed up to their first common live ancestor (C's
/// ptf_sibling_core).
fn sibling_compose(context: &Context, call: &Call, outcome: &mut Outcome) -> Address {
    let c = common_ancestor(call.a, call.b);
    let (chain_a, found_a) = chain_to(call.a, c);
    let (chain_b, found_b) = chain_to(call.b, c);
    if chain_a == Chain::Navigated || chain_b == Chain::Navigated {
        return keep_native(context, call, outcome, Outcome::NAV, &STATE.counts.nav);
    }
    if chain_a == Chain::NotAncestor || chain_b == Chain::NotAncestor {
        return keep_native(context, call, outcome, Outcome::NOT_ANCESTOR, &STATE.counts.not_ancestor);
    }
    let Some(time) = call_time(context, call) else {
        return fail(context, call, outcome, c"pass_time");
    };
    let mut ta = matrix_load(call.out);
    let mut tb = IDENTITY;
    let composed = guard::catch(Filter::Any, || {
        if call.a != c {
            c_api::gtr_call(context.gtr, call.a, &mut ta, time, c);
        }
        if call.b != c {
            c_api::gtr_call(context.gtr, call.b, &mut tb, time, c);
        }
    })
    .is_ok();
    if !composed {
        return fail(context, call, outcome, c"compose");
    }
    let sim = sibling_matrix(&ta, &tb);
    STATE.last_time.set(time);
    let found = if found_a.object.is_null() {
        ChainObject { object: found_b.object, ctrl_vt: found_b.ctrl_vt }
    } else {
        found_a
    };
    if STATE.mode.get() == Mode::OBSERVE {
        *outcome = Outcome::OBSERVE;
        let result = native(context, call);
        let x4_result = matrix_load(call.out);
        if !same_bits(&sim, &x4_result) {
            STATE.counts.differs.fetch_add(1, Ordering::SeqCst);
            call_row_write(&CallRow {
                site: call.site,
                a: call.a,
                b: call.b,
                object: found.object,
                ctrl_vt: found.ctrl_vt,
                time,
                sim: &sim,
                native: Some(&x4_result),
                differs: true,
                win: 0,
            });
        }
        return result;
    }
    *outcome = Outcome::DIVERTED;
    STATE.counts.diverted.fetch_add(1, Ordering::SeqCst);
    STATE.counts.siblings.fetch_add(1, Ordering::SeqCst);
    call.out.store_plain::<Matrix>(sim);
    call.out
}

/// The call runs on a pathing job of a joined pass without a view (else it stays X4's).
fn in_joined_pass(context: &Context) -> bool {
    if !is_on()
        || !gate::active()
        || gate::boot_phase() != ADMITTED_PHASE
        || context.class != c_api::pass_class()
    {
        return false;
    }
    if context.tls.is_null() {
        return false;
    }
    let view = context.tls.offset(x4::data::thread_state::VIEW_SELECTOR).read::<u32>();
    view == Some(0)
}

/// One call of a site (C's ptf_call_core): the result X4's caller gets, and what was done in `outcome`.
pub fn call_compose(context: &Context, call: &Call, outcome: &mut Outcome) -> Address {
    let route = is_route(call);
    if route {
        if route_time(context).is_none() {
            return keep_native(context, call, outcome, Outcome::OUTSIDE, &STATE.counts.outside);
        }
    } else if !in_joined_pass(context) {
        if outside_time(context, call).is_none() {
            return keep_native(context, call, outcome, Outcome::OUTSIDE, &STATE.counts.outside);
        }
        let view = context.tls.offset(thread_state::VIEW_SELECTOR).read::<u32>();
        let counter = if view == Some(0) { &OUTSIDE_COMPOSED } else { &OUTSIDE_COMPOSED_VIEW };
        counter.fetch_add(1, Ordering::SeqCst);
    }
    if tripwire::armed() {
        tripwire::pass_call(render_display::window_open(), || overlaid(call.a) || overlaid(call.b));
    }
    if call.flag & 0xff != 0 || call.a.is_null() || call.b.is_null() || call.a == call.b || call.out.is_null()
    {
        return keep_native(context, call, outcome, Outcome::TRIVIAL, &STATE.counts.trivial);
    }
    let (chain, found) = chain_read(call.a, call.b);
    // A call of the walk's sites from inside a dock site's walk.
    let nested = c_api::dock_depth() != 0;
    let mode = STATE.mode.get();
    if mode == Mode::OBSERVE && !nested {
        STATE.counts.parent_calls.fetch_add(1, Ordering::SeqCst);
        if published_differs(call.a) || published_differs(call.b) {
            STATE.counts.parent_differs.fetch_add(1, Ordering::SeqCst);
        }
    }
    // A route keeps X4's call unless the chain up to its space holds an object without an Agent (a drifting
    // wreck or fragment, whose published pose each client wrote at its own frame time).
    if route && (chain != Chain::Ancestor || found.object.is_null()) {
        return match chain {
            Chain::Navigated => keep_native(context, call, outcome, Outcome::NAV, &STATE.counts.nav),
            Chain::NotAncestor => {
                keep_native(context, call, outcome, Outcome::NOT_ANCESTOR, &STATE.counts.not_ancestor)
            }
            Chain::Ancestor => keep_native(context, call, outcome, Outcome::SPACES, &STATE.counts.spaces),
        };
    }
    if call.site >= SITE_DOCK
        && chain != Chain::NotAncestor
        && (chain == Chain::Ancestor || is_ancestor(call.a, call.b))
    {
        return dock_compose(context, call, found, chain == Chain::Navigated, outcome);
    }
    if call.site >= SITE_DOCK {
        return keep_native(context, call, outcome, Outcome::NOT_ANCESTOR, &STATE.counts.not_ancestor);
    }
    if chain == Chain::Navigated {
        return keep_native(context, call, outcome, Outcome::NAV, &STATE.counts.nav);
    }
    if chain == Chain::NotAncestor {
        if mode == Mode::SIM || nested {
            return keep_native(context, call, outcome, Outcome::NOT_ANCESTOR, &STATE.counts.not_ancestor);
        }
        return sibling_compose(context, call, outcome);
    }
    // Spaces only (zones, sectors, parts): 'sim' keeps X4's bits there; 'all' composes them too.
    if found.object.is_null() && mode == Mode::SIM && !nested {
        return keep_native(context, call, outcome, Outcome::SPACES, &STATE.counts.spaces);
    }
    let Some(time) = call_time(context, call) else {
        return fail(context, call, outcome, c"pass_time");
    };
    let mut sim = matrix_load(call.out);
    let composed =
        guard::catch(Filter::Any, || c_api::gtr_call(context.gtr, call.a, &mut sim, time, call.b)).is_ok();
    if !composed {
        return fail(context, call, outcome, c"compose");
    }
    STATE.last_time.set(time);
    if !found.object.is_null() {
        STATE.counts.objects.fetch_add(1, Ordering::SeqCst);
    }
    if mode == Mode::OBSERVE && !nested {
        return observe(context, call, outcome, &sim, found, time, !found.object.is_null());
    }
    divert(call, outcome, &sim, found, time)
}
