//! X4MP_ROPE_LIVE (default `1`, `stations`): a wreck begins on a tug's rope, and off it, from where it is.
//!
//! When a tug takes a thing on its rope, and when it lets go of it, X4 gives the thing another mover, and that one begins from
//! what X4 published of the thing for the picture (0x3df3f0 in 0x7e0d80 and in 0x7e1470): one of two copies written by turns,
//! and only when something of the thing has changed. A wreck that came to rest long ago can have a copy from while it still
//! drifted, on one PC and not on the next. Its load then flies on from there, on that PC alone.
//! MEASURED (row 562, two games of one scene, all logs): fightin2-0595w10-1, tug 171195 takes the wreck 8004ca2462ee34db in
//! tow in 8,421, by the same step of the same script on both PCs, the tug alike. In 8,433 and 8,449 the wreck rests on PC 2; on
//! PC 1 it is 437 m away, drifts at 5.7 m/s and turns. The tug's gun reaches it on one PC alone, and the worlds part.
//!
//! Here X4's own twin of that function is asked (0x3dc690): the same steps, from where the thing is and how it moves, at the
//! time X4 starts the new mover with. What the HUD's thread asks is X4's own.
//!
//! In every session, for it is the same without owners of sectors: the picture is each PC's own. 1: ours; 0: X4's answer,
//! ours counted; unset (no build of ours: the native Linux X4): X4's own. The same value on every client. A client that could not
//! put it in begins no session (`stations::unprepared`, before the load).
//! The row NUMBER_STORE: `rope_armed` 1 ours, 2 not put in, or lost since; `rope_ends`, ropes that began or ended so, and `rope_sum`, which, when and
//! where: both the same on every client (a place with an owner is not in them); unlike, the thing lay elsewhere BEFORE the rope.
//! Each client's own: `rope_else`, things whose copy was another, `rope_most`, how far the farthest was off, in mm, and
//! `rope_last`, the last ones of them, `step:thing:mm`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{component, thread_state};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Set, Site, SiteState, Stub};
use x4::{Address, Cell, Row, float, gate, image, lockstep, math, tls};

use crate::determinism::creation::world_identity;
use crate::perf::sector_owner::{everybodys, on_ropes};
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_ROPE_LIVE";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// X4's answer, ours counted.
const COUNTS: u32 = 1;
/// Ours.
const ON: u32 = 2;

/// X4's question where a thing is and how it moves, as published: the thing, where its pose goes (it begins as no turn) and its
/// motion (nothing), what both are against (null: what it is in), 0, 1.
type Published = extern "C" fn(Address, Address, Address, Address, u8, u8);
/// `Published`.
const PUBLISHED: u32 = 0x003d_f3f0;
/// The same from the thing itself, at a time.
type Live = extern "C" fn(Address, Address, Address, f64, Address, u8, u8);
/// `Live`.
const LIVE: u32 = 0x003d_c690;

/// X4's calls of `Published`: where a rope begins,
static CALLS: [facts::Site; 2] = [
    facts::Site::new(0x007e_0e53, &[], None, PUBLISHED, SiteKind::Call, 0),
    // and where it ends.
    facts::Site::new(0x007e_16b0, &[], None, PUBLISHED, SiteKind::Call, 0),
];
/// They, patched.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// Our jump's bytes.
const PAGE: usize = 4096;
/// Our jump, one for both (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);

/// See the head: `rope_ends`,
static ENDS: AtomicU64 = AtomicU64::new(0);
/// `rope_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `rope_else`
static ELSE: AtomicU64 = AtomicU64::new(0);
/// and `rope_most`.
static MOST: AtomicU64 = AtomicU64::new(0);
/// How many of them the row names.
const NAMED: usize = 3;
/// The last ones, the newest at `(ELSE - 1) % NAMED`: step, thing, mm.
static LAST: [[AtomicU64; 3]; NAMED] = [const { [const { AtomicU64::new(0) }; 3] }; NAMED];

/// A pose, four rows of four, and a motion, the way it goes and how it turns, with X4's aligned stores.
#[repr(C, align(16))]
struct State([f32; 24]);

