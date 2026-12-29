//! The stubs' page, the three sites and the view word test: arming (page, stubs, one rel32 compare-and-swap
//! per site and in 'sim' the test's 10 bytes, through view_points' view_cas_bytes; with
//! native_gate_body_pose_refs also pathing's two view word tests), the per-tick check, the restore.
use x4::data::{component, destructible, npc};
use x4::patch::{CodePage, CodeWriter};
use x4::{Address, Ordering, OwnCells, gate};

use super::c_api;
use super::dodge;
use super::state::{STATE, stage_set};
use super::types::{
    ACTIVE_BYTES, ACTIVE_OPCODE, ACTIVE_ORIGINAL, ACTIVE_PATCHED, Mode, NAV_LAYER, NAV_LAYER_BYTES,
    NAV_LAYER_ORIGINAL, NAV_LAYER_PATCHED, NAV_WALK_BYTES, NAV_WALK1, NAV_WALK1_ORIGINAL, NAV_WALK1_PATCHED,
    NAV_WALK2, NAV_WALK2_ORIGINAL, NAV_WALK2_PATCHED, PAGE_BYTES, REACH_MARGIN, REFS_AT, REFS_BYTES,
    REFS_ORIGINAL, REFS_PATCHED, SITE_CALLS, SITES, STUB_STRIDE, STUBS_BYTES,
};

/// The opcode of `call rel32`.
const CALL_OPCODE: u8 = 0xe8;
/// Bytes of `call rel32`.
const CALL_BYTES: usize = 5;
/// `jmp [rip+0]` before a stub's 8-byte target.
const JUMP_HEAD: [u8; 6] = [0xff, 0x25, 0, 0, 0, 0];
/// `int3`, what fills the stubs' room.
const INT3: u8 = 0xcc;

/// Where a site's call (or the view word test) points now.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SiteState {
    /// X4's own.
    Original,
    /// Ours.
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
    x4::image::address(SITE_CALLS[i].rva)
}

/// Stub `i`'s address on the page.
fn stub_at(page: CodePage<PAGE_BYTES>, i: usize) -> Address {
    page.address_at(STUB_STRIDE * i as u32).expect("stub inside the page")
}

/// Site `i`'s rel32 to `target` (C's bpose_rel_at: cut to 32 bits).
pub fn rel_to(i: usize, target: Address) -> i32 {
    x4::patch::rel32(site_at(i), target) as i32
}

/// X4's hierarchy transform (GetWorldTransform), what every site calls.
pub fn hierarchy_transform() -> Address {
    x4::image::address(component::proposed::function::GET_WORLD_TRANSFORM.rva)
}

/// Where site `i`'s call points now; read raw, as X4 runs it (the original-byte view would show X4's bytes).
pub fn site_state_at(i: usize) -> SiteState {
    let now = site_at(i).load_plain::<[u8; CALL_BYTES]>();
    if now[0] != CALL_OPCODE {
        return SiteState::Foreign;
    }
    let d = i32::from_le_bytes([now[1], now[2], now[3], now[4]]);
    if d == rel_to(i, hierarchy_transform()) {
        return SiteState::Original;
    }
    if let Some(page) = STATE.page.get()
        && d == rel_to(i, stub_at(page, i))
    {
        return SiteState::Ours;
    }
    SiteState::Foreign
}

/// Every site alike: that state, Foreign for a mix (C's bpose_site_state).
pub fn site_state() -> SiteState {
    let first = site_state_at(0);
    if (1..SITES).any(|i| site_state_at(i) != first) {
        return SiteState::Foreign;
    }
    first
}

/// The view word test now: X4's bytes, ours, or anything else (raw, opcode included).
pub fn active_state() -> SiteState {
    let at = x4::image::address(npc::proposed::site::GREETING_TEST_VIEW_WORD_TEST.rva - 1);
    let now = at.load_plain::<[u8; ACTIVE_BYTES + 1]>();
    if now[0] != ACTIVE_OPCODE {
        return SiteState::Foreign;
    }
    if now[1..] == ACTIVE_ORIGINAL {
        return SiteState::Original;
    }
    if now[1..] == ACTIVE_PATCHED {
        return SiteState::Ours;
    }
    SiteState::Foreign
}

