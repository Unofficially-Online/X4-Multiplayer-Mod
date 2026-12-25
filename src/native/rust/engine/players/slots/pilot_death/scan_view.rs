//! Every player's signal leak scan judged in deterministic fixed optics (native_gate_pilot_scan_own_view, default on).
//! X4's scan routine (run for every player, scan.rs) ends a leak's checks with the leak's place on the screen: its
//! projection through this PC's camera (which depends on this PC's aspect ratio, e.g. 21:9 vs 16:9, and during the
//! simulation is player 1's view on every PC), followed by a read of this PC's local `g_viewport_width` and
//! `g_viewport_height` 33 bytes later (`site + 0x21`). Both caused `SignalUnlockFinished` desyncs across aspect
//! ratios and failed player 2..N's scans. The routine's call of the projection goes to `project` through a stub on
//! the slots' near page: for Player 1 (`scope_slot()` 0 or 1) and slots 2..N alike (whenever `out` is non-null),
//! the answer comes from the leak's position in that player's own view frame (`FRAME_FROM_OUT` past `out`) with
//! fixed 16:9 optics equal on every PC; `by=pc` remains only as a null-`out` / out-of-range fallback. In the same
//! thread freeze, the 13-byte viewport load at `site + 0x21` is patched to fixed `1024x1024` (`mov r8d, 1024; nop`
//! and `mov ecx, 1024; nop`), with every frozen thread's RIP verified outside both `site..site+5` and
//! `vp_site..vp_site+13`. Both sites are restored together in `restore()`. Status: scanview=installed/by slot/by pc
//! scanview_why=..
use core::ffi::c_int;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::thread::{CONTROL, sleep};
use x4::{Address, Row, image};

use super::c_api;
use super::entry_sites::PAGE_BYTES;
use super::numbers::{PVEHK_SCAN_VIEW_PROJECT, PVEHK_SCAN_VIEW_SITE, PVEHK_SCAN_VIEW_STUB};
use super::types::{PLAYER_SLOTS, SCAN_POSTS};

/// The bytes of the re-pointed `call rel32` (x86).
const CALL_BYTES: usize = 5;
/// Offset past `PVEHK_SCAN_VIEW_SITE` to X4's local `g_viewport_width`/`g_viewport_height` loads
/// (`0x71d6cf` on 9.00, `0x71d7ef` on 634655).
const VP_FROM_SITE: usize = 0x21;
/// Length of `mov r8d, [rip+disp32]` (7B) + `mov ecx, [rip+disp32]` (6B) at `site + VP_FROM_SITE`.
const VP_BYTES: usize = 13;
/// Deterministic viewport replacement: `mov r8d, 1024; nop` (7B) + `mov ecx, 1024; nop` (6B).
const VP_PATCH: [u8; VP_BYTES] = [
    0x41, 0xb8, 0x00, 0x04, 0x00, 0x00, 0x90, // mov r8d, 1024; nop
    0xb9, 0x00, 0x04, 0x00, 0x00, 0x90, // mov ecx, 1024; nop
];
/// The stub's room on the page: `int3` over it before the jump.
const STUB_ROOM: u32 = 0x20;
/// The leak's position in the scanning player's view frame (x, y, z; z the depth ahead) in the routine's own frame:
/// this many bytes past the out pair it passes to the projection (both slots pinned with the routine's body).
const FRAME_FROM_OUT: usize = 0xb0;
/// The fixed optics' vertical half-angle tangent: tan(35 degrees), a 70-degree vertical field of view.
const TAN_Y: f32 = 0.700_207_5;
/// The fixed optics' horizontal half-angle tangent: TAN_Y at 16:9.
const TAN_X: f32 = TAN_Y * 16.0 / 9.0;
/// The answer for a point not ahead: far off the screen.
const AWAY: f32 = 1.0e6;
/// Tries of a switch while a frozen thread stands inside either patched site.
const SWITCH_TRIES: usize = 8;
/// The thousandths the rows show a screen position in.
const MILLI: f64 = 1000.0;

/// Who answered the last projection: none yet.
const BY_NONE: u32 = 0;
/// ...the scanning slot's own view.
const BY_SLOT: u32 = 1;
/// ...X4's call (this PC's camera).
const BY_PC: u32 = 2;

