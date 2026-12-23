//! The decision for one call of a site and the composition: on a pathing job inside a joined pass, the
//! transform is composed up the live parent chain at the pass's game time ('sim'), by X4's own pathing walk for the
//! dock sites, or compared with X4's view-cache result ('observe'); every other call keeps X4's. The route
//! calculator's two calls (its own thread) compose a chain holding an object without an Agent at the pass's time.
use x4::data::{component, pathing_manager, thread_state};
use x4::guard::{self, Filter};
use x4::{Address, AtomicI64, Ordering, gate};

use super::c_api::{self, FrameFn, GtrFn, HierFn};
use super::chains_read::{Chain, ChainObject, chain_read, is_ancestor, overlaid, published_differs};
use super::rows_write::{CallRow, call_row_write};
use super::state::{STATE, stage_set};
use super::types::{Call, DEPTH, IDENTITY, MATRIX, Matrix, Mode, Outcome, SITE_AVOID, SITE_DOCK, SITE_ROUTE};
use crate::perf::picture::tripwire;
use crate::presentation::render::render_display;

/// The gate's boot phase of admitted frames (C's `boot_phase != 3`: outside).
const ADMITTED_PHASE: i32 = 3;

/// The underlying native X4 function to invoke when a call is not diverted (4-arg `0x3dde10` or 6-arg `0x3df3f0`).
#[derive(Clone, Copy)]
pub enum NativeFn {
    /// 4-arg GetWorldTransform (`0x3dde10`).
    Hier(HierFn),
    /// 6-arg FrameTransform (`0x3df3f0`) with its caller-supplied `vel` pointer and `include_vel` flag.
    Frame {
        /// X4's `0x3df3f0` entry point.
        func: FrameFn,
        /// Caller's velocity inout pointer (`r8`).
        vel: Address,
        /// Caller's 6th argument (`[rsp+0x28]`).
        include_vel: u8,
    },
}

