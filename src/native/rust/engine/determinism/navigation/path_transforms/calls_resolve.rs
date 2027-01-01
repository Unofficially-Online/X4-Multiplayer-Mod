//! The call of a site: the decision (transforms_compose), then the call's dock row and its window row.
use x4::data::pathing_manager;
use x4::guard::{self, Filter};
use x4::{Address, Ordering, gate};

use super::c_api;
use super::chains_read::{chain_mark, chain_read, ref_read};
use super::rows_write::{CallRow, call_row_write, dock_row_write};
use super::state::STATE;
use super::transforms_compose::{
    Context, NativeFn, call_compose, common_ancestor_compose, part_pose_compose, space_box_compose,
    walk_obj_compose,
};
use super::types::{
    CHAIN_FRAMES, CHAIN_LOOK, Call, MATRIX, Matrix, Outcome, SITE_AVOID, SITE_CALLS, SITE_DOCK,
    SITE_FORMATION, SITE_TARGET_POINT, SITE_WALK, SiteTarget,
};
use crate::perf::pipe_path::reads_probe::{self, Kept, Now};
use crate::perf::pipe_path::update_marks;

/// Outcomes that left the call to X4's view caches (the 'rows_all' window rows them).
fn is_fallback(outcome: Outcome) -> bool {
    outcome == Outcome::OUTSIDE
        || outcome == Outcome::NAV
        || outcome == Outcome::NOT_ANCESTOR
        || outcome == Outcome::FAILURE
}