/// The setting (gate.pilot_death's third argument).
static ON: AtomicBool = AtomicBool::new(false);
/// Both sites re-pointed/patched.
static INSTALLED: AtomicBool = AtomicBool::new(false);
/// Why the last install or restore ended as it did: an index of WHYS.
static WHY: AtomicU32 = AtomicU32::new(0);
/// The reasons the status row shows (WHY's values).
const WHYS: [&str; 14] = [
    "none", "ok", "off", "no_scan", "pin", "bytes", "vp_bytes", "no_page", "reach", "stub", "freeze", "held",
    "write", "busy",
];
/// The last reason, restored.
const RESTORED: &str = "restored";
/// X4's five bytes at the call site (in the low bytes).
static SAVED: AtomicU64 = AtomicU64::new(0);
/// The five bytes written at the call site.
static PATCHED: AtomicU64 = AtomicU64::new(0);
/// X4's 13 bytes at `site + VP_FROM_SITE` (bytes 0..8 in LO, bytes 8..13 in low 5 bytes of HI).
static VP_SAVED_LO: AtomicU64 = AtomicU64::new(0);
/// See VP_SAVED_LO.
static VP_SAVED_HI: AtomicU64 = AtomicU64::new(0);
/// Projections answered from deterministic fixed optics.
static ANSWERS_SLOT: AtomicU64 = AtomicU64::new(0);
/// Projections X4's call answered (fallback only).
static ANSWERS_PC: AtomicU64 = AtomicU64::new(0);
/// The last answer's x and y (f32 bits) and who gave it.
static LAST_X: AtomicU32 = AtomicU32::new(0);
/// See LAST_X.
static LAST_Y: AtomicU32 = AtomicU32::new(0);
/// See LAST_X: BY_NONE, BY_SLOT or BY_PC.
static LAST_BY: AtomicU32 = AtomicU32::new(BY_NONE);

/// X4's projection as the routine calls it: (camera, out pair, point) -> the out pair.
type Project = extern "C" fn(Address, Address, Address) -> Address;

/// The setting, before the module's first pass installs its sites.
pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Every player (Player 1: scope 0 or 1, and slots 2..N) uses deterministic fixed optics; only out-of-range slots
/// (or a null `out`) fall back to X4's call.
pub fn by_slot(k: u32) -> bool {
    k <= PLAYER_SLOTS
}

/// The magnitude of `v` (the tests' screen edge).
#[cfg(test)]
fn magnitude(v: f32) -> f32 {
    if v < 0.0 { -v } else { v }
}

/// The position on the screen (x, y from the centre, 1 at an edge) of a point at `x, y, z` of a view's frame (z the
/// depth ahead), through the fixed optics; a point not ahead is far off.
pub fn screen(x: f32, y: f32, z: f32) -> [f32; 2] {
    if z.is_nan() || z <= 0.0 {
        return [AWAY, AWAY];
    }
    [x / (z * TAN_X), y / (z * TAN_Y)]
}

/// Inside the screen's edges (the routine's own thresholds then narrow it; the tests' measure).
#[cfg(test)]
fn on_screen(p: [f32; 2]) -> bool {
    magnitude(p[0]) < 1.0 && magnitude(p[1]) < 1.0
}

/// The routine's call of the projection, re-pointed here through the stub.
pub extern "C" fn project(camera: Address, out: Address, point: Address) -> Address {
    if by_slot(c_api::scope_slot()) && !out.is_null() {
        let [x, y, z, _] = out.offset(FRAME_FROM_OUT).load_plain::<[f32; 4]>();
        let p = screen(x, y, z);
        out.store_plain([p[0], p[1], 0.0f32, 0.0f32]);
        ANSWERS_SLOT.fetch_add(1, Ordering::Relaxed);
        note(p, BY_SLOT);
        return out;
    }
    let entry = image::address_in(c_api::native_base(), PVEHK_SCAN_VIEW_PROJECT);
    let native: Project = entry.as_c_fn().expect("scan view projection");
    let answer = native(camera, out, point);
    ANSWERS_PC.fetch_add(1, Ordering::Relaxed);
    if !answer.is_null() {
        note(answer.load_plain::<[f32; 2]>(), BY_PC);
    }
    answer
}

