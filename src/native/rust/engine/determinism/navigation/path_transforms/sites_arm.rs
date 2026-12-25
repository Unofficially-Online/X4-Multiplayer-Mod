//! The stubs' page and the sixteen sites: arming (page, stubs, one rel32 compare-and-swap per site through
//! view_points' view_cas_bytes, outside the patch registry), the per-tick check, the restore at the stop.
use x4::data::{avoidance_cache, component, navigation_agent, spline_calculator};
use x4::patch::{CodePage, CodeWriter};
use x4::{Address, Ordering, OwnCells, gate};

use super::c_api;
use super::gates_count::{gates_sweep, table_allocate};
use super::state::{STATE, stage_set};
use super::types::{
    AVOID_WALK_BYTES, AVOID_WALK_PATCHES, AVOID_WALKS, COMMON_ANCESTOR_RVA, GATE_FORGET, Mode, PAGE_BYTES,
    PART_POSE_RVA, REACH_MARGIN, SITE_CALLS, SITES, SPACE_BOX_RVA, STUB_STRIDE, STUBS_BYTES, SiteTarget,
    WALK_OBJ_RVA,
};

/// The opcode of `call rel32`.
const CALL_OPCODE: u8 = 0xe8;
/// Bytes of `call rel32`.
const CALL_BYTES: usize = 5;
/// `jmp [rip+0]` before a stub's 8-byte target.
const JUMP_HEAD: [u8; 6] = [0xff, 0x25, 0, 0, 0, 0];
/// `int3`, what fills the stubs' room.
const INT3: u8 = 0xcc;
/// The serial pathing join's option bit this module needs (path_options & 1).
const SERIAL_JOIN: u32 = 1;

/// Where a site's call points now.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SiteState {
    /// X4's call of its hierarchy transform.
    Original,
    /// Our stub.
    Ours,
    /// Anything else.
    Foreign,
}

impl SiteState {
    /// C's answer: 0 original, 1 ours, -1 anything else.
    pub fn to_c(self) -> i32 {
        match self {
            Self::Original => 0,
            Self::Ours => 1,
            Self::Foreign => -1,
        }
    }
}

/// The address of site `i`'s call instruction.
fn site_at(i: usize) -> Address {
    x4::image::address(SITE_CALLS[i].site.rva)
}

/// Stub `i`'s address on the page.
fn stub_at(page: CodePage<PAGE_BYTES>, i: usize) -> Address {
    page.address_at(STUB_STRIDE * i as u32).expect("stub inside the page")
}

/// Site `i`'s rel32 to `target` (C's ptf_rel: cut to 32 bits).
fn rel_to(i: usize, target: Address) -> i32 {
    x4::patch::rel32(site_at(i), target) as i32
}

/// Original X4 call target RVA of a site target kind.
pub fn target_rva(target: SiteTarget) -> u32 {
    match target {
        SiteTarget::Hier => component::proposed::function::GET_WORLD_TRANSFORM.rva,
        SiteTarget::Frame => component::proposed::function::FRAME_TRANSFORM.rva,
        SiteTarget::SpaceBox => SPACE_BOX_RVA,
        SiteTarget::PartPose => PART_POSE_RVA,
        SiteTarget::WalkObj => WALK_OBJ_RVA,
        SiteTarget::CommonAncestor => COMMON_ANCESTOR_RVA,
    }
}

/// Original X4 call target of site `i`.
fn site_target(i: usize) -> Address {
    x4::image::address(target_rva(SITE_CALLS[i].target))
}

/// Where site `i`'s call points now; read raw, as X4 runs it (C's ptf_site_state: the original-byte view would
/// show X4's bytes).
pub fn site_state(i: usize) -> SiteState {
    let now = site_at(i).load_plain::<[u8; CALL_BYTES]>();
    if now[0] != CALL_OPCODE {
        return SiteState::Foreign;
    }
    let d = i32::from_le_bytes([now[1], now[2], now[3], now[4]]);
    if d == rel_to(i, site_target(i)) {
        return SiteState::Original;
    }
    if let Some(page) = STATE.page.get()
        && d == rel_to(i, stub_at(page, i))
    {
        return SiteState::Ours;
    }
    SiteState::Foreign
}

/// The stubs' code: int3 over the stubs' room, then stub i at 0x10 * i: `jmp [rip]` to hook i (the caller's
/// return address stays the X4 site's).
fn stubs_write(code: &mut CodeWriter<PAGE_BYTES>) -> bool {
    let mut ok = code.fill_int3(0, STUBS_BYTES);
    for i in 0..SITES {
        ok &= code.jump(STUB_STRIDE * i as u32, c_api::hook_code(i));
    }
    ok
}

