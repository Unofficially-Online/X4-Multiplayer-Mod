//! A SIGN THAT ONE PC ALONE HAS IS NOTHING TO FLY INTO. X4 puts up signs beside a highway for the player who comes near, so each
//! PC has its own (`road_signs`). Such a sign is an object like a station or a ship: X4 makes it a body for the physics by the
//! same function (`U::Destructible::CreatePhysicsBodies`, 0x51bb90), in the same scene (READING). So whoever flies into it is
//! pushed away, and a shot ends there, on that PC alone. MEASURED (row 550, r60on-day-0595w7): behind the opening of e3e PC 1 had
//! eight bodies without a key posed, and PC 2 none (`sown_po_nameless`). That they were signs is INFERENCE, and no game is known
//! to have parted by one. But since `way_around` no ship flies round them any more. THIS CURE IS NOT SHOWN IN A GAME YET.
//!
//! X4 asks an object whether it is to have a body before it makes one (entry 874 of its table, for a sign 0x352c80, as for any
//! object). While sectors have owners, a sign that is there for one player's eyes and has no key says no. It is seen as before,
//! and ships and shots go through it. Only the table of these signs (`U::AdSignObject`) leads to us, so nothing else loses its
//! body. The boards that hang on them, and those at stations, never had one (their entry says no, READING). A sign that came with
//! a save has a key, is on every PC and stays solid. And one that has a body keeps X4's answer, for X4 asks the same again when
//! it takes the body away. Whether X4's place is the known one is asked before a game begins (`built`).
//!
//! `X4MP_SIGN_NO_BODY=0`, for the red game: X4's answer, and all is counted as before. In `PERF_NEXT`, each PC's own:
//! `sown_sb_in`, 1: the signs' entry leads to us; `sown_sb_none`, times such a sign without a body was asked; `sown_sb_solid`,
//! times one of a save, or one with a body, was. Both must stay 0: `sown_sb_keyed`, times one for one player's eyes had a key and
//! stayed solid; `sown_sb_others`, times something else was asked here.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::destructible;
use x4::hook::Code;
use x4::{Address, Row, image, mem, net, patch};

use super::attention::runtime_of;
use super::events::count;
use super::leave;
use super::wanted::x4s;
use crate::determinism::creation::runtime_ids::routes_resolve::was_for_looks;

/// Is the object to have a body?
type HasBodyFn = extern "C" fn(Address) -> u8;
/// X4's answer for any object, and the SHA-256 of all its 65 bytes.
const HAS_BODY: (u32, &CStr) =
    (0x35_2c80, c"4483a558b0f55c59a1ddc515d9d163ca644c1562409bf053542c077b509feafd");
/// The table of `U::AdSignObject`,
const TABLE: u32 = 0x2af_e0b8;
/// and its entry 874.
const ENTRY: u32 = 0x2af_fc08;

/// See the head.
const SWITCH: &CStr = c"X4MP_SIGN_NO_BODY";
static IS_ON: AtomicBool = AtomicBool::new(true);
/// The signs' entry leads to us.
static IN_PLACE: AtomicBool = AtomicBool::new(false);
/// It was tried.
static IS_TRIED: AtomicBool = AtomicBool::new(false);
static NONE: AtomicU64 = AtomicU64::new(0);
static SOLID: AtomicU64 = AtomicU64::new(0);
static KEYED: AtomicU64 = AtomicU64::new(0);
static OTHERS: AtomicU64 = AtomicU64::new(0);

/// What X4 asks.
#[derive(Clone, Copy, Debug)]
pub(super) struct Asked {
    /// It is a sign beside a highway,
    pub(super) is_sign: bool,
    /// put up for one player's eyes,
    pub(super) is_for_looks: bool,
    /// with a key that every PC knows,
    pub(super) has_key: bool,
    /// and these bodies.
    pub(super) bodies: [usize; 2],
}

/// Who says whether it is to have a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Says {
    /// We: it is to have none.
    No,
    /// X4: the sign is on every PC, or has a body,
    X4,
    /// or it is for one player's eyes and has a key all the same,
    Keyed,
    /// or it is no sign at all.
    Other,
}

/// See the head.
pub(super) fn who_says(own: Asked) -> Says {
    match own {
        Asked { is_sign: false, .. } => Says::Other,
        Asked { is_for_looks: false, .. } => Says::X4,
        Asked { has_key: true, .. } => Says::Keyed,
        Asked { bodies: [0, 0], .. } => Says::No,
        _ => Says::X4,
    }
}

/// X4 asks the sign at `sign`.
extern "C" fn on_has_body(sign: Address) -> u8 {
    let x4s = || x4s::<HasBodyFn>(HAS_BODY.0)(sign);
    if !super::requested() {
        return x4s();
    }
    let runtime = runtime_of(sign);
    let says = who_says(Asked {
        is_sign: sign.load_plain::<Address>() == image::address(TABLE),
        is_for_looks: was_for_looks(runtime),
        has_key: leave::key_by_all(runtime).is_some(),
        bodies: sign.offset(destructible::PHYSICS_RECORDS).load_plain(),
    });
    count(match says {
        Says::No => &NONE,
        Says::X4 => &SOLID,
        Says::Keyed => &KEYED,
        Says::Other => &OTHERS,
    });
    if says == Says::No && IS_ON.load(Relaxed) { 0 } else { x4s() }
}

/// X4's function and its place in the table are the known ones.
pub(super) fn prepared() -> bool {
    let (rva, sha) = HAS_BODY;
    let held = || image::address(ENTRY).read::<Address>();
    image::mapped(rva)
        && image::mapped(ENTRY)
        && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 0x41, sha) // in hex: the address table finds the length so
        && (IN_PLACE.load(Relaxed) || held() == Some(image::address(rva)))
}

/// At the start of a step, on the frame thread: the signs' entry leads to us when some sector has an owner. It stays so: without
/// an owner all goes on to X4.
pub(crate) fn step_begin() {
    if !super::requested() || IS_TRIED.swap(true, Relaxed) {
        return;
    }
    let ours = Code::of::<HasBodyFn>(on_has_body).address();
    let is_in = prepared() && patch::swap_entry(image::address(ENTRY), image::address(HAS_BODY.0), ours);
    IN_PLACE.store(is_in, Relaxed);
}

/// Another session begins.
pub(super) fn forget() {
    [&NONE, &SOLID, &KEYED, &OTHERS].into_iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0_u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_sb_in", IN_PLACE.load(Relaxed).into()).u64("sown_sb_none", NONE.load(Relaxed));
    row.u64("sown_sb_solid", SOLID.load(Relaxed)).u64("sown_sb_keyed", KEYED.load(Relaxed));
    row.u64("sown_sb_others", OTHERS.load(Relaxed));
}