/// Keep the last answer for the rows.
fn note(p: [f32; 2], by: u32) {
    LAST_X.store(p[0].to_bits(), Ordering::Relaxed);
    LAST_Y.store(p[1].to_bits(), Ordering::Relaxed);
    LAST_BY.store(by, Ordering::Relaxed);
}

/// Every answer so far (a run's rows compare it before and after).
pub fn answers() -> u64 {
    ANSWERS_SLOT.load(Ordering::Relaxed) + ANSWERS_PC.load(Ordering::Relaxed)
}

/// The rows' part for a run: ' screen=<x>,<y> by=slot|pc' (thousandths, 1000 at an edge) when the run reached the
/// projection (`answered`), ' screen=none' when it did not.
pub fn row_part(row: &mut Row<'_>, answered: bool) {
    let by = LAST_BY.load(Ordering::Relaxed);
    if !answered || by == BY_NONE {
        row.append_text(" screen=none");
        return;
    }
    let x = f64::from(f32::from_bits(LAST_X.load(Ordering::Relaxed))) * MILLI;
    let y = f64::from(f32::from_bits(LAST_Y.load(Ordering::Relaxed))) * MILLI;
    row.append_text(" screen=").append_i64(x4::float::to_i64_c(x));
    row.append_text(",").append_i64(x4::float::to_i64_c(y));
    row.append_text(if by == BY_SLOT { " by=slot" } else { " by=pc" });
}

/// The status row's part: ' scanview=<installed>/<by slot>/<by pc> scanview_why=<why>'.
pub fn status(row: &mut Row<'_>) {
    row.append_text(" scanview=").append_int(c_int::from(INSTALLED.load(Ordering::Relaxed)));
    row.append_text("/").append_u64(ANSWERS_SLOT.load(Ordering::Relaxed));
    row.append_text("/").append_u64(ANSWERS_PC.load(Ordering::Relaxed));
    row.append_text(" scanview_why=").append_text(why());
}

/// Why the last install or restore ended as it did.
fn why() -> &'static str {
    let i = WHY.load(Ordering::Relaxed) as usize;
    if i == WHYS.len() { RESTORED } else { WHYS.get(i).copied().unwrap_or("?") }
}

/// Keep `why` (one of WHYS, or RESTORED) for the status row.
fn set_why(why: &'static str) {
    let i = WHYS.iter().position(|&w| w == why).unwrap_or(WHYS.len());
    WHY.store(u32::try_from(i).unwrap_or(0), Ordering::Relaxed);
}

/// Five bytes in the low bytes of a u64.
fn pack(bytes: [u8; CALL_BYTES]) -> u64 {
    let mut word = [0u8; 8];
    word[..CALL_BYTES].copy_from_slice(&bytes);
    u64::from_le_bytes(word)
}

/// The low five bytes of a u64.
fn unpack(word: u64) -> [u8; CALL_BYTES] {
    let bytes = word.to_le_bytes();
    [bytes[0], bytes[1], bytes[2], bytes[3], bytes[4]]
}

/// Thirteen viewport bytes packed into two u64s (bytes 0..8 in lo, bytes 8..13 in low 5 bytes of hi).
fn pack_vp(bytes: [u8; VP_BYTES]) -> (u64, u64) {
    let mut lo = [0u8; 8];
    lo.copy_from_slice(&bytes[..8]);
    let mut hi = [0u8; 8];
    hi[..5].copy_from_slice(&bytes[8..]);
    (u64::from_le_bytes(lo), u64::from_le_bytes(hi))
}

/// Unpack thirteen viewport bytes from two u64s.
fn unpack_vp(lo: u64, hi: u64) -> [u8; VP_BYTES] {
    let lo_b = lo.to_le_bytes();
    let hi_b = hi.to_le_bytes();
    let mut out = [0u8; VP_BYTES];
    out[..8].copy_from_slice(&lo_b);
    out[8..].copy_from_slice(&hi_b[..5]);
    out
}

