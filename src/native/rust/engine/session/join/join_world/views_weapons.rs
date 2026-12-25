//! The join's view and weapon savers (session/join/join_world/capture/views_weapons.h): VIEWK (the pending view
//! flags and published children the session left unpublished), SHOOT (a weapon's shoot controller and last shot
//! time), ATTK (a destructible's attack times), LIVEF (the live publication bit a load computes afresh), SPEC
//! (the view cache specification entries) and NAVC (a navigation controller's cached transform and velocity),
//! with the save's time tests and the late controller probe. Every X4 read goes through the join's reader. Kept
//! C, reached by import: the weapon classes and the controller offsets (objects_1.h and the admission read them
//! by name), the specification add (tests replace it) and its engine test, the far time switch, the late list
//! and every counter (the JOIN status row reads them by name).
use x4::Address;
use x4::Row;
use x4::c::*;
use x4::image;

use super::agent_state::CONTROLLER;
use super::animation_capture::{IKV_CONTAINER, IKV_SKELETON};
use super::c_api::{self, Tables};
use super::events_capture::{class_of, evq_next};
use super::health_read::{NAV_VTABLE, read_in_place};
use super::radar_capture::{VIEW_SLOTS, grav_vector, view_index};
use super::records::*;
use super::x4_needs::COMPONENT_ID;

/// A view's flags in its view cache block (C's JOIN_VIEW_FLAGS) ...
pub const VIEW_FLAGS: usize = 0x3c;
/// ... its published attention (C's JOIN_VIEW_ATTENTION) ...
pub const VIEW_ATTENTION: usize = 0x38;
/// ... and its published children, a vector of component pointers (C's JOIN_VIEW_CHILDREN).
pub const VIEW_CHILDREN: usize = 0x10;
/// U::Station (C's JOIN_VIEWF_STATION_VT).
pub const VIEWF_STATION_VT: u32 = 0x2b7_64d8;
/// U::Zone (C's JOIN_VIEWF_ZONE_VT).
pub const VIEWF_ZONE_VT: u32 = 0x2b6_6080;
/// A weapon's last shot time (C's JOIN_SHOOT_LASTSHOT) ...
pub const SHOOT_LASTSHOT: usize = 0x310;
/// ... its three flag bytes (C's JOIN_SHOOT_WFLAGS) ...
pub const SHOOT_WFLAGS: usize = 0x30c;
/// ... and its shoot controller (C's JOIN_SHOOT_CTL).
pub const SHOOT_CTL: usize = 0x318;
/// The controller's aim block, 0x20 bytes (C's JOIN_SHOOT_AIM) ...
pub const SHOOT_AIM: usize = 0x60;
/// ... its aim cone, a float (C's JOIN_SHOOT_TOL) ...
pub const SHOOT_TOL: usize = 0x80;
/// ... and its two flag bytes (C's JOIN_SHOOT_CFLAGS).
pub const SHOOT_CFLAGS: usize = 0x84;
/// A loaded time this close to the session's exact one is the save's rounding of it (C's JOIN_SAVE_ROUNDING).
pub const SAVE_ROUNDING: f64 = 0.00006;
/// A destructible's attacker (C's JOIN_ATTK_ATTACKER) ...
pub const ATTK_ATTACKER: usize = 0x298;
/// ... its attack method (C's JOIN_ATTK_METHOD) ...
pub const ATTK_METHOD: usize = 0x2a8;
/// ... and its three attack times (C's JOIN_ATTK_TIMES).
pub const ATTK_TIMES: usize = 0x2b0;
/// The kind of an ATTK row that holds a ship's evasion: its time and value in the first two times (C's
/// JOIN_ATTK_EVASION). Kind 0 is a destructible's attack times.
pub const ATTK_EVASION: u32 = 1;
/// The kind of an ATTK row that holds the target a gun's controller chose last, as the attacker (C's
/// JOIN_ATTK_TARGET) ...
pub const ATTK_TARGET: u32 = 2;
/// ... and the kind that holds a gun's aim point on its target, four floats in the first two times (C's
/// JOIN_ATTK_AIM).
pub const ATTK_AIM: u32 = 3;
/// The kind that holds a shooter in a player's list, the player as the attacker (C's JOIN_ATTK_NOTICED).
pub const ATTK_NOTICED: u32 = 4;
/// The kind that holds what a gun goes on from: its last barrel, its next one, and 1 once it has said that it aims
/// (C's JOIN_ATTK_BARREL) ...
pub const ATTK_BARREL: u32 = 5;
/// ... a barrel's number is below this (C's JOIN_GUN_BARRELS) ...
pub const GUN_BARRELS: u64 = 64;
/// ... a weapon's two barrel numbers, the last shot's and the next one's (C's JOIN_GUN_BARREL) ...
pub const GUN_BARREL: usize = 0x2e8;
/// ... and its byte that it has said it aims (C's JOIN_GUN_AIMING).
pub const GUN_AIMING: usize = 0x354;
/// A gun's skeleton: whether every joint is back in its place (a byte).
const GUN_IN_PLACE: usize = 0x08;
/// The third word of a gun's row: it has said that it aims (C's JOIN_GUN_AIMS) ...
pub const GUN_AIMS: u64 = 1;
/// ... and its joints are not back in place (C's JOIN_GUN_TURNS).
pub const GUN_TURNS: u64 = 2;
/// U::Player (C's JOIN_PLAYER_VT) ...
pub const PLAYER_VT: u32 = x4::data::player::global::VTABLE.rva;
/// ... its list of who shot at its ship lately, an XLib map (C's JOIN_NOTICED) ...
pub const NOTICED: usize = 0x73c0;
/// ... the map's root ...
pub const NOTICED_ROOT: usize = 0x8;
/// ... its first node ...
pub const NOTICED_FIRST: usize = 0x20;
/// ... and its count ...
pub const NOTICED_COUNT: usize = 0x28;
/// ... a node's shooter, a runtime ID (C's JOIN_NOTICED_KEY) ...
pub const NOTICED_KEY: usize = 0x20;
/// ... until when it does not count again, a game time (double) ...
pub const NOTICED_UNTIL: usize = 0x28;
/// ... when X4 last took the past ones out of the list, -1.0 in a new player (C's JOIN_NOTICED_CLEANED) ...
pub const NOTICED_CLEANED: usize = 0x40;
/// ... and the most nodes one walk takes (C's JOIN_NOTICED_MAX).
pub const NOTICED_MAX: u64 = 4096;
/// The target a controller of several targets chose last, a counted pointer (C's JOIN_GUN_CHOSEN) ...
pub const GUN_CHOSEN: usize = 0xc0;
/// ... and a large-target controller's aim point, four floats (C's JOIN_GUN_AIM).
pub const GUN_AIM: usize = 0xa0;
/// A ship's evasion, how far an aim at it is off (float; C's JOIN_EVADE_VALUE) ...
pub const EVADE_VALUE: usize = 0xafc;
/// ... and the game time it last ran down (double, -1 before the first aim; C's JOIN_EVADE_AT).
pub const EVADE_AT: usize = 0xb00;
/// The time of a ship nobody has aimed at, as a load leaves it.
const EVADE_NEVER: f64 = -1.0;
/// An object's live flags (C's JOIN_LIVEF_FLAGS).
pub const LIVEF_FLAGS: usize = 0x1e4;
/// A component's specification list (C's JOIN_SPEC_LIST) ...
pub const SPEC_LIST: usize = 0xd8;
/// ... and the most entries one read takes (C's JOIN_SPEC_MAX).
pub const SPEC_MAX: usize = 32;
/// A navigation controller's cached transform and velocity (C's JOIN_NAVC_CACHE).
pub const NAVC_CACHE: usize = 0x60;
/// A view's block in the view cache.
const VIEW_STRIDE: usize = 0x80;
/// The save's time test's text buffer, its terminator included (C's `char text[64]`).
const SAVE_TEXT: usize = 64;