/// The stubs' bytes as `stubs_write` puts them on the page (C's ptf_write_code into a buffer).
fn stubs_bytes() -> [u8; STUBS_BYTES as usize] {
    let mut want = [INT3; STUBS_BYTES as usize];
    for i in 0..SITES {
        let at = STUB_STRIDE as usize * i;
        want[at..at + JUMP_HEAD.len()].copy_from_slice(&JUMP_HEAD);
        let target = c_api::hook_code(i).address().value() as u64;
        want[at + JUMP_HEAD.len()..at + JUMP_HEAD.len() + 8].copy_from_slice(&target.to_le_bytes());
    }
    want
}

/// A page near the pathing walk that every site reaches with a rel32, keeping the margin (C's ptf_alloc_page).
fn page_find() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::<PAGE_BYTES>::near(&navigation_agent::proposed::function::PATHING_HIERARCHY_WALK, |page| {
        let start = page.address_at(0).expect("page start");
        (0..SITES).all(|i| {
            let d = x4::patch::rel32(site_at(i), start);
            d > i64::from(i32::MIN) + REACH_MARGIN && d < i64::from(i32::MAX) - REACH_MARGIN
        })
    })
}

/// Site i's call from `expected` to `value`, by a 4-byte compare-and-swap of its rel32 (C's ptf_site_cas).
fn site_swap(i: usize, expected: Address, value: Address) -> bool {
    let e = rel_to(i, expected).to_le_bytes();
    let v = rel_to(i, value).to_le_bytes();
    c_api::view_cas_bytes(SITE_CALLS[i].site.rva + 1, &e, &v)
}

/// Inline live-parent walk hop `i` state (raw memory) (C's ptf_avoid_walk_state).
pub fn avoid_walk_state(i: usize) -> SiteState {
    let p = &AVOID_WALK_PATCHES[i];
    let now = x4::image::address(p.rva).load_plain::<[u8; AVOID_WALK_BYTES]>();
    if now[..p.len] == p.original[..p.len] {
        SiteState::Original
    } else if now[..p.len] == p.patched[..p.len] {
        SiteState::Ours
    } else {
        SiteState::Foreign
    }
}

/// Swap inline walk hop `i` to live parent (`on`) or back to X4's (C's ptf_avoid_walk_cas).
fn avoid_walk_swap(i: usize, on: bool) -> bool {
    let p = &AVOID_WALK_PATCHES[i];
    let (from, to) = if on { (&p.original, &p.patched) } else { (&p.patched, &p.original) };
    c_api::view_cas_bytes_avoid_walk(p.rva, from, to, p.len as u32)
}

/// The functions and code around the sites are X4's studied ones: the hierarchy transform, GetTransformRelativeTo,
/// its twin with a velocity, the pathing walk, the route job, AvoidanceCacheRefresh whole, then the pinned argument
/// setups and pass-time accesses (C's ptf_pinned, in its order).
pub fn pinned() -> bool {
    if !x4::pin_ok(&component::proposed::function::GET_WORLD_TRANSFORM)
        || !x4::pin_ok(&component::proposed::pin::TRANSFORM_RELATIVE_TO_WHOLE)
        || !c_api::live_motion_pinned()
        || !c_api::walk_pinned()
        || !x4::pin_ok(&spline_calculator::function::RUN)
        || !x4::pin_ok(&avoidance_cache::proposed::pin::REFRESH_WHOLE)
    {
        return false;
    }
    (0..c_api::PINS).all(c_api::pin_holds)
}

/// The row window's 'all' option, before arming; after it, an identical rerun is accepted (C's
/// ptf_window_all_arm).
pub fn window_all_arm() -> bool {
    if STATE.installed.is_set() {
        return STATE.rows.window_all.is_set();
    }
    STATE.rows.window_all.set(true);
    true
}

/// The row window [from, to] (0/0 none, at most 600 ticks), before arming; after it, an identical rerun is
/// accepted (C's ptf_window).
pub fn window_set(from: u64, to: u64) -> bool {
    if STATE.installed.is_set() {
        return from == STATE.rows.window_from.get() && to == STATE.rows.window_to.get();
    }
    if to != 0 && (from < 1 || to < from || to - from > super::types::WINDOW_TICKS) {
        return false;
    }
    STATE.rows.window_from.set(from);
    STATE.rows.window_to.set(to);
    true
}

/// The dock rows' option, before arming: the gate table allocated (C's ptf_dock_rows_arm).
pub fn dock_rows_arm() -> bool {
    if STATE.installed.is_set() {
        return STATE.rows.dock_rows.is_set();
    }
    if table_allocate().is_none() {
        return false;
    }
    STATE.rows.dock_rows.set(true);
    true
}