/// Whether the 13 bytes at `site + VP_FROM_SITE` are X4's consecutive RIP-relative viewport width/height loads:
/// `44 8b 05 <disp32>` (`mov r8d, [rip+disp32]`, 7B) followed by `8b 0d <disp32>` (`mov ecx, [rip+disp32]`, 6B),
/// where the second RIP-relative target sits 4 bytes past the first (`target_h == target_w + 4`).
fn valid_vp_bytes(orig: [u8; VP_BYTES]) -> bool {
    if orig[0..3] != [0x44, 0x8b, 0x05] || orig[7..9] != [0x8b, 0x0d] {
        return false;
    }
    let disp_w = i32::from_le_bytes([orig[3], orig[4], orig[5], orig[6]]);
    let disp_h = i32::from_le_bytes([orig[9], orig[10], orig[11], orig[12]]);
    let target_w = 7i64 + i64::from(disp_w);
    let target_h = 13i64 + i64::from(disp_h);
    target_h == target_w + 4
}

/// Whether `rip` falls inside either patched site (`site..site+5` or `vp_site..vp_site+13`).
fn rip_in_sites(rip: u64, call_start: u64, vp_start: u64) -> bool {
    let in_call = rip >= call_start && rip < call_start + CALL_BYTES as u64;
    let in_vp = rip >= vp_start && rip < vp_start + VP_BYTES as u64;
    in_call || in_vp
}

/// After the scan's entry and its posts (the body's pin is checked before the posts change it).
pub fn install() {
    if INSTALLED.load(Ordering::Relaxed) {
        return;
    }
    match try_install() {
        Ok(()) => {
            INSTALLED.store(true, Ordering::Relaxed);
            set_why("ok");
        }
        Err(why) => set_why(why),
    }
}

/// The checks, the stub, then both sites (projection call + viewport loads) in one freeze.
fn try_install() -> Result<(), &'static str> {
    if !ON.load(Ordering::Relaxed) {
        return Err("off");
    }
    if c_api::scan_installed() == 0 {
        return Err("no_scan");
    }
    let posts = c_int::try_from(SCAN_POSTS).unwrap_or(c_int::MAX);
    if c_api::scan_body_pinned() == 0 && c_api::scan_posts_installed() != posts {
        return Err("pin");
    }
    let base = c_api::native_base();
    let site = image::address_in(base, PVEHK_SCAN_VIEW_SITE);
    let to_x4 = patch::rel32(site, image::address_in(base, PVEHK_SCAN_VIEW_PROJECT));
    let original = patch::call_bytes(to_x4);
    if i32::try_from(to_x4).is_err() || site.load_plain::<[u8; CALL_BYTES]>() != original {
        return Err("bytes");
    }
    let vp_site = site.offset(VP_FROM_SITE);
    let vp_original = vp_site.load_plain::<[u8; VP_BYTES]>();
    if !valid_vp_bytes(vp_original) {
        return Err("vp_bytes");
    }
    let Some(page) = CodePage::<PAGE_BYTES>::from_c(c_api::page().as_c()) else {
        return Err("no_page");
    };
    let to_stub = patch::rel32(site, c_api::page().offset(PVEHK_SCAN_VIEW_STUB as usize));
    if i32::try_from(to_stub).is_err() {
        return Err("reach");
    }
    let hook = Code::of::<Project>(project);
    if !page.write_executable(|out| {
        out.fill_int3(PVEHK_SCAN_VIEW_STUB, STUB_ROOM) && out.jump(PVEHK_SCAN_VIEW_STUB, hook)
    }) {
        return Err("stub");
    }
    let patched = patch::call_bytes(to_stub);
    switch(site, original, patched, vp_site, vp_original, VP_PATCH)?;
    SAVED.store(pack(original), Ordering::Relaxed);
    PATCHED.store(pack(patched), Ordering::Relaxed);
    let (vp_lo, vp_hi) = pack_vp(vp_original);
    VP_SAVED_LO.store(vp_lo, Ordering::Relaxed);
    VP_SAVED_HI.store(vp_hi, Ordering::Relaxed);
    Ok(())
}