/// Pathing's two view word tests now: both X4's, both ours, or anything else, a mix included (raw, opcode
/// included) (C's bpose_refs_state).
pub fn refs_state() -> SiteState {
    let mut all: Option<SiteState> = None;
    for rva in REFS_AT {
        let now = x4::image::address(rva - 1).load_plain::<[u8; REFS_BYTES + 1]>();
        let state = if now[0] != ACTIVE_OPCODE {
            SiteState::Foreign
        } else if now[1..] == REFS_ORIGINAL {
            SiteState::Original
        } else if now[1..] == REFS_PATCHED {
            SiteState::Ours
        } else {
            SiteState::Foreign
        };
        if state == SiteState::Foreign || all.is_some_and(|first| first != state) {
            return SiteState::Foreign;
        }
        all = Some(state);
    }
    all.unwrap_or(SiteState::Foreign)
}

/// The stubs' code: int3 over the stubs' room, then stub i at 0x10 * i: `jmp [rip]` to hook i (the caller's
/// return address stays the X4 site's).
fn stubs_write(code: &mut CodeWriter<PAGE_BYTES>) -> bool {
    let mut ok = code.fill_int3(0, STUBS_BYTES);
    for i in 0..=SITES {
        ok &= code.jump(STUB_STRIDE * i as u32, c_api::hook_code(i));
    }
    ok
}

/// The stubs' bytes as `stubs_write` puts them on the page (C's bpose_write_code into a buffer).
fn stubs_bytes() -> [u8; STUBS_BYTES as usize] {
    let mut want = [INT3; STUBS_BYTES as usize];
    for i in 0..=SITES {
        let at = STUB_STRIDE as usize * i;
        want[at..at + JUMP_HEAD.len()].copy_from_slice(&JUMP_HEAD);
        let target = c_api::hook_code(i).address().value() as u64;
        want[at + JUMP_HEAD.len()..at + JUMP_HEAD.len() + 8].copy_from_slice(&target.to_le_bytes());
    }
    want
}

/// A page near CreateBody's site that every site reaches with a rel32, keeping the margin (C's
/// bpose_alloc_page).
fn page_find() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::<PAGE_BYTES>::near(&destructible::proposed::site::CREATE_BODY_VIEW_TRANSFORM_CALL, |page| {
        let start = page.address_at(0).expect("page start");
        (0..SITES).all(|i| {
            let d = x4::patch::rel32(site_at(i), start);
            d > i64::from(i32::MIN) + REACH_MARGIN && d < i64::from(i32::MAX) - REACH_MARGIN
        })
    })
}

/// Site i's call from `expected` to `value`, by a 4-byte compare-and-swap of its rel32 (C's bpose_site_cas).
fn site_swap(i: usize, expected: Address, value: Address) -> bool {
    let e = rel_to(i, expected).to_le_bytes();
    let v = rel_to(i, value).to_le_bytes();
    c_api::view_cas_bytes(SITE_CALLS[i].rva + 1, &e, &v)
}

/// The view word test's 10 bytes from `expected` to `value` by one compare-and-swap.
fn active_swap(expected: &[u8; ACTIVE_BYTES], value: &[u8; ACTIVE_BYTES]) -> bool {
    c_api::view_cas_bytes_active(npc::proposed::site::GREETING_TEST_VIEW_WORD_TEST.rva, expected, value)
}

/// Both pathing tests to ours (`on`) or back to X4's, one compare-and-swap of each test's 10 bytes; false
/// when one failed (every test is tried) (C's bpose_refs_swap).
fn refs_swap(on: bool) -> bool {
    let (expected, value) =
        if on { (&REFS_ORIGINAL, &REFS_PATCHED) } else { (&REFS_PATCHED, &REFS_ORIGINAL) };
    let mut ok = true;
    for rva in REFS_AT {
        ok &= c_api::view_cas_bytes_refs(rva, expected, value);
    }
    ok
}

/// State of a fixed-size inline byte patch at `rva` (raw memory).
fn inline_state<const N: usize>(rva: u32, orig: &[u8; N], pat: &[u8; N]) -> SiteState {
    let now = x4::image::address(rva).load_plain::<[u8; N]>();
    if now == *orig {
        SiteState::Original
    } else if now == *pat {
        SiteState::Ours
    } else {
        SiteState::Foreign
    }
}