/// The call falls into the row window: the walk's, the formation's and the dock sites (every site's fallback with 'rows_all'), a
/// tick inside [from, to], and an `out` to show.
fn in_window(call: &Call, outcome: Outcome) -> bool {
    let rows = &STATE.rows;
    let tick = gate::tick();
    (call.site == SITE_FORMATION
        || call.site == SITE_WALK
        || (call.site >= SITE_DOCK && call.site <= SITE_TARGET_POINT)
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
    let probed = reads_probe::open() && context.class == c_api::pass_class() && !call.out.is_null();
    let input = if probed { call.out.load_plain::<Matrix>() } else { [0.0; MATRIX] };
    let result = call_compose(context, call, &mut outcome);
    if probed && outcome == Outcome::DIVERTED {
        reads_probe::keep(&Kept {
            site: call.site,
            a: call.a,
            b: call.b,
            chain: chain_mark(call.a),
            input,
            result: call.out.load_plain::<Matrix>(),
        });
    }
    if call.site >= SITE_DOCK
        && call.site < SITE_AVOID
        && STATE.rows.dock_rows.is_set()
        && !call.out.is_null()
    {
        let out = call.out.load_plain::<Matrix>();
        dock_row_write(call.site, call.a, call.b, &out, context.class, outcome);
    }
    if in_window(call, outcome) {
        window_row_write(call, context.class, outcome);
    }
    // A call from inside another one's walk is a part of that one's answer: whether it is made at all hangs on what this
    // worker has kept (`places_kept`), so it leaves no mark of its own.
    if c_api::dock_depth() == 0 {
        update_marks::read(call.site, call.a, call.b, call.out);
    }
    result
}

/// A kept call of the pass composed once more, as the pass composes it (the frame thread at the pass's join).
pub(crate) fn read_again(kept: &Kept) -> Now {
    let mut out = kept.input;
    let call =
        Call { site: kept.site, a: kept.a, out: Address::new(out.as_mut_ptr() as usize), b: kept.b, flag: 0 };
    let is_frame = SITE_CALLS[kept.site as usize].target == SiteTarget::Frame;
    let context = Context {
        class: c_api::pass_class(),
        tls: x4::tls::x4_block(),
        native: if is_frame {
            NativeFn::Frame { func: c_api::frame_function(), vel: Address::NULL, include_vel: 0 }
        } else {
            NativeFn::Hier(c_api::hier_function())
        },
        gtr: c_api::gtr_function(),
        manager: x4::image::load_global(&pathing_manager::global::INSTANCE),
    };
    let mut outcome = Outcome::OUTSIDE;
    // (an object gone since: no composed answer)
    let read = guard::catch(Filter::Any, || call_compose(&context, &call, &mut outcome)).is_ok();
    let (_, found) = chain_read(kept.a, kept.b);
    let (a, b) = (ref_read(kept.a), ref_read(kept.b));
    Now {
        result: (read && outcome == Outcome::DIVERTED).then_some(out),
        chain: chain_mark(kept.a),
        names: [a.key, u64::from(a.klass), b.key],
        controller: found.ctrl_vt,
    }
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

/// The 6-arg call once more beside X4's own, for a comparison: its answer alone, no count, no row, no mark.
pub(super) fn compose_alone(call: &Call, vel: Address) {
    let context = Context {
        class: c_api::thread_class(),
        tls: x4::tls::x4_block(),
        native: NativeFn::Frame { func: c_api::frame_function(), vel, include_vel: 1 },
        gtr: c_api::gtr_function(),
        manager: x4::image::load_global(&pathing_manager::global::INSTANCE),
    };
    let mut outcome = Outcome::OUTSIDE;
    call_compose(&context, call, &mut outcome);
}

/// Site 22 (`space_box`: `0xe90fd8 -> 0x83b850`) hook body.
pub fn call_from_x4_space_box(site: u32, space: Address, pos: Address) -> i8 {
    let test_tls = STATE.tests.tls.get();
    let tls = if test_tls.is_null() { x4::tls::x4_block() } else { test_tls };
    let manager = x4::image::load_global(&pathing_manager::global::INSTANCE);
    space_box_compose(
        site,
        space,
        pos,
        c_api::thread_class(),
        tls,
        c_api::space_box_function(),
        c_api::gtr_function(),
        manager,
    )
}

/// Site 23 (`part_pose`: `0x74c545 -> 0x74ccb0`) hook body.
pub fn call_from_x4_part_pose(site: u32, comp: Address, part: Address) -> Address {
    let test_tls = STATE.tests.tls.get();
    let tls = if test_tls.is_null() { x4::tls::x4_block() } else { test_tls };
    part_pose_compose(site, comp, part, c_api::thread_class(), tls, c_api::part_pose_function())
}

/// Sites 24..25 (`walk_next_obj`, `walk_next_obj_2`: `0xe8a170`, `0xe8a365 -> 0xf231e0`) hook body.
pub fn call_from_x4_walk_obj(
    site: u32,
    comp: Address,
    out: Address,
    inc_self: u8,
    stop_at: Address,
) -> Address {
    let test_tls = STATE.tests.tls.get();
    let tls = if test_tls.is_null() { x4::tls::x4_block() } else { test_tls };
    let manager = x4::image::load_global(&pathing_manager::global::INSTANCE);
    walk_obj_compose(
        site,
        comp,
        out,
        inc_self,
        stop_at,
        c_api::thread_class(),
        tls,
        c_api::walk_obj_function(),
        manager,
    )
}

/// Sites 26..28 (`fca_between`, `fca_transform`, `fca_space`: `0xe8a520`, `0xe8a94b`, `0xe9487f -> 0x3d8f90`) hook body.
pub fn call_from_x4_common_ancestor(
    site: u32,
    a: Address,
    out: Address,
    b: Address,
    inc_a: u8,
    inc_b: u8,
    stop_at: Address,
) -> Address {
    let test_tls = STATE.tests.tls.get();
    let tls = if test_tls.is_null() { x4::tls::x4_block() } else { test_tls };
    let manager = x4::image::load_global(&pathing_manager::global::INSTANCE);
    common_ancestor_compose(
        site,
        a,
        out,
        b,
        inc_a,
        inc_b,
        stop_at,
        c_api::thread_class(),
        tls,
        c_api::common_ancestor_function(),
        manager,
    )
}