impl State {
    /// As X4 begins.
    const fn new() -> Self {
        let mut all = [0.0; 24];
        (all[4], all[9], all[14]) = (1.0, 1.0, 1.0);
        Self(all)
    }

    /// Where the pose and the motion are, for X4.
    fn places(&mut self) -> [Address; 2] {
        let pose = Address::new(self.0.as_mut_ptr() as usize);
        [pose, pose.offset(16 * size_of::<f32>())]
    }
}

/// The switch's value for its text.
fn read(text: &[u8]) -> u32 {
    match text {
        b"0" => COUNTS,
        b"1" => ON,
        _ => 0,
    }
}

/// The switch.
fn mode() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = read(text.get(..length).unwrap_or(&[]));
    SWITCHED.store(value, Relaxed);
    value
}

/// A step begins (frame thread): X4's calls are ours before the first rope of the session, and still ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if mode() != 0 => {
            [&ENDS, &SUM, &ELSE, &MOST]
                .into_iter()
                .chain(LAST.iter().flatten())
                .for_each(|own| own.store(0, Relaxed));
            ARMED.store(if arm() { 1 } else { 2 }, Relaxed);
        }
        1 if !SITES.iter().all(Site::owned) => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// Before a session begins: both calls are X4's own, or ours from the last one, and all that is asked is there.
pub(crate) fn prepared() -> bool {
    let is_known = |site: &Site| !matches!(site.state(), SiteState::Foreign);
    mode() != ON || (aimed() && SITES.iter().all(is_known))
}

/// Both calls go to `state` through a jump of ours; or false, and nothing is changed.
fn arm() -> bool {
    aimed() && (SITES.iter().all(Site::installed) || Set::all_or_none(&SITES).install())
}

/// What goes into both calls is ready. False: our jump has no room near them, or X4's twin is not there.
fn aimed() -> bool {
    if SITES.iter().any(Site::installed) {
        return SITES.iter().all(Site::installed);
    }
    let code = Code::of(state as Published);
    let aim = |to| SITES.iter().zip(&CALLS).for_each(|(site, call)| site.aim_call(call, c"rope_state", to));
    aim(None);
    let reach = |start: Code| SITES.iter().all(|site| site.reaches(start));
    let Some(stub) = STUB.get().or_else(|| Stub::near(&CALLS[0], code, reach)) else { return false };
    STUB.set(Some(stub));
    aim(Some(stub.code()));
    reach(stub.code()) && image::mapped(LIVE)
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    ARMED.store(0, Relaxed);
    !SITES.iter().any(Site::installed) || Set::all_or_none(&SITES).restore()
}

/// In the place of X4's question: `thing` comes onto a rope or off it, and its new mover begins with the answer.
extern "C" fn state(thing: Address, pose: Address, motion: Address, against: Address, a: u8, b: u8) {
    let Some(published) = image::address(PUBLISHED).as_c_fn::<Published>() else { return };
    if gate::active() && gate::boot_phase() == 3 && !gate::on_hud_thread() {
        on_ropes::begins(thing); // it still has its old mover
    }
    let is_step = gate::active() && gate::boot_phase() == 3 && !gate::on_hud_thread() && against.is_null();
    let time = tls::block_load::<f64>(thread_state::GAME_TIME).filter(|_| is_step);
    let Some((live, time)) = image::address(LIVE).as_c_fn::<Live>().zip(time) else {
        return published(thing, pose, motion, against, a, b);
    };
    let [mut ours, mut x4s] = [State::new(), State::new()];
    let [at, moves] = ours.places();
    live(thing, at, moves, time, against, a, b);
    let [at, moves] = x4s.places();
    published(thing, at, moves, against, a, b);
    count(thing, &ours.0, &x4s.0);
    if mode() == ON {
        live(thing, pose, motion, time, against, a, b);
    } else {
        published(thing, pose, motion, against, a, b);
    }
}