/// Every site back to X4's call where it is still ours; the stage says whether all went back (C's
/// ptf_restore).
pub fn restore() {
    if !STATE.installed.is_set() {
        return;
    }
    STATE.active.swap(0, Ordering::SeqCst);
    for i in 0..SITES {
        if (STATE.done.get() >> i) & 1 != 0
            && site_state(i) == SiteState::Ours
            && let Some(page) = STATE.page.get()
            && site_swap(i, stub_at(page, i), site_target(i))
        {
            STATE.done.set(STATE.done.get() & !(1u32 << i));
        }
    }
    for i in 0..AVOID_WALKS {
        if (STATE.avoid_walks_done.get() >> i) & 1 != 0 {
            let s = avoid_walk_state(i);
            if s == SiteState::Original || (s == SiteState::Ours && avoid_walk_swap(i, false)) {
                STATE.avoid_walks_done.set(STATE.avoid_walks_done.get() & !(1u32 << i));
            }
        }
    }
    if STATE.done.get() == 0 && STATE.avoid_walks_done.get() == 0 {
        STATE.installed.set(false);
        STATE.restored.set(true);
        stage_set(c"restored");
    } else {
        stage_set(c"restore_foreign");
    }
}

/// The gate's state allows arming: a session's boot, before the frames, on the UI thread, with the serial
/// pathing join.
fn arming_allowed(mode: Mode) -> bool {
    (mode == Mode::SIM || mode == Mode::OBSERVE || mode == Mode::ALL || mode == Mode::ALL_OUTSIDE)
        && gate::active()
        && gate::boot_mode() != 0
        && gate::boot_phase() == 0
        && gate::tick() == 0
        && gate::on_frame_thread()
        && c_api::path_installed()
        && c_api::path_options() & SERIAL_JOIN != 0
}

/// gate.path_transforms(mode): UI thread, before the first admitted frame, with the serial pathing join: the
/// stubs written and every site's call pointed at its stub (C's ptf_arm).
pub fn arm(mode: Mode) -> bool {
    if STATE.installed.is_set() {
        // An identical rerun after a loading-UI reload.
        return gate::active() && mode == STATE.mode.get();
    }
    if !arming_allowed(mode) {
        stage_set(c"state");
        return false;
    }
    if (0..SITES).any(|i| site_state(i) != SiteState::Original)
        || (0..AVOID_WALKS).any(|i| avoid_walk_state(i) != SiteState::Original)
    {
        stage_set(c"sites");
        return false;
    }
    if !pinned() {
        stage_set(c"pins");
        return false;
    }
    if STATE.ring.get().is_none() {
        STATE.ring.set(OwnCells::allocate());
    }
    if STATE.ring.get().is_none() {
        stage_set(c"ring");
        return false;
    }
    if STATE.page.get().is_none() {
        STATE.page.set(page_find());
    }
    let Some(page) = STATE.page.get() else {
        stage_set(c"page");
        return false;
    };
    if !page.write(stubs_write) {
        stage_set(c"page");
        return false;
    }
    STATE.mode.set(mode);
    STATE.installed.set(true);
    STATE.restored.set(false);
    STATE.done.set(0);
    STATE.avoid_walks_done.set(0);
    STATE.active.swap(1, Ordering::SeqCst);
    for i in 0..SITES {
        if !site_swap(i, site_target(i), stub_at(page, i)) {
            restore();
            stage_set(c"cas");
            return false;
        }
        STATE.done.set(STATE.done.get() | 1u32 << i);
    }
    if mode != Mode::OBSERVE {
        for i in 0..AVOID_WALKS {
            STATE.avoid_walks_done.set(STATE.avoid_walks_done.get() | 1u32 << i);
            if !avoid_walk_swap(i, true) {
                STATE.avoid_walks_done.set(STATE.avoid_walks_done.get() & !(1u32 << i));
                restore();
                stage_set(c"cas");
                return false;
            }
        }
    }
    stage_set(c"armed");
    true
}

/// Every site's call is our stub, every AvoidanceCacheRefresh walk hop is ours (outside observe), and the
/// page holds the stubs (C's ptf_owned); true when not installed.
pub fn owned() -> bool {
    if !STATE.installed.is_set() {
        return true;
    }
    if (0..SITES).any(|i| site_state(i) != SiteState::Ours) {
        return false;
    }
    if STATE.mode.get() != Mode::OBSERVE
        && (0..AVOID_WALKS).any(|i| avoid_walk_state(i) != SiteState::Ours)
    {
        return false;
    }
    let want = stubs_bytes();
    STATE.page.get().is_some_and(|page| page.holds(0, &want))
}

/// Gate tick (main thread, no pass running): the tick's row count reset, the dock gate sweep, and false (stop
/// 180) on any failure or a changed site (C's ptf_check).
pub fn check() -> bool {
    STATE.counts.tick_rows.swap(0, Ordering::SeqCst);
    let now = gate::tick();
    if STATE.rows.dock_rows.is_set() && now != 0 && now.is_multiple_of(GATE_FORGET) {
        gates_sweep(now);
    }
    if STATE.counts.failures.load(Ordering::SeqCst) != 0 {
        return false;
    }
    if !owned() {
        stage_set(c"site_changed");
        STATE.counts.failures.fetch_add(1, Ordering::SeqCst);
        return false;
    }
    true
}