/// What a call needs besides its arguments: the thread's class and TLS block, X4's functions, the manager.
#[derive(Clone, Copy)]
pub struct Context {
    /// The thread's pathing class (path_thread_class).
    pub class: u32,
    /// The thread's TLS block, NULL none.
    pub tls: Address,
    /// X4's hierarchy or frame transform (or a test's).
    pub native: NativeFn,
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
    match context.native {
        NativeFn::Hier(func) => c_api::hier_call(func, call),
        NativeFn::Frame { func, vel, include_vel } => {
            c_api::frame_call(func, call, vel, include_vel);
            call.out
        }
    }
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

/// The time a call is composed at: a route's (or nested route/dock walk's), the pass's, or outside a pass the
/// thread's ('all+outside').
fn call_time(context: &Context, call: &Call) -> Option<f64> {
    if is_route(call) || c_api::dock_depth() != 0 {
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

/// Velocity pointer of a FrameTransform (`0x3df3f0`) call, NULL for 4-arg calls.
fn frame_vel(context: &Context) -> Address {
    match context.native {
        NativeFn::Frame { vel, .. } => vel,
        NativeFn::Hier(_) => Address::NULL,
    }
}

/// True when `vel` is non-null and holds a non-zero linear velocity `(vx, vy, vz)`.
fn vel_nonzero(vel: Address) -> Option<[f32; 4]> {
    if vel.is_null() {
        return None;
    }
    let v = vel.load_plain::<[f32; 4]>();
    if v[0] != 0.0 || v[1] != 0.0 || v[2] != 0.0 { Some(v) } else { None }
}

/// Forward-rotate linear velocity by `m`'s 3x3 basis (matching `0x3df3f0`'s `x != a` loop).
fn rotate_vel(v: [f32; 4], m: &Matrix) -> [f32; 4] {
    [
        v[0] * m[4] + v[1] * m[8] + v[2] * m[12],
        v[0] * m[5] + v[1] * m[9] + v[2] * m[13],
        v[0] * m[6] + v[1] * m[10] + v[2] * m[14],
        v[3],
    ]
}

/// Inverse-rotate linear velocity by `tb`'s 3x3 basis (matching `0x3df3f0`'s `b -> c` inverse).
fn inv_rotate_vel(v: [f32; 4], tb: &Matrix) -> [f32; 4] {
    [
        v[0] * tb[4] + v[1] * tb[5] + v[2] * tb[6],
        v[0] * tb[8] + v[1] * tb[9] + v[2] * tb[10],
        v[0] * tb[12] + v[1] * tb[13] + v[2] * tb[14],
        v[3],
    ]
}

/// A dock site's call, the chain known to reach `to` (`agent`: it holds an Agent's object): X4's pathing walk
/// (C's ptf_dock_core), keeping `call.b` (possibly NULL) for `native`/rows and walking to `to`.
fn dock_compose(
    context: &Context,
    call: &Call,
    to: Address,
    found: ChainObject,
    agent: bool,
    outcome: &mut Outcome,
) -> Address {
    let Some(time) = pass_time(context.manager) else {
        return fail(context, call, outcome, c"pass_time");
    };
    let mut sim = matrix_load(call.out);
    let vel_addr = frame_vel(context);
    let vel_in = if call.site >= SITE_AVOID && STATE.mode.get() != Mode::OBSERVE {
        vel_nonzero(vel_addr)
    } else {
        None
    };
    let parent_a = if vel_in.is_some() {
        call.a
            .offset(component::PARENT.offset)
            .read::<Address>()
            .filter(|p| !p.is_null() && *p != to)
    } else {
        None
    };
    let mut pa_mat = IDENTITY;
    let walk = c_api::walk_function();
    c_api::dock_depth_set(c_api::dock_depth().wrapping_add(1));
    let walked = guard::catch(Filter::Any, || {
        c_api::walk_call(walk, &mut sim, call.a, to);
        if let Some(pa) = parent_a {
            c_api::walk_call(walk, &mut pa_mat, pa, to);
        }
    })
    .is_ok();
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
    let out = divert(call, outcome, &sim, found, time);
    if let (Some(v), Some(_)) = (vel_in, parent_a) {
        vel_addr.store_plain::<[f32; 4]>(rotate_vel(v, &pa_mat));
    }
    out
}


/// The first common live ancestor of a and b within DEPTH links each, NULL none, reading parents via `parent_of`.
fn common_ancestor_with(a: Address, b: Address, mut parent_of: impl FnMut(Address) -> Option<Address>) -> Address {
    let mut above = [Address::NULL; DEPTH];
    let mut n = 0;
    let mut link = a;
    while !link.is_null() && n < DEPTH {
        above[n] = link;
        // An unreadable parent ends the list before this link is counted (C's break before n++).
        match parent_of(link) {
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
        match parent_of(link) {
            Some(parent) => link = parent,
            None => break,
        }
        depth += 1;
    }
    Address::NULL
}

/// The first common live ancestor of a and b within DEPTH links each, NULL none.
fn common_ancestor(a: Address, b: Address) -> Address {
    common_ancestor_with(a, b, |link| link.offset(x4::data::component::PARENT.offset).read::<Address>())
}

/// Outcome of the pure sibling dock walk up to the common ancestor.
#[derive(Debug, PartialEq)]
enum DockSiblingWalk {
    /// No common live ancestor within DEPTH links: caller keeps native (`NOT_ANCESTOR`).
    #[cfg(test)]
    NoCommonAncestor,
    /// One of the walks faulted: caller fails (`dock_walk`).
    WalkFailed,
    /// Both legs walked to the common ancestor and composed into `b`'s frame.
    Composed {
        /// The composed transform in `b`'s frame.
        sim: Matrix,
        /// True when either leg held a `NavigationController`.
        agent: bool,
        /// First non-nav object on leg `a`, else leg `b`.
        found: ChainObject,
    },
}

/// Resolves the common live ancestor of `a` and `b` once, then runs `walk` on both legs (`a -> c`, `b -> c`)
/// inside `run_guarded`, composing `sibling_matrix(&ta, &tb)`.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn dock_sibling_walk_with(
    a: Address,
    b: Address,
    initial: Matrix,
    parent_of: impl FnMut(Address) -> Option<Address>,
    mut chain_of: impl FnMut(Address, Address) -> (Chain, ChainObject),
    mut run_guarded: impl FnMut(&mut dyn FnMut()) -> bool,
    mut walk: impl FnMut(&mut Matrix, Address, Address),
) -> DockSiblingWalk {
    let c = common_ancestor_with(a, b, parent_of);
    if c.is_null() {
        return DockSiblingWalk::NoCommonAncestor;
    }
    dock_sibling_walk_to(a, b, c, initial, &mut chain_of, &mut run_guarded, &mut walk)
}

/// Walks both legs (`a -> c`, `b -> c`) to a known non-null common ancestor `c` inside `run_guarded` and
/// composes `sibling_matrix(&ta, &tb)`.
fn dock_sibling_walk_to(
    a: Address,
    b: Address,
    c: Address,
    initial: Matrix,
    chain_of: &mut impl FnMut(Address, Address) -> (Chain, ChainObject),
    run_guarded: &mut impl FnMut(&mut dyn FnMut()) -> bool,
    walk: &mut impl FnMut(&mut Matrix, Address, Address),
) -> DockSiblingWalk {
    let (chain_a, found_a) = chain_of(a, c);
    let (chain_b, found_b) = chain_of(b, c);
    let agent = chain_a == Chain::Navigated || chain_b == Chain::Navigated;
    let found = if found_a.object.is_null() { found_b } else { found_a };
    let mut ta = initial;
    let mut tb = IDENTITY;
    let walked = run_guarded(&mut || {
        if a != c {
            walk(&mut ta, a, c);
        }
        if b != c {
            walk(&mut tb, b, c);
        }
    });
    if !walked {
        return DockSiblingWalk::WalkFailed;
    }
    DockSiblingWalk::Composed { sim: sibling_matrix(&ta, &tb), agent, found }
}

/// A dock site's call where `b` is not above `a`: both legs walked up to their first common live ancestor by
/// X4's pathing walk and composed in `b`'s frame (C's ptf_dock_sibling_core). Falls back to `NOT_ANCESTOR` only
/// when no common live ancestor exists.
fn dock_sibling_compose(context: &Context, call: &Call, outcome: &mut Outcome) -> Address {
    let c = common_ancestor(call.a, call.b);
    if c.is_null() {
        return keep_native(context, call, outcome, Outcome::NOT_ANCESTOR, &STATE.counts.not_ancestor);
    }
    let Some(time) = pass_time(context.manager) else {
        return fail(context, call, outcome, c"pass_time");
    };
    let walk = c_api::walk_function();
    let vel_addr = frame_vel(context);
    let vel_in = if call.site >= SITE_AVOID && STATE.mode.get() != Mode::OBSERVE {
        vel_nonzero(vel_addr)
    } else {
        None
    };
    let parent_a = if vel_in.is_some() && call.a != c {
        call.a
            .offset(component::PARENT.offset)
            .read::<Address>()
            .filter(|p| !p.is_null() && *p != c)
    } else {
        None
    };
    let mut pa_mat = IDENTITY;
    let mut tb_mat = IDENTITY;
    let result = dock_sibling_walk_to(
        call.a,
        call.b,
        c,
        matrix_load(call.out),
        &mut chain_to,
        &mut |body| {
            c_api::dock_depth_set(c_api::dock_depth().wrapping_add(1));
            let ok = guard::catch(Filter::Any, || {
                body();
                if let Some(pa) = parent_a {
                    c_api::walk_call(walk, &mut pa_mat, pa, c);
                }
            })
            .is_ok();
            c_api::dock_depth_set(c_api::dock_depth().wrapping_sub(1));
            ok
        },
        &mut |m, from, to| {
            c_api::walk_call(walk, m, from, to);
            if from == call.b {
                tb_mat = *m;
            }
        },
    );
    let DockSiblingWalk::Composed { sim, agent, found } = result else {
        return fail(context, call, outcome, c"dock_walk");
    };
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
    STATE.counts.siblings.fetch_add(1, Ordering::SeqCst);
    let out = divert(call, outcome, &sim, found, time);
    if let Some(mut v) = vel_in {
        if parent_a.is_some() {
            v = rotate_vel(v, &pa_mat);
        }
        if call.b != c {
            v = inv_rotate_vel(v, &tb_mat);
        }
        vel_addr.store_plain::<[f32; 4]>(v);
    }
    out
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

/// Resolves target frame `b`: on `site >= SITE_DOCK`, maps NULL `b` (single-link local transform) to `a`'s
/// live parent via `parent_of`, returning None (`TRIVIAL`) for non-dock sites or root/self-parented components.
fn resolve_target_b_with(
    site: u32,
    a: Address,
    b: Address,
    parent_of: impl FnOnce(Address) -> Option<Address>,
) -> Option<Address> {
    if !b.is_null() {
        return Some(b);
    }
    if site < SITE_DOCK {
        return None;
    }
    let parent = parent_of(a)?;
    if parent.is_null() || parent == a { None } else { Some(parent) }
}

/// One call of a site (C's ptf_call_core): the result X4's caller gets, and what was done in `outcome`.
pub fn call_compose(context: &Context, call: &Call, outcome: &mut Outcome) -> Address {
    let route = is_route(call);
    // A call of the walk's sites from inside a route/dock/avoid site's walk.
    let nested = c_api::dock_depth() != 0;
    if route || nested {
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
    if call.flag & 0xff != 0 || call.a.is_null() || call.a == call.b || call.out.is_null() {
        return keep_native(context, call, outcome, Outcome::TRIVIAL, &STATE.counts.trivial);
    }
    let Some(target_b) = resolve_target_b_with(call.site, call.a, call.b, |link| {
        link.offset(component::PARENT.offset).read::<Address>()
    }) else {
        return keep_native(context, call, outcome, Outcome::TRIVIAL, &STATE.counts.trivial);
    };
    let (chain, found) = chain_read(call.a, target_b);
    let mode = STATE.mode.get();
    if mode == Mode::OBSERVE && !nested {
        STATE.counts.parent_calls.fetch_add(1, Ordering::SeqCst);
        if published_differs(call.a) || published_differs(target_b) {
            STATE.counts.parent_differs.fetch_add(1, Ordering::SeqCst);
        }
    }
    // Route calculator (5..6), dock/steering (7..15), and avoidance (16..18) sites all compose through X4's
    // pathing hierarchy walk so moving Agent ships read the deterministic pathing read bank and non-Agent
    // spans/sibling zones compose up live parents at the pass time rather than the published view cache.
    if call.site >= SITE_ROUTE
        && chain != Chain::NotAncestor
        && (chain == Chain::Ancestor || is_ancestor(call.a, target_b))
    {
        return dock_compose(context, call, target_b, found, chain == Chain::Navigated, outcome);
    }
    if call.site >= SITE_ROUTE {
        return dock_sibling_compose(context, call, outcome);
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

#[cfg(test)]
mod tests {
    use core::ffi::c_void;
    use core::sync::atomic::{AtomicUsize, Ordering as StdOrdering};

    use x4::Address;

    use super::{
        Context, DockSiblingWalk, NativeFn, dock_sibling_walk_with, inv_rotate_vel, native,
        resolve_target_b_with, rotate_vel, sibling_matrix,
    };
    use crate::determinism::navigation::path_transforms::chains_read::{Chain, ChainObject};
    use crate::determinism::navigation::path_transforms::types::{
        AVOID_WALK_PATCHES, AVOID_WALKS, Call, IDENTITY, Matrix, PAGE_BYTES, SITE_AVOID, SITE_CALLS, SITE_DOCK,
        SITE_FORMATION, SITE_ROUTE, SITES, STUBS_BYTES,
    };

    /// All 20 redirected sites have valid `SITE_DOCK`/`SITE_AVOID` indexing, expected call targets (`0x3dde10`
    /// vs `0x3df3f0`), unique names, non-overlapping 5-byte call spans, and fit inside the stubs page.
    #[test]
    fn twenty_sites_have_valid_dock_indexing_and_non_overlapping_pins() {
        assert_eq!(SITES, 20);
        assert_eq!(SITE_CALLS.len(), SITES);
        assert_eq!(SITE_FORMATION, 4);
        assert_eq!(SITE_ROUTE, 5);
        assert_eq!(SITE_DOCK, 7);
        assert_eq!(SITE_AVOID, 16);
        assert_eq!(AVOID_WALKS, 7);
        assert_eq!(AVOID_WALK_PATCHES.len(), AVOID_WALKS);
        // SplineCalculator::Run inline published-parent hops (4..6) each lie within one 16-byte CAS block.
        let expected_route_walks = [0x00ec_0ef2u32, 0x00ec_12e2, 0x00ec_1322];
        for (i, rva) in expected_route_walks.into_iter().enumerate() {
            let patch = &AVOID_WALK_PATCHES[4 + i];
            assert_eq!(patch.rva, rva);
            assert_eq!(patch.rva >> 4, (patch.rva + 11) >> 4);
        }
        const {
            assert!(STUBS_BYTES as usize <= PAGE_BYTES);
            assert!(SITES <= 32);
        }

        let expected_dock_sites = [
            (7usize, "dock_point", 0xec7cfeu32, false),
            (8, "dock_frame", 0xec7e1b, false),
            (9, "dock_path_base", 0xed310b, false),
            (10, "dock_path", 0xed37be, false),
            (11, "undock_path", 0xed4149, false),
            (12, "dock_setup", 0xed4cd8, false),
            (13, "dock_step", 0xed5169, false),
            (14, "big_fight", 0xed0e9e, false),
            (15, "chase", 0xed6a3c, true),
            (16, "avoid_fast", 0xeafa98, true),
            (17, "avoid_agent", 0xeb0193, true),
            (18, "avoid_neighbor", 0xeb0247, true),
            (19, "target_point", 0xa30e32, false),
        ];
        for (idx, name, rva, is_frame) in expected_dock_sites {
            assert!(idx as u32 >= SITE_DOCK);
            assert_eq!(SITE_CALLS[idx].name, name);
            assert_eq!(SITE_CALLS[idx].site.rva, rva);
            assert_eq!(SITE_CALLS[idx].is_frame, is_frame);
            let expected_target = if is_frame { 0x3df3f0 } else { 0x3dde10 };
            assert_eq!(SITE_CALLS[idx].site.target, expected_target);
        }

        // Every pair of sites has distinct names and non-overlapping 5-byte `call rel32` ranges.
        for (i, left) in SITE_CALLS.iter().enumerate() {
            let a = left.site.rva;
            for (j, right) in SITE_CALLS.iter().enumerate().skip(i + 1) {
                assert_ne!(left.name, right.name);
                let b = right.site.rva;
                assert!(a + 5 <= b || b + 5 <= a, "sites {i} and {j} overlap");
            }
        }
    }

    /// Velocity rotation helpers match `0x3df3f0` forward (`R * v`) and inverse (`R^T * v`) conventions.
    #[test]
    fn velocity_rotation_matches_frame_transform_convention() {
        // +90 deg around Z: x' = (0, 1, 0), y' = (-1, 0, 0), z' = (0, 0, 1).
        let rot_z90: Matrix = [
            10.0, 20.0, 30.0, 0.0, // translation (ignored for velocity)
            0.0, 1.0, 0.0, 0.0, // x-axis
            -1.0, 0.0, 0.0, 0.0, // y-axis
            0.0, 0.0, 1.0, 0.0, // z-axis
        ];
        let v = [3.0, 4.0, 5.0, 0.0];
        let fwd = rotate_vel(v, &rot_z90);
        assert_eq!(fwd, [-4.0, 3.0, 5.0, 0.0]);
        let back = inv_rotate_vel(fwd, &rot_z90);
        assert_eq!(back, v);
        assert_eq!(rotate_vel(v, &IDENTITY), v);
        assert_eq!(inv_rotate_vel(v, &IDENTITY), v);
    }

    /// `resolve_target_b_with` resolves `b == NULL` to `a`'s live parent on SteeringBehaviour sites (`>= SITE_DOCK`),
    /// keeps `None` (`TRIVIAL`) on non-dock sites or root/self-parented components, and leaves non-null `b` intact.
    #[test]
    fn null_b_resolves_to_live_parent_on_steering_behaviour_sites() {
        let ship = Address::new(0x3000);
        let zone = Address::new(0x2000);
        let sector = Address::new(0x1000);

        // Non-null b is returned unchanged without consulting parent_of.
        assert_eq!(
            resolve_target_b_with(14, ship, zone, |_| panic!("parent_of not needed")),
            Some(zone)
        );
        // Non-dock site with b == NULL stays None (TRIVIAL).
        assert_eq!(resolve_target_b_with(0, ship, Address::NULL, |_| Some(zone)), None);
        // big_fight (14) and chase (15) with b == NULL resolve to a's live parent.
        assert_eq!(resolve_target_b_with(14, ship, Address::NULL, |_| Some(zone)), Some(zone));
        assert_eq!(resolve_target_b_with(15, ship, Address::NULL, |_| Some(zone)), Some(zone));
        // Root component (NULL parent), self-parent, or unreadable parent stays None (TRIVIAL).
        assert_eq!(resolve_target_b_with(14, sector, Address::NULL, |_| Some(Address::NULL)), None);
        assert_eq!(resolve_target_b_with(15, ship, Address::NULL, |_| Some(ship)), None);
        assert_eq!(resolve_target_b_with(14, ship, Address::NULL, |_| None), None);
    }

    /// `NativeFn::Frame` forwards all 6 arguments verbatim to the `0x3df3f0` target function.
    #[test]
    fn native_frame_forwards_all_six_arguments() {
        static SEEN: [AtomicUsize; 6] = [const { AtomicUsize::new(0) }; 6];
        /// Test stand-in for `0x3df3f0` recording all six arguments.
        extern "C" fn fake_frame(
            a: *mut c_void,
            out: *mut f32,
            vel: *mut f32,
            b: *mut c_void,
            flag: u8,
            include_vel: u8,
        ) {
            SEEN[0].store(a as usize, StdOrdering::SeqCst);
            SEEN[1].store(out as usize, StdOrdering::SeqCst);
            SEEN[2].store(vel as usize, StdOrdering::SeqCst);
            SEEN[3].store(b as usize, StdOrdering::SeqCst);
            SEEN[4].store(usize::from(flag), StdOrdering::SeqCst);
            SEEN[5].store(usize::from(include_vel), StdOrdering::SeqCst);
        }
        /// Unused GetTransformRelativeTo placeholder for test `Context`.
        extern "C" fn unused_gtr(_: *mut c_void, _: *mut f32, _: f64, _: *mut c_void, _: u8) {}

        let call = Call {
            site: 15,
            a: Address::new(0x1110),
            out: Address::new(0x2220),
            b: Address::NULL,
            flag: 0,
        };
        let ctx = Context {
            class: 0,
            tls: Address::NULL,
            native: NativeFn::Frame { func: fake_frame, vel: Address::new(0x3330), include_vel: 1 },
            gtr: unused_gtr,
            manager: Address::NULL,
        };
        assert_eq!(native(&ctx, &call), call.out);
        assert_eq!(SEEN[0].load(StdOrdering::SeqCst), 0x1110);
        assert_eq!(SEEN[1].load(StdOrdering::SeqCst), 0x2220);
        assert_eq!(SEEN[2].load(StdOrdering::SeqCst), 0x3330);
        assert_eq!(SEEN[3].load(StdOrdering::SeqCst), 0);
        assert_eq!(SEEN[4].load(StdOrdering::SeqCst), 0);
        assert_eq!(SEEN[5].load(StdOrdering::SeqCst), 1);
    }

    /// Sibling `SITE_DOCK` call where `a` and `b` share common ancestor `c` (neither is ancestor of the other),
    /// with a `NavigationController` on leg `a` and/or leg `b`: walks both legs under depth tracking and
    /// computes exact `sibling_matrix(&ta, &tb)`.
    #[test]
    fn dock_sibling_walks_both_legs_and_computes_exact_sibling_matrix() {
        let sector = Address::new(0x1000);
        let zone_a = Address::new(0x2000);
        let ship_a = Address::new(0x3000);
        let zone_b = Address::new(0x4000);
        let dock_b = Address::new(0x5000);
        let parent_of = |x: Address| -> Option<Address> {
            match x {
                x if x == ship_a => Some(zone_a),
                x if x == zone_a => Some(sector),
                x if x == dock_b => Some(zone_b),
                x if x == zone_b => Some(sector),
                x if x == sector => Some(Address::NULL),
                _ => None,
            }
        };

        // Non-identity initial transform in `ship_a`'s frame.
        let initial: Matrix = [
            1.0, 2.0, 3.0, 0.0, // translation
            1.0, 0.0, 0.0, 0.0, // x-axis
            0.0, 1.0, 0.0, 0.0, // y-axis
            0.0, 0.0, 1.0, 0.0, // z-axis
        ];

        // Leg `a` translates by (+10, +20, +30) into `sector`; leg `b` rotates +90 deg around Z
        // (x' = (0, 1, 0), y' = (-1, 0, 0), z' = (0, 0, 1)) and translates by (+5, +15, +25) in `sector`.
        let expected_ta: Matrix = [
            11.0, 22.0, 33.0, 0.0, //
            1.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0,
        ];
        let expected_tb: Matrix = [
            5.0, 15.0, 25.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            -1.0, 0.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0,
        ];
        let expected_sim = sibling_matrix(&expected_ta, &expected_tb);

        // Case 1: NavigationController on leg `a`, plain object on leg `b`.
        let depth = core::cell::Cell::new(0u32);
        let mut walked_legs = [(Address::NULL, Address::NULL); 2];
        let mut leg_count = 0usize;
        let result = dock_sibling_walk_with(
            ship_a,
            dock_b,
            initial,
            parent_of,
            |from, to| {
                assert_eq!(to, sector);
                if from == ship_a {
                    (Chain::Navigated, ChainObject::NONE)
                } else {
                    (Chain::Ancestor, ChainObject { object: dock_b, ctrl_vt: 0x1234 })
                }
            },
            |body| {
                depth.set(depth.get() + 1);
                body();
                depth.set(depth.get() - 1);
                true
            },
            |m, from, to| {
                assert_eq!(depth.get(), 1);
                walked_legs[leg_count] = (from, to);
                leg_count += 1;
                if from == ship_a {
                    assert_eq!(*m, initial);
                    *m = expected_ta;
                } else {
                    assert_eq!(from, dock_b);
                    assert_eq!(*m, IDENTITY);
                    *m = expected_tb;
                }
            },
        );
        assert_eq!(depth.get(), 0);
        assert_eq!(leg_count, 2);
        assert_eq!(walked_legs, [(ship_a, sector), (dock_b, sector)]);
        assert_eq!(
            result,
            DockSiblingWalk::Composed {
                sim: expected_sim,
                agent: true,
                found: ChainObject { object: dock_b, ctrl_vt: 0x1234 },
            }
        );
        // Check transformed translation explicitly: d = (6, 7, 8), R_b^T * d = (7, -6, 8).
        assert_eq!([expected_sim[0], expected_sim[1], expected_sim[2]], [7.0, -6.0, 8.0]);

        // Case 2: NavigationController on leg `b` only -> still reports `agent = true`.
        let result_b_nav = dock_sibling_walk_with(
            ship_a,
            dock_b,
            initial,
            parent_of,
            |from, _to| {
                if from == dock_b {
                    (Chain::Navigated, ChainObject::NONE)
                } else {
                    (Chain::Ancestor, ChainObject::NONE)
                }
            },
            |body| {
                body();
                true
            },
            |m, from, _to| {
                if from == ship_a {
                    *m = expected_ta;
                } else {
                    *m = expected_tb;
                }
            },
        );
        assert_eq!(
            result_b_nav,
            DockSiblingWalk::Composed { sim: expected_sim, agent: true, found: ChainObject::NONE }
        );
    }

    /// When `a` and `b` share no common live ancestor (`common_ancestor == NULL`), sibling dock composition
    /// falls back cleanly to `NoCommonAncestor` (`NOT_ANCESTOR`) without running any walk.
    #[test]
    fn dock_sibling_with_no_common_ancestor_falls_back_to_not_ancestor() {
        let a = Address::new(0x1000);
        let b = Address::new(0x2000);
        let mut walks = 0usize;
        let result = dock_sibling_walk_with(
            a,
            b,
            IDENTITY,
            |_| Some(Address::NULL),
            |_, _| panic!("chain_of must not run without a common ancestor"),
            |_| panic!("walk guard must not run without a common ancestor"),
            |_, _, _| walks += 1,
        );
        assert_eq!(result, DockSiblingWalk::NoCommonAncestor);
        assert_eq!(walks, 0);
    }
}