/// The counters for one thing.
fn count(thing: Address, ours: &[f32; 24], x4s: &[f32; 24]) {
    let key = world_identity::portable_key(thing.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
    let tick = gate::tick();
    if everybodys::is(thing) {
        ENDS.fetch_add(1, Relaxed);
        SUM.fetch_add(told(tick, key, ours), Relaxed);
    }
    if is_same(ours, x4s) {
        return;
    }
    let far = millimetres(ours, x4s);
    let n = ELSE.fetch_add(1, Relaxed) as usize;
    MOST.fetch_max(far, Relaxed);
    LAST[n % NAMED].iter().zip([tick, key, far]).for_each(|(place, word)| place.store(word, Relaxed));
}

/// What one thing adds to the sum in step `tick`.
fn told(tick: u64, key: u64, state: &[f32; 24]) -> u64 {
    let start = lockstep::mix(tick) ^ key;
    state.iter().fold(start, |word, part| lockstep::mix(word ^ u64::from(part.to_bits())))
}

/// Both are the same to the last bit; the fourth number of a row says nothing.
fn is_same(a: &[f32; 24], b: &[f32; 24]) -> bool {
    a.iter().zip(b).enumerate().all(|(at, (a, b))| at % 4 == 3 || a.to_bits() == b.to_bits())
}

/// How far the two places are from each other.
fn millimetres(a: &[f32; 24], b: &[f32; 24]) -> u64 {
    let square =
        a[..3].iter().zip(b).map(|(&a, &b)| (f64::from(a) - f64::from(b)) * (f64::from(a) - f64::from(b)));
    float::to_u64_c(math::sqrt(square.sum::<f64>()) * 1000.0)
}

/// The row's fields, see the head.
pub(crate) fn fields(row: &mut Row<'_>) {
    if mode() == 0 {
        return;
    }
    row.uint("rope_armed", ARMED.load(Relaxed)).u64("rope_ends", ENDS.load(Relaxed));
    row.hex64("rope_sum", SUM.load(Relaxed)).u64("rope_else", ELSE.load(Relaxed));
    row.u64("rope_most", MOST.load(Relaxed)).key("rope_last");
    let all = LAST.each_ref().map(|one| one.each_ref().map(|word| word.load(Relaxed)));
    for [tick, key, far] in all.into_iter().filter(|one| one[0] != 0) {
        row.append_text("+").append_u64(tick).append_text(":").append_hex_u64(key);
        row.append_text(":").append_u64(far);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thing at `place` that goes `speed` along x.
    fn at(place: [f32; 3], speed: f32) -> [f32; 24] {
        let mut all = State::new().0;
        all[..3].copy_from_slice(&place);
        all[16] = speed;
        all
    }

    /// Ours and X4's counted, and nothing for any other text.
    #[test]
    fn the_switch_has_two_values() {
        assert_eq!([&b""[..], b"0", b"1", b"2", b"10"].map(read), [0, COUNTS, ON, 0, 0]);
    }

    /// THE FAULT (row 562, fightin2-0595w10-1, 8,433): a wreck that rests, and its copy from while it drifted, 437 m away.
    #[test]
    fn an_old_copy_of_a_wreck_is_another_state() {
        let rests = at([-2320.83, 5062.16, 18878.23], 0.0);
        let drifted = at([-2024.81, 5244.15, 19143.89], 5.7);
        assert!(!is_same(&rests, &drifted) && is_same(&rests, &rests));
        assert!((437_000..438_000).contains(&millimetres(&rests, &drifted)));
        let drifts_here = at([-2320.83, 5062.16, 18878.23], 5.7);
        assert!(!is_same(&rests, &drifts_here), "in the same place, but it moves");
        let mut fourth = rests;
        fourth[19] = 1.0;
        assert!(is_same(&rests, &fourth), "a number that says nothing");
    }

    /// A rope's word hangs on its step, its thing and the state.
    #[test]
    fn a_rope_has_its_own_word() {
        let rests = at([1.0, 2.0, 3.0], 0.0);
        let word = told(8421, 7, &rests);
        assert_eq!(word, told(8421, 7, &rests));
        for other in [told(8422, 7, &rests), told(8421, 8, &rests), told(8421, 7, &at([1.0, 2.0, 3.0], 1.0))]
        {
            assert_ne!(word, other);
        }
    }
}