/// The shoot controller classes, by primary vtable RVA (C's join_shoot_ctl_vt).
const SHOOT_CTL_VT: [u32; 5] = [0x2b7_fcc0, SHOOT_LARGE, 0x2b7_cf68, SHOOT_MULTIPLE, 0x2b7_d1a8];
/// U::LargeTargetShootController ...
const SHOOT_LARGE: u32 = 0x2b7_d088;
/// ... and U::MultipleShootController.
const SHOOT_MULTIPLE: u32 = 0x2b7_cdf8;

/// U::Ship and the six classes deriving from it, by primary vtable RVA, sorted (C's join_evade_vt).
const EVADE_VT: [u32; 7] =
    [0x2b7_89b0, 0x2b7_d738, 0x2b7_feb8, 0x2b8_2440, 0x2b8_4a98, 0x2b9_9a88, 0x2b9_bff8];
/// U::Destructible and the 77 classes deriving from it, by primary vtable RVA, sorted (C's join_attk_vt).
const ATTK_VT: [u32; 78] = [
    0x2a8_ce88, 0x2a8_f1f0, 0x2a9_32b8, 0x2a9_5528, 0x2a9_7908, 0x2a9_9cd0, 0x2a9_bff0, 0x2a9_e2f8,
    0x2aa_4558, 0x2aa_69e8, 0x2aa_89d8, 0x2aa_ca18, 0x2aa_efb8, 0x2ab_1130, 0x2ab_3148, 0x2ab_5378,
    0x2ab_7438, 0x2ac_ca90, 0x2ac_ec88, 0x2ad_0ff8, 0x2ad_58f8, 0x2ad_7a88, 0x2ad_bdc0, 0x2ad_de00,
    0x2ad_fec8, 0x2ae_1fc0, 0x2ae_50d0, 0x2af_5ce0, 0x2af_7fa8, 0x2af_9e88, 0x2af_c1f8, 0x2af_e0b8,
    0x2b0_0620, 0x2b0_2988, 0x2b0_4ba8, 0x2b0_6fb0, 0x2b0_d238, 0x2b0_f198, 0x2b1_1168, 0x2b1_3b50,
    0x2b1_9760, 0x2b1_b848, 0x2b2_2880, 0x2b2_4b80, 0x2b2_88b0, 0x2b2_cae8, 0x2b2_e9c0, 0x2b3_6658,
    0x2b3_cf48, 0x2b3_f228, 0x2b4_1108, 0x2b4_3330, 0x2b4_f8a0, 0x2b5_18c8, 0x2b5_3918, 0x2b5_5968,
    0x2b5_7900, 0x2b5_9950, 0x2b5_bb40, 0x2b5_dab8, 0x2b5_fce8, 0x2b6_3c18, 0x2b6_8278, 0x2b6_a740,
    0x2b6_e910, 0x2b7_4548, 0x2b7_64d8, 0x2b7_89b0, 0x2b7_d738, 0x2b7_feb8, 0x2b8_2440, 0x2b8_4a98,
    0x2b9_9a88, 0x2b9_bff8, 0x2ba_3240, 0x2c2_ff40, 0x2c3_4050, 0x2c3_6278,
];