/// NavigationController::vfunc33 inline fixes (live zone walk + collision layer): all original, all ours,
/// or Foreign (mix included) (C's bpose_nav_state).
pub fn nav_state() -> SiteState {
    let s1 = inline_state(NAV_WALK1, &NAV_WALK1_ORIGINAL, &NAV_WALK1_PATCHED);
    let s2 = inline_state(NAV_WALK2, &NAV_WALK2_ORIGINAL, &NAV_WALK2_PATCHED);
    let s3 = inline_state(NAV_LAYER, &NAV_LAYER_ORIGINAL, &NAV_LAYER_PATCHED);
    if s1 == s2 && s2 == s3 { s1 } else { SiteState::Foreign }
}

/// Swap NavigationController::vfunc33's three inline fixes to ours (`on`) or back to X4's (C's bpose_nav_swap).
fn nav_swap(on: bool) -> bool {
    let mut ok = true;
    let w1_now = x4::image::address(NAV_WALK1).load_plain::<[u8; NAV_WALK_BYTES]>();
    let (w1_from, w1_want) = if on {
        (&NAV_WALK1_ORIGINAL, &NAV_WALK1_PATCHED)
    } else {
        (&NAV_WALK1_PATCHED, &NAV_WALK1_ORIGINAL)
    };
    if w1_now != *w1_want {
        ok &= c_api::view_cas_bytes_nav_walk(NAV_WALK1, w1_from, w1_want);
    }
    let w2_now = x4::image::address(NAV_WALK2).load_plain::<[u8; NAV_WALK_BYTES]>();
    let (w2_from, w2_want) = if on {
        (&NAV_WALK2_ORIGINAL, &NAV_WALK2_PATCHED)
    } else {
        (&NAV_WALK2_PATCHED, &NAV_WALK2_ORIGINAL)
    };
    if w2_now != *w2_want {
        ok &= c_api::view_cas_bytes_nav_walk(NAV_WALK2, w2_from, w2_want);
    }
    let l_now = x4::image::address(NAV_LAYER).load_plain::<[u8; NAV_LAYER_BYTES]>();
    let (l_from, l_want) = if on {
        (&NAV_LAYER_ORIGINAL, &NAV_LAYER_PATCHED)
    } else {
        (&NAV_LAYER_PATCHED, &NAV_LAYER_ORIGINAL)
    };
    if l_now != *l_want {
        ok &= c_api::view_cas_bytes(NAV_LAYER, l_from, l_want);
    }
    ok
}

/// The code around the sites is X4's studied one: each site's pins in C's order, then the hierarchy transform
/// and GetTransformRelativeTo (C's bpose_pinned).
pub fn pinned() -> bool {
    if !SITE_CALLS.iter().all(|call| call.pins.iter().copied().all(x4::pin_ok)) {
        return false;
    }
    c_api::extra_pins()
        && x4::pin_ok(&component::proposed::function::GET_WORLD_TRANSFORM)
        && x4::pin_ok(&component::proposed::pin::TRANSFORM_RELATIVE_TO_WHOLE)
}

/// Every site of ours back to X4's call and the view word test back to X4's; a site someone else changed is left
/// (stage restore_foreign, the rest restored) (C's bpose_restore).
pub fn restore() {
    if !STATE.installed.is_set() {
        return;
    }
    STATE.active.swap(0, Ordering::SeqCst);
    let mut all = true;
    for i in 0..SITES {
        match site_state_at(i) {
            SiteState::Ours => {
                let page = STATE.page.get().expect("a site of ours has its page");
                if !site_swap(i, stub_at(page, i), hierarchy_transform()) {
                    all = false;
                }
            }
            SiteState::Original => {}
            SiteState::Foreign => all = false,
        }
    }
    if STATE.active_done.is_set() {
        let state = active_state();
        if state == SiteState::Original
            || (state == SiteState::Ours && active_swap(&ACTIVE_PATCHED, &ACTIVE_ORIGINAL))
        {
            STATE.active_done.set(false);
        } else {
            all = false;
        }
    }
    all &= c_api::dock_restore();
    all &= dodge::restore();
    if STATE.refs_done.is_set() {
        let state = refs_state();
        if state == SiteState::Original || (state == SiteState::Ours && refs_swap(false)) {
            STATE.refs_done.set(false);
        } else {
            all = false;
        }
    }
    if STATE.nav_done.is_set() {
        if nav_swap(false) && nav_state() == SiteState::Original {
            STATE.nav_done.set(false);
        } else {
            all = false;
        }
    }
    if all {
        STATE.done.set(false);
        STATE.installed.set(false);
        STATE.restored.set(true);
        stage_set(c"restored");
    } else {
        stage_set(c"restore_foreign");
    }
}