/// Switch both sites (`site` and `vp_site`) atomically in one thread freeze, verifying no frozen thread has RIP
/// inside either `site..site+5` or `vp_site..vp_site+13`.
fn switch(
    site: Address,
    from_call: [u8; CALL_BYTES],
    to_call: [u8; CALL_BYTES],
    vp_site: Address,
    from_vp: [u8; VP_BYTES],
    to_vp: [u8; VP_BYTES],
) -> Result<(), &'static str> {
    let call_start = site.value() as u64;
    let vp_start = vp_site.value() as u64;
    for _ in 0..SWITCH_TRIES {
        let Some(frozen) = patch::freeze() else {
            return Err("freeze");
        };
        if !frozen
            .threads()
            .all(|(t, _)| t.context(CONTROL).is_some_and(|c| !rip_in_sites(c.rip(), call_start, vp_start)))
        {
            frozen.thaw();
            sleep(1);
            continue;
        }
        let result = if site.load_plain::<[u8; CALL_BYTES]>() != from_call
            || vp_site.load_plain::<[u8; VP_BYTES]>() != from_vp
        {
            Err("held")
        } else if !patch::write_code_checked(site, &to_call) {
            Err("write")
        } else if !patch::write_code_checked(vp_site, &to_vp) {
            let _ = patch::write_code_checked(site, &from_call);
            Err("write")
        } else {
            Ok(())
        };
        frozen.thaw();
        return result;
    }
    Err("busy")
}