/// The classes whose slot 646 is U::Positional's own, by primary vtable RVA, sorted (C's join_livef_vt).
const LIVEF_VT: [u32; 116] = [
    0x2a8_adf8, 0x2a8_ce88, 0x2a8_f1f0, 0x2a9_32b8, 0x2a9_5528, 0x2a9_7908, 0x2a9_9cd0, 0x2a9_bff0,
    0x2a9_e2f8, 0x2aa_0628, 0x2aa_2498, 0x2aa_4558, 0x2aa_69e8, 0x2aa_89d8, 0x2aa_ca18, 0x2aa_efb8,
    0x2ab_1130, 0x2ab_3148, 0x2ab_5378, 0x2ab_7438, 0x2ab_f5e8, 0x2ac_ca90, 0x2ac_ec88, 0x2ad_0ff8,
    0x2ad_3458, 0x2ad_58f8, 0x2ad_7a88, 0x2ad_9ca0, 0x2ad_bdc0, 0x2ad_de00, 0x2ad_fec8, 0x2ae_1fc0,
    0x2ae_50d0, 0x2ae_7450, 0x2af_5ce0, 0x2af_7fa8, 0x2af_9e88, 0x2af_c1f8, 0x2af_e0b8, 0x2b0_0620,
    0x2b0_2988, 0x2b0_4ba8, 0x2b0_6fb0, 0x2b0_91e0, 0x2b0_b398, 0x2b0_d238, 0x2b0_f198, 0x2b1_1168,
    0x2b1_3b50, 0x2b1_5e38, 0x2b1_9760, 0x2b1_b848, 0x2b1_ea48, 0x2b2_0990, 0x2b2_2880, 0x2b2_4b80,
    0x2b2_6a78, 0x2b2_88b0, 0x2b2_ad60, 0x2b2_cae8, 0x2b2_e9c0, 0x2b3_0a08, 0x2b3_29a8, 0x2b3_6658,
    0x2b3_8a48, 0x2b3_ac58, 0x2b3_cf48, 0x2b3_f228, 0x2b4_1108, 0x2b4_3330, 0x2b4_62c8, 0x2b4_f8a0,
    0x2b5_18c8, 0x2b5_3918, 0x2b5_5968, 0x2b5_7900, 0x2b5_9950, 0x2b5_bb40, 0x2b5_dab8, 0x2b5_fce8,
    0x2b6_1f30, 0x2b6_3c18, 0x2b6_6080, 0x2b6_8278, 0x2b6_a740, 0x2b6_cc38, 0x2b6_e910, 0x2b7_0ba0,
    0x2b7_4548, 0x2b7_64d8, 0x2b7_89b0, 0x2b7_afe8, 0x2b7_d738, 0x2b7_feb8, 0x2b8_2440, 0x2b8_4a98,
    0x2b9_02a0, 0x2b9_1fe0, 0x2b9_3d20, 0x2b9_9a88, 0x2b9_bff8, 0x2ba_3240, 0x2c2_1248, 0x2c2_3018,
    0x2c2_4dd8, 0x2c2_6b88, 0x2c2_a1a8, 0x2c2_cee0, 0x2c2_ff40, 0x2c3_21d8, 0x2c3_4050, 0x2c3_6278,
    0x2c3_9778, 0x2c3_c598, 0x2c4_0d18, 0x2c4_2ac8,
];

/// A VIEWK candidate: a component with a pending view flag (C's join_viewk_cand).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewkCand {
    /// The component's portable key.
    pub portable: u64,
    /// The component.
    pub object: Address,
}

/// One view cache specification entry as X4 holds it (C's join_spec_entry).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SpecEntry {
    /// The entry's kind.
    pub kind: u32,
    /// Its flags.
    pub flags: u32,
    /// Its class.
    pub klass: u32,
    /// Its cut.
    pub trunc: u32,
    /// Its interval (the bits of a double).
    pub interval: u64,
    /// Its last run's game time (the bits of a double).
    pub last: u64,
}