/// The gate's state allows arming: a known mode, a session's boot before the frames, on the UI thread.
fn arming_allowed(mode: Mode) -> bool {
    (mode == Mode::SIM || mode == Mode::OBSERVE)
        && gate::active()
        && gate::boot_mode() != 0
        && gate::boot_phase() == 0
        && gate::tick() == 0
        && gate::on_frame_thread()
}

/// The stubs page: allocated once, written in one write session (read-write, the stubs, execute-read, flush).
fn page_ready() -> Option<CodePage<PAGE_BYTES>> {
    if STATE.page.get().is_none() {
        STATE.page.set(page_find());
    }
    let page = STATE.page.get()?;
    page.write(stubs_write).then_some(page)
}

/// gate.body_pose(mode): the UI thread (MoveWorker), before the first admitted frame; every site or none, and in
/// 'sim' the view word test too (C's bpose_arm).
pub fn arm(mode: Mode) -> bool {
    if STATE.installed.is_set() {
        // An identical rerun after a loading-UI reload.
        return gate::active() && mode == STATE.mode.get();
    }
    if !arming_allowed(mode) {
        stage_set(c"state");
        return false;
    }
    if site_state() != SiteState::Original
        || active_state() != SiteState::Original
        || c_api::dock_state() != 0
        || nav_state() != SiteState::Original
        || (STATE.refs.is_set() && refs_state() != SiteState::Original)
        || (STATE.refs.is_set() && dodge::dead_state() != SiteState::Original)
    {
        stage_set(c"site");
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
    let Some(page) = page_ready() else {
        stage_set(c"page");
        return false;
    };
    if !c_api::dock_code() {
        stage_set(c"page");
        return false;
    }
    c_api::dock_reset();
    STATE.mode.set(mode);
    STATE.installed.set(true);
    STATE.restored.set(false);
    STATE.done.set(false);
    STATE.active_done.set(false);
    STATE.nav_done.set(false);
    STATE.active.swap(1, Ordering::SeqCst);
    for i in 0..SITES {
        if !site_swap(i, hierarchy_transform(), stub_at(page, i)) {
            restore();
            stage_set(c"cas");
            return false;
        }
    }
    STATE.done.set(true);
    if mode == Mode::SIM {
        // First: the original-byte view shows X4's bytes from the swap on.
        STATE.active_done.set(true);
        if !active_swap(&ACTIVE_ORIGINAL, &ACTIVE_PATCHED) {
            STATE.active_done.set(false);
            restore();
            stage_set(c"cas");
            return false;
        }
        if !c_api::dock_install() {
            restore();
            stage_set(c"dock_cas");
            return false;
        }
        // First: the original-byte view shows X4's bytes from the swap on.
        STATE.nav_done.set(true);
        if !nav_swap(true) {
            if nav_state() == SiteState::Original {
                STATE.nav_done.set(false);
            }
            restore();
            stage_set(c"nav_cas");
            return false;
        }
        if STATE.refs.is_set() {
            // First, as above.
            STATE.refs_done.set(true);
            if !refs_swap(true) {
                if refs_state() == SiteState::Original {
                    STATE.refs_done.set(false);
                }
                restore();
                stage_set(c"refs_cas");
                return false;
            }
            if !dodge::dead_set() {
                restore();
                stage_set(c"dodge_cas");
                return false;
            }
        }
    }
    stage_set(c"armed");
    dodge::install();
    true
}

/// Every site's call is our stub, in 'sim' the view word test is ours (and pathing's two when swapped), and
/// the page holds the stubs (C's bpose_owned); true when not installed.
pub fn owned() -> bool {
    if !STATE.installed.is_set() {
        return true;
    }
    if site_state() != SiteState::Ours
        || (STATE.mode.get() == Mode::SIM
            && (active_state() != SiteState::Ours
                || c_api::dock_state() != 1
                || nav_state() != SiteState::Ours))
    {
        return false;
    }
    if STATE.refs_done.is_set() && refs_state() != SiteState::Ours {
        return false;
    }
    if !dodge::owned() {
        return false;
    }
    let want = stubs_bytes();
    STATE.page.get().is_some_and(|page| page.holds(0, &want))
}

/// Gate tick (main thread, no frame running): the tick's row count reset, and false (stop 181) on any failure or
/// a changed site (C's bpose_check).
pub fn check() -> bool {
    STATE.counts.tick_rows.swap(0, Ordering::SeqCst);
    dodge::drain();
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