/// At the stop, before the posts go back: both X4's call and its 13 viewport bytes back (in one freeze); the next
/// arming tries again.
pub fn restore() {
    if !INSTALLED.load(Ordering::Relaxed) {
        return;
    }
    let site = image::address_in(c_api::native_base(), PVEHK_SCAN_VIEW_SITE);
    let vp_site = site.offset(VP_FROM_SITE);
    let (saved, patched) = (unpack(SAVED.load(Ordering::Relaxed)), unpack(PATCHED.load(Ordering::Relaxed)));
    let vp_saved = unpack_vp(VP_SAVED_LO.load(Ordering::Relaxed), VP_SAVED_HI.load(Ordering::Relaxed));
    match switch(site, patched, saved, vp_site, VP_PATCH, vp_saved) {
        Ok(()) => {
            INSTALLED.store(false, Ordering::Relaxed);
            set_why(RESTORED);
        }
        Err(why) => set_why(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Player 1 (scope 0 or 1) and slots 2..N all use deterministic fixed optics; only out-of-range slots fall back.
    #[test]
    fn all_player_slots_use_fixed_optics() {
        assert!(by_slot(0) && by_slot(1));
        assert!(by_slot(2) && by_slot(PLAYER_SLOTS));
        assert!(!by_slot(PLAYER_SLOTS + 1));
    }

    /// A leak centred 15 m ahead is on the screen; one past an edge is not; one behind the eye never is.
    #[test]
    fn the_centre_passes_and_the_edge_fails() {
        let centre = screen(0.0, 0.0, 15.0);
        assert!(centre[0].to_bits() == 0 && centre[1].to_bits() == 0 && on_screen(centre));
        let near_centre = screen(1.0, -1.0, 15.0);
        assert!(on_screen(near_centre));
        // 15 m ahead: past the side edge at 15 * TAN_X (18.7 m), past the top at 15 * TAN_Y (10.5 m).
        assert!(!on_screen(screen(20.0, 0.0, 15.0)) && !on_screen(screen(-20.0, 0.0, 15.0)));
        assert!(!on_screen(screen(0.0, 11.0, 15.0)) && !on_screen(screen(0.0, -11.0, 15.0)));
        assert!(on_screen(screen(18.0, 0.0, 15.0)) && on_screen(screen(0.0, 10.0, 15.0)));
        // Behind or beside the eye: far off.
        assert!(!on_screen(screen(0.0, 0.0, -15.0)) && !on_screen(screen(0.0, 0.0, 0.0)));
        assert!(!on_screen(screen(0.0, 0.0, f32::NAN)));
    }

    /// Fixed optics only: the same point gives the same bits whatever this PC's camera or window.
    #[test]
    fn the_answer_is_the_same_on_every_pc() {
        let a = screen(3.25, -1.5, 15.0);
        let b = screen(3.25, -1.5, 15.0);
        assert!(a[0].to_bits() == b[0].to_bits() && a[1].to_bits() == b[1].to_bits());
        assert!(magnitude(a[0] - 3.25 / (15.0 * TAN_X)) < 1.0e-6);
    }

    /// The saved and patched call bytes survive their packing.
    #[test]
    fn the_five_bytes_round_trip() {
        let bytes = [0xe8, 0x12, 0x34, 0x56, 0x78];
        assert!(unpack(pack(bytes)) == bytes);
    }

    /// The 13-byte viewport validator accepts X4 9.00 and 634655 bytes, rejects wrong opcodes or non-consecutive
    /// globals, and the 13-byte packer + RIP guard round-trip cleanly.
    #[test]
    fn viewport_validator_patch_and_packing() {
        // Exact bytes from X4.exe 9.00 at 0x71d6cf (site 0x71d6ae + 0x21).
        let x4_900: [u8; VP_BYTES] = [
            0x44, 0x8b, 0x05, 0x5e, 0x2b, 0x3c, 0x06, // mov r8d, [rip+0x063c2b5e]
            0x8b, 0x0d, 0x5c, 0x2b, 0x3c, 0x06, // mov ecx, [rip+0x063c2b5c]
        ];
        // Exact bytes from X4.exe 634655 at 0x71d7ef (site 0x71d7ce + 0x21).
        let x4_634655: [u8; VP_BYTES] = [
            0x44, 0x8b, 0x05, 0x3e, 0x2a, 0x3c, 0x06, // mov r8d, [rip+0x063c2a3e]
            0x8b, 0x0d, 0x3c, 0x2a, 0x3c, 0x06, // mov ecx, [rip+0x063c2a3c]
        ];
        assert!(valid_vp_bytes(x4_900));
        assert!(valid_vp_bytes(x4_634655));

        // Wrong opcode in either instruction is rejected.
        let mut bad_op1 = x4_900;
        bad_op1[0] = 0x45;
        assert!(!valid_vp_bytes(bad_op1));
        let mut bad_op2 = x4_900;
        bad_op2[8] = 0x05;
        assert!(!valid_vp_bytes(bad_op2));

        // Non-consecutive RIP targets (target_h != target_w + 4) are rejected.
        let mut bad_gap = x4_900;
        bad_gap[9] = 0x60;
        assert!(!valid_vp_bytes(bad_gap));

        // Patched bytes themselves must not validate as original X4 bytes.
        assert!(!valid_vp_bytes(VP_PATCH));
        assert_eq!(VP_PATCH[..7], [0x41, 0xb8, 0x00, 0x04, 0x00, 0x00, 0x90]);
        assert_eq!(VP_PATCH[7..], [0xb9, 0x00, 0x04, 0x00, 0x00, 0x90]);

        // 13-byte pack/unpack round-trips cleanly.
        let (lo, hi) = pack_vp(x4_900);
        assert_eq!(unpack_vp(lo, hi), x4_900);
        let (lo2, hi2) = pack_vp(x4_634655);
        assert_eq!(unpack_vp(lo2, hi2), x4_634655);

        // RIP guard covers both site..site+5 and vp_site..vp_site+13, and excludes outside addresses.
        let call_start = 0x71d6aeu64;
        let vp_start = call_start + VP_FROM_SITE as u64;
        assert!(!rip_in_sites(call_start - 1, call_start, vp_start));
        assert!(rip_in_sites(call_start, call_start, vp_start));
        assert!(rip_in_sites(call_start + 4, call_start, vp_start));
        assert!(!rip_in_sites(call_start + 5, call_start, vp_start));
        assert!(!rip_in_sites(vp_start - 1, call_start, vp_start));
        assert!(rip_in_sites(vp_start, call_start, vp_start));
        assert!(rip_in_sites(vp_start + 7, call_start, vp_start));
        assert!(rip_in_sites(vp_start + 12, call_start, vp_start));
        assert!(!rip_in_sites(vp_start + 13, call_start, vp_start));
    }
}