/// The bytes of a run of plain records, for C's `join_read(at, records, n * sizeof *records)`.
fn bytes_of<T: Copy>(records: &mut [T]) -> &mut [u8] {
    slice_mut(records.as_mut_ptr().cast::<u8>(), size_of_val(records))
}

/// C's binary search of a sorted vtable table: whether `rva` is found (the same probes as C's loop).
fn in_sorted(table: &[u32], rva: u32) -> bool {
    let (mut lo, mut hi) = (0usize, table.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if table[mid] == rva {
            return true;
        }
        if table[mid] < rva {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    false
}

/// An object's class RVA when its vtable lies in the image, else 0 (C's `vt < image || X4R(vt) >= ...`).
fn class_at(object: Address) -> u32 {
    if object.is_null() {
        return 0;
    }
    c_api::reader().read::<usize>(object).map_or(0, class_of)
}

/// VIEWK candidates' order: by portable key (C's join_viewk_cand_cmp).
pub fn viewk_cand_order(a: &ViewkCand, b: &ViewkCand) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// VIEWF records' order: by portable key (C's join_viewf_cmp).
pub fn viewf_order(a: &ViewfRecord, b: &ViewfRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// A view block's published children into C's contact ID buffer `ids`: their count, None when unreadable.
fn viewk_children(block: Address, ids: *mut u64) -> Option<u64> {
    let (begin, n) = grav_vector(block.offset(VIEW_CHILDREN)).filter(|&(_, n)| n <= VIEWK_CHILDREN as u64)?;
    let buffer = slice_mut(ids.cast::<u8>(), n as usize * 8);
    (n == 0 || c_api::reader().read_into(Address::new(begin), buffer)).then_some(n)
}

/// VIEWK / VIEWKC: every component with a pending view flag, both views relative to the current one, and
/// their children; sorted by C's qsort, a table that cannot grow ends the capture (C's join_capture_viewk).
pub fn capture_viewk(t: Tables) {
    let reader = c_api::reader();
    let cur = view_index();
    let (mut kcap, mut ccap) = (0u32, 0u32);
    let mut cand = c_api::ViewkCands::default();
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        let object = c_api::object(runtime);
        if object.is_null() {
            continue;
        }
        let Some(f0) = reader.read::<u32>(object.offset(VIEW_SLOTS + VIEW_FLAGS)) else {
            continue;
        };
        let Some(f1) = reader.read::<u32>(object.offset(VIEW_SLOTS + VIEW_STRIDE + VIEW_FLAGS)) else {
            continue;
        };
        if (f0 | f1) & VIEWK_PENDING == 0 {
            continue;
        }
        if cand.count() >= VIEWK_MAX / 2 || !cand.push(&ViewkCand { portable, object }) {
            break;
        }
    }
    if cand.count() > 1 {
        cand.sort();
    }
    let ids = c_api::grav_ids();
    for c in cand.records() {
        for rel in 0..2u32 {
            let block = c.object.offset(VIEW_SLOTS + (cur ^ rel) as usize * VIEW_STRIDE);
            let mut r = ViewkRecord { portable: c.portable, rel, flags: 0, vflags: 0, count: 0 };
            let _ = read_in_place(reader, block.offset(VIEW_FLAGS), &mut r.vflags);
            let n = viewk_children(block, ids).unwrap_or_else(|| {
                r.flags = VIEWK_UNREAD;
                0
            });
            r.count = n as u32;
            for (k, &id) in slice(ids.cast_const(), n as usize).iter().enumerate() {
                let mut child = ViewkcRecord { portable: r.portable, child: 0, rel, index: k as u32 };
                if id != 0 {
                    let at = Address::new(id.wrapping_add(8) as usize);
                    if let Some(runtime) = reader.read::<u64>(at).filter(|&v| v != 0) {
                        child.child = c_api::portable_key(runtime);
                    }
                }
                if child.child == 0 {
                    r.flags |= VIEWK_UNMAPPED;
                }
                if !t.push_viewkc(&mut ccap, &child) {
                    return;
                }
            }
            if !t.push_viewk(&mut kcap, &r) {
                return;
            }
        }
    }
}

/// The class of `p` when its vtable RVA is one of `set`, else 0 (C's join_shoot_rva).
pub fn shoot_rva(p: Address, set: &[u32]) -> u32 {
    let rva = class_at(p);
    if rva != 0 && set.contains(&rva) { rva } else { 0 }
}

/// A weapon's shot state into `r` (zeroed first, the portable ID left to the caller), its controller into
/// `ctlp` when that is one of the classes; false when it is none of the weapon classes (C's join_shoot_read).
pub fn shoot_read(weapon: Address, r: &mut ShootRecord, ctlp: &mut Address) -> bool {
    let reader = c_api::reader();
    *r = ShootRecord::default();
    *ctlp = Address::NULL;
    if shoot_rva(weapon, &c_api::shoot_weapon_vt()) == 0
        || !read_in_place(reader, weapon.offset(SHOOT_LASTSHOT), &mut r.lastshot)
    {
        return false;
    }
    let mut c = *r;
    let Some(ctl) = reader.read::<Address>(weapon.offset(SHOOT_CTL)).filter(|c| !c.is_null()) else {
        return true;
    };
    c.ctl_vt = shoot_rva(ctl, &SHOOT_CTL_VT);
    if c.ctl_vt == 0
        || !reader.read_into(weapon.offset(SHOOT_WFLAGS), &mut c.wflags)
        || !reader.read_into(ctl.offset(SHOOT_AIM), &mut c.aim)
        || !reader.read_into(ctl.offset(SHOOT_CFLAGS), &mut c.cflags)
    {
        return true;
    }
    let Some(tol) = reader.read::<u32>(ctl.offset(SHOOT_TOL)) else {
        return true;
    };
    c.tol = tol;
    let offsets = c_api::shoot_ctl_off();
    for (k, &off) in offsets.iter().enumerate() {
        let Some(v) = reader.read::<u64>(ctl.offset(off as usize)) else {
            return true;
        };
        c.ctl[k] = v;
    }
    for w in &mut c.wflags {
        *w = u8::from(*w != 0);
    }
    // the controller's flags are a bit set, not a bool: written back as read
    c.has_ctl = 1;
    *r = c;
    *ctlp = ctl;
    true
}

/// Whether a loaded time is the save's rounding of the session's (C's join_save_rounded).
pub fn save_rounded(mine: u64, want: u64) -> bool {
    let d = f64::from_bits(mine) - f64::from_bits(want);
    (-SAVE_ROUNDING..=SAVE_ROUNDING).contains(&d)
}

/// Whether the save writes a time exactly: its four decimals (C's snprintf, cut to C's 64 bytes) read back
/// are the value (C's join_save_exact).
pub fn save_exact(bits: u64) -> bool {
    let v = f64::from_bits(bits);
    let mut text = [0u8; SAVE_TEXT];
    Row::begin(&mut text).format_f64(c"%.4f", v);
    let end = text.iter().position(|&b| b == 0).unwrap_or(SAVE_TEXT);
    let Ok(cut) = core::str::from_utf8(&text[..end]) else {
        return false;
    };
    // strtod takes the longest number: a text cut after its point ("123.") reads 123
    cut.strip_suffix('.').unwrap_or(cut).parse::<f64>().is_ok_and(|back| back == v)
}

/// A weapon's last shot time against the session's: 0 equal, 1 the save's rounding, 2 far (C's
/// join_shoot_time_kind).
pub fn shoot_time_kind(own: u64, want: u64) -> i32 {
    if own == want {
        0
    } else if save_rounded(own, want) {
        1
    } else {
        2
    }
}

/// SHOOT's records whose controller the joiner lacked at the admission, counted again after T+1 (`at` 0) and
/// T+2 (`at` 1) (C's join_shoot_late_probe).
pub fn shoot_late_probe(at: u32) {
    if at > 1 {
        return;
    }
    for i in 0..c_api::shoot_late_count() {
        let (runtime, ctl_vt) = c_api::shoot_late(i);
        let weapon = c_api::object(runtime);
        let mut own = ShootRecord::default();
        let mut ctl = Address::NULL;
        if !weapon.is_null()
            && shoot_read(weapon, &mut own, &mut ctl)
            && !ctl.is_null()
            && own.ctl_vt == ctl_vt
        {
            c_api::shoot_late_add(at);
        }
    }
}

/// A destructible's attack times and attacker into `r` (zeroed first; what was read stays); false when it is
/// none of the classes or unreadable (C's join_attk_read).
pub fn attk_read(object: Address, r: &mut AttkRecord) -> bool {
    let reader = c_api::reader();
    *r = AttkRecord::default();
    if object.is_null() {
        return false;
    }
    let Some(vt) = reader.read::<usize>(object) else {
        return false;
    };
    if !in_sorted(&ATTK_VT, class_of(vt))
        || !reader.read_into(object.offset(ATTK_TIMES), bytes_of(&mut r.times))
    {
        return false;
    }
    let Some(attacker) = reader.read::<u64>(object.offset(ATTK_ATTACKER)) else {
        return false;
    };
    if !read_in_place(reader, object.offset(ATTK_METHOD), &mut r.method) {
        return false;
    }
    r.attacker = if attacker != 0 { c_api::portable_key(attacker) } else { 0 };
    true
}

/// A ship's evasion into `r` as an ATTK row of its kind, the portable key left to the caller (zeroed first);
/// false when it is no ship or unreadable (C's join_evade_read).
pub fn evade_read(object: Address, r: &mut AttkRecord) -> bool {
    let reader = c_api::reader();
    *r = AttkRecord::default();
    if object.is_null() {
        return false;
    }
    let Some(vt) = reader.read::<usize>(object) else {
        return false;
    };
    if !in_sorted(&EVADE_VT, class_of(vt)) {
        return false;
    }
    let Some(at) = reader.read::<u64>(object.offset(EVADE_AT)) else {
        return false;
    };
    let Some(value) = reader.read::<u32>(object.offset(EVADE_VALUE)) else {
        return false;
    };
    r.times = [at, u64::from(value), 0];
    r.pad = ATTK_EVASION;
    true
}

/// Where a gun's controller keeps its choice, and whether that is a target without a key.
pub struct GunChoice {
    /// The counted pointer, or the four floats.
    pub slot: Address,
    /// A chosen target no key names.
    pub unkeyed: bool,
}

/// What a gun's controller chose and no save holds, into `r` as an ATTK row of its kind (zeroed first, the gun's key
/// left to the caller); None when the gun has no such controller (C's join_gun_read). A controller of several targets
/// keeps the one it chose while it can be hit; a load forgets it, and the gun takes the first of its list. A
/// large-target controller aims beside its target's middle; a load leaves the middle.
pub fn gun_read(weapon: Address, r: &mut AttkRecord) -> Option<GunChoice> {
    let reader = c_api::reader();
    *r = AttkRecord::default();
    if shoot_rva(weapon, &c_api::shoot_weapon_vt()) == 0 {
        return None;
    }
    let ctl = reader.read::<Address>(weapon.offset(SHOOT_CTL)).filter(|c| !c.is_null())?;
    match shoot_rva(ctl, &SHOOT_CTL_VT) {
        SHOOT_MULTIPLE => {
            let slot = ctl.offset(GUN_CHOSEN);
            let chosen = reader.read::<Address>(slot)?;
            let runtime =
                if chosen.is_null() { None } else { reader.read::<u64>(chosen.offset(COMPONENT_ID)) };
            r.attacker = runtime.filter(|&id| id != 0).map_or(0, c_api::portable_key);
            r.pad = ATTK_TARGET;
            Some(GunChoice { slot, unkeyed: !chosen.is_null() && r.attacker == 0 })
        }
        SHOOT_LARGE => {
            let slot = ctl.offset(GUN_AIM);
            let low = reader.read::<u64>(slot)?;
            r.times = [low, reader.read::<u64>(slot.offset(size_of::<u64>()))?, 0];
            r.pad = ATTK_AIM;
            Some(GunChoice { slot, unkeyed: false })
        }
        _ => None,
    }
}

/// Where a gun keeps that its joints are back in place (C's join_gun_in_place); None: it has none that turn. A gun that has
/// lost its target turns them back a little in every step until they are (0x81c7a0, 0x756a80).
pub fn gun_in_place(weapon: Address) -> Option<Address> {
    let held = |at: Address| c_api::reader().read::<usize>(at).filter(|&p| p != 0).map(Address::new);
    held(held(weapon.offset(IKV_CONTAINER))?.offset(IKV_SKELETON))
        .map(|skeleton| skeleton.offset(GUN_IN_PLACE))
}

/// What a gun goes on from and no save holds, into `r` as an ATTK row of its kind (zeroed first, the gun's key left to
/// the caller); false when it is no gun (C's join_barrel_read). X4 moves the barrels on after each shot (0x7c6ed0).
pub fn barrel_read(weapon: Address, r: &mut AttkRecord) -> bool {
    let reader = c_api::reader();
    *r = AttkRecord::default();
    if shoot_rva(weapon, &c_api::shoot_weapon_vt()) == 0 {
        return false;
    }
    let aims = reader.read::<u8>(weapon.offset(GUN_AIMING));
    let barrels = reader.read::<[u64; 2]>(weapon.offset(GUN_BARREL));
    let (Some(aims), Some([last, next])) = (aims, barrels) else { return false };
    let there = gun_in_place(weapon).and_then(|at| reader.read::<u8>(at)).unwrap_or(1);
    let turns = if there == 0 { GUN_TURNS } else { 0 };
    r.times = [last, next, if aims != 0 { GUN_AIMS } else { 0 } | turns];
    r.pad = ATTK_BARREL;
    true
}

/// The list of a player's object, None when it is no player (C's join_noticed_map).
pub fn noticed_map(object: Address) -> Option<Address> {
    let vt = if object.is_null() { None } else { c_api::reader().read::<usize>(object) };
    (vt? == image::address(PLAYER_VT).value()).then(|| object.offset(NOTICED))
}

/// Every node of the list of `object`, in order, as far as `see` says yes (C's join_noticed_first and its walks);
/// nothing when it is no player.
pub fn each_noticed(object: Address, mut see: impl FnMut(Address) -> bool) {
    let reader = c_api::reader();
    let Some(map) = noticed_map(object) else { return };
    let count = reader.read::<u64>(map.offset(NOTICED_COUNT)).unwrap_or(0);
    if count == 0 {
        return;
    }
    let mut node = reader.read::<Address>(map.offset(NOTICED_FIRST)).unwrap_or(Address::NULL);
    for _ in 0..count.min(NOTICED_MAX) {
        if node.is_null() || !see(node) {
            return;
        }
        node = evq_next(node);
    }
}

/// The live bit as the object's setup would compute it now into `fresh`, its live flags into `live`; false
/// when it is none of the classes or unreadable (C's join_livef_read).
pub fn livef_read(object: Address, fresh: &mut u32, live: &mut u32) -> bool {
    let reader = c_api::reader();
    if object.is_null() {
        return false;
    }
    let Some(vt) = reader.read::<usize>(object) else {
        return false;
    };
    if !in_sorted(&LIVEF_VT, class_of(vt)) || !read_in_place(reader, object.offset(LIVEF_FLAGS), live) {
        return false;
    }
    let Some(i68) = reader.read::<i32>(object.offset(0x68)) else {
        return false;
    };
    let Some(p208) = reader.read::<u64>(object.offset(0x208)) else {
        return false;
    };
    let Some(mac) = reader.read::<Address>(object.offset(0x60)) else {
        return false;
    };
    let mut m1c0 = 0u64;
    if i68 == 0
        && !mac.is_null()
        && let Some(inner) = reader.read::<Address>(mac.offset(0x48)).filter(|i| !i.is_null())
    {
        // a failed read may leave part of it written, as C's
        let _ = read_in_place(reader, inner.offset(0x1c0), &mut m1c0);
    }
    *fresh = if i68 == 0 && m1c0 != 0 && p208 != 0 { 0 } else { LIVEF_BITS };
    true
}

/// LIVEF records' order: by portable key (C's join_livef_cmp).
pub fn livef_order(a: &LivefRecord, b: &LivefRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// LIVEF: every keyed object whose live bit differs from the one its setup computes, sorted by C's qsort
/// (C's join_capture_livef).
pub fn capture_livef(t: Tables) {
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        let (mut fresh, mut live) = (0u32, 0u32);
        if portable == 0
            || !livef_read(c_api::object(runtime), &mut fresh, &mut live)
            || live & LIVEF_BITS == fresh
        {
            continue;
        }
        let r = LivefRecord { portable, set: live & LIVEF_BITS, clear: !live & LIVEF_BITS };
        if !t.push_livef(&mut cap, &r) {
            return;
        }
    }
    if t.livef_count() > 1 {
        t.sort_livef();
    }
}

/// A component's specification entries into `out` (at most SPEC_MAX), their address into `at`; the count,
/// -1 when unreadable (C's join_spec_read).
pub fn spec_read(object: Address, out: &mut [SpecEntry], at: &mut Address) -> i32 {
    let reader = c_api::reader();
    if object.is_null() {
        return -1;
    }
    let Some(list) = reader.read::<Address>(object.offset(SPEC_LIST)) else {
        return -1;
    };
    if list.is_null() {
        return 0;
    }
    let Some(cap) = reader.read::<u64>(list.offset(0x80)) else {
        return -1;
    };
    let Some(count) = reader.read::<u64>(list.offset(0x88)) else {
        return -1;
    };
    if count > cap || count > SPEC_MAX as u64 {
        return -1;
    }
    // four entries sit in the list itself, more behind a pointer
    let entries = if cap != 4 {
        match reader.read::<Address>(list) {
            Some(e) => e,
            None => return -1,
        }
    } else {
        list
    };
    let n = count as usize;
    if n != 0 && (entries.is_null() || !reader.read_into(entries, bytes_of(&mut out[..n]))) {
        return -1;
    }
    *at = entries;
    n as i32
}

/// SPEC records' order: by portable key, kind (C's join_spec_cmp).
pub fn spec_order(a: &SpecRecord, b: &SpecRecord) -> i32 {
    (a.portable, a.kind).cmp(&(b.portable, b.kind)) as i32
}

/// SPEC: every keyed component's entries, the first of each kind, sorted by C's qsort (C's
/// join_capture_spec).
pub fn capture_spec(t: Tables) {
    let mut cap = 0u32;
    let mut e = [SpecEntry::default(); SPEC_MAX];
    let mut at = Address::NULL;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        let n = if portable != 0 { spec_read(c_api::object(runtime), &mut e, &mut at) } else { 0 };
        for k in 0..n.max(0) as usize {
            if e[..k].iter().any(|m| m.kind == e[k].kind) {
                continue; // one per kind (AddCacheSpecification merges): the first
            }
            let s = &e[k];
            let r = SpecRecord {
                portable,
                kind: s.kind,
                flags: s.flags,
                klass: s.klass,
                trunc: s.trunc,
                interval: s.interval,
                last: s.last,
            };
            if !t.push_spec(&mut cap, &r) {
                return;
            }
        }
    }
    if t.spec_count() > 1 {
        t.sort_spec();
    }
}

/// An object's navigation controller, NULL when it has none (C's join_navc_controller).
pub fn navc_controller(object: Address) -> Address {
    let reader = c_api::reader();
    if object.is_null() {
        return Address::NULL;
    }
    match reader.read::<Address>(object.offset(CONTROLLER)) {
        Some(c) if !c.is_null() => match reader.read::<usize>(c) {
            Some(vt) if vt == image::address(NAV_VTABLE).value() => c,
            _ => Address::NULL,
        },
        _ => Address::NULL,
    }
}

/// NAVC records' order: by portable key (C's join_navc_cmp).
pub fn navc_order(a: &NavcRecord, b: &NavcRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// NAVC: every keyed object's navigation controller cache, sorted by C's qsort (C's join_capture_navc).
pub fn capture_navc(t: Tables) {
    let reader = c_api::reader();
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        let c = if portable != 0 { navc_controller(c_api::object(runtime)) } else { Address::NULL };
        let mut r = NavcRecord { portable, cache: [0; NAVC_BYTES] };
        if c.is_null() || !reader.read_into(c.offset(NAVC_CACHE), &mut r.cache) {
            continue;
        }
        if !t.push_navc(&mut cap, &r) {
            return;
        }
    }
    if t.navc_count() > 1 {
        t.sort_navc();
    }
}

/// ATTK records' order: by portable key, then kind, then attacker (C's join_attk_cmp).
pub fn attk_order(a: &AttkRecord, b: &AttkRecord) -> i32 {
    (a.portable, a.pad, a.attacker).cmp(&(b.portable, b.pad, b.attacker)) as i32
}

/// The shooters in the list of the player `object`, one row each; false: no memory (C's join_capture_noticed).
fn capture_noticed(t: Tables, cap: &mut u32, player: u64, object: Address) -> bool {
    let mut room = true;
    each_noticed(object, |node| {
        let Some([shooter, until]) = c_api::reader().read::<[u64; 2]>(node.offset(NOTICED_KEY)) else {
            return false;
        };
        let portable = if shooter == 0 { 0 } else { c_api::portable_key(shooter) };
        if portable == 0 || until == 0 {
            c_api::noticed_unkeyed.set(c_api::noticed_unkeyed.get() + 1);
            return true;
        }
        let r = AttkRecord { portable, attacker: player, times: [until, 0, 0], method: 0, pad: ATTK_NOTICED };
        room = t.push_attk(cap, &r);
        room
    });
    room
}

/// ATTK: every keyed destructible with an attack time the save cannot write exactly, and what the save has nothing
/// of: the evasion of every keyed ship somebody has aimed at, every keyed gun's choice, who shot at a player lately
/// and what a gun goes on from; sorted by C's qsort (C's join_capture_attk).
pub fn capture_attk(t: Tables) {
    let mut cap = 0u32;
    c_api::gun_unkeyed.set(0);
    c_api::noticed_unkeyed.set(0);
    c_api::barrel_refused.set(0);
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        if portable == 0 {
            continue;
        }
        let object = c_api::object(runtime);
        let mut r = AttkRecord::default();
        if attk_read(object, &mut r) && !r.times.iter().all(|&time| save_exact(time)) {
            r.portable = portable;
            if !t.push_attk(&mut cap, &r) {
                return;
            }
        }
        if evade_read(object, &mut r) && r.times[0] != EVADE_NEVER.to_bits() {
            r.portable = portable;
            if !t.push_attk(&mut cap, &r) {
                return;
            }
        }
        match gun_read(object, &mut r) {
            Some(gun) if gun.unkeyed => c_api::gun_unkeyed.set(c_api::gun_unkeyed.get() + 1),
            Some(_) => {
                r.portable = portable;
                if !t.push_attk(&mut cap, &r) {
                    return;
                }
            }
            None => {}
        }
        if !capture_noticed(t, &mut cap, portable, object) {
            return;
        }
        if !barrel_read(object, &mut r) || r.times == [0; 3] {
            continue; // as a load leaves it
        }
        r.portable = portable;
        if r.times[0] >= GUN_BARRELS || r.times[1] >= GUN_BARRELS {
            c_api::barrel_refused.set(c_api::barrel_refused.get() + 1);
        } else if !t.push_attk(&mut cap, &r) {
            return;
        }
    }
    if t.attk_count() > 1 {
        t.sort_attk();
    }
}

/// SHOOT records' order: by portable key (C's join_shoot_cmp).
pub fn shoot_order(a: &ShootRecord, b: &ShootRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// SHOOT: every keyed weapon with a controller of the classes or a last shot time the save cannot write
/// exactly, sorted by C's qsort (C's join_capture_shoot).
pub fn capture_shoot(t: Tables) {
    let mut cap = 0u32;
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        let weapon = if portable != 0 { c_api::object(runtime) } else { Address::NULL };
        let mut r = ShootRecord::default();
        let mut ctl = Address::NULL;
        if weapon.is_null()
            || !shoot_read(weapon, &mut r, &mut ctl)
            || (r.has_ctl == 0 && save_exact(r.lastshot))
        {
            continue;
        }
        r.portable = portable;
        if !t.push_shoot(&mut cap, &r) {
            return;
        }
    }
    if t.shoot_count() > 1 {
        t.sort_shoot();
    }
}
