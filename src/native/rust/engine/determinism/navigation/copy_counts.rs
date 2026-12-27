//! X4MP_COPY_COUNTS (default `1`, `stations`): counts what X4's published copy answers where a ship's
//! movement or the radar asks it.
//!
//! X4 publishes places and speeds for the picture, and that copy is each PC's own. Four calls of a ship's
//! movement still read a place and a speed there (0x3df3f0), and nobody knows whether two PCs ever got two
//! answers. Two are counted here:
//!
//! - `speed`: a ship is told to fly at a speed (NavigationController::SetVelocity, 0xea587d);
//! - `other`: a flight controller gets another object (0xea8eab).
//!
//! The third, the ship that another one followed has gone to another sector or out of the world (0xe94cc2), is
//! `left_leader`'s, which counts X4's answers as well (`ll_x4sum`). The fourth, a ship gets a flight
//! controller (0xea51dd), is not counted: the census compares that function whole with X4's bytes.
//!
//! The radar's question for the places of what it scans is counted as well (`radar`).
//!
//! X4's answer stands. Each one is added to a sum with its step and its object: the sums of two PCs are the
//! same as long as no answer was another, and the last answers name the object. 0: nothing is touched.
//! History: docs/native/history/copy_counts.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::lockstep::mix;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, gate, image};

use crate::determinism::creation::world_identity;
use crate::perf::switches;

mod radar;

/// The switch.
const SWITCH: &CStr = c"X4MP_COPY_COUNTS";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// X4's question for an object's place and speed under a parent, out of the published copy.
const PLACE_OF: u32 = 0x003d_f3f0;
/// Our jump's bytes.
const PAGE: usize = 4096;

/// How many calls are counted.
const CALLS: usize = 2;
/// Their names in the row.
const NAMES: [&str; CALLS] = ["cc_speed", "cc_other"];
/// The calls themselves.
static PLACES: [facts::Site; CALLS] = [call_at(0x00ea_587d), call_at(0x00ea_8eab)];
/// The calls, patched.
static SITES: [Site; CALLS] = [const { Site::new() }; CALLS];
/// Their jumps (kept across sessions).
static STUBS: [Cell<Option<Stub<PAGE>>>; CALLS] = [const { Cell::new(None) }; CALLS];
/// Their functions of ours.
const OURS: [PlaceOf; CALLS] = [place_of::<0>, place_of::<1>];

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: tried.
static TRIED: AtomicU32 = AtomicU32::new(0);

/// X4's question: the object, where its place (16 floats) and its speed and spin (8) go, the parent, two
/// bytes.
type PlaceOf = extern "C" fn(usize, usize, usize, usize, u8, u8);
/// A place, a speed and a spin as their bits.
type Answer = [u32; 24];
/// The floats of the place.
const PLACE: usize = 16;

/// How many of the last answers a call keeps.
const KEPT: usize = 2;
/// Of one: the step, the object's key, the answer's word.
const WORDS: usize = 3;
/// What one call answered.
struct Told {
    /// Questions in a step.
    asked: AtomicU64,
    /// The sum of all answers, each with its step and its object.
    sum: AtomicU64,
    /// The last ones, the newest at `(asked - 1) % KEPT`.
    last: [[AtomicU64; WORDS]; KEPT],
}
/// Of each call.
static TOLD: [Told; CALLS] = [const { Told::new() }; CALLS];

impl Told {
    /// Nothing counted.
    const fn new() -> Self {
        Self {
            asked: AtomicU64::new(0),
            sum: AtomicU64::new(0),
            last: [const { [const { AtomicU64::new(0) }; WORDS] }; KEPT],
        }
    }

    /// Everything is 0 again.
    fn clear(&self) {
        self.asked.store(0, Relaxed);
        self.sum.store(0, Relaxed);
        self.last.iter().flatten().for_each(|word| word.store(0, Relaxed));
    }

    /// One more answer. Helpers ask in any order: a sum is the same in each.
    fn add(&self, tick: u64, key: u64, word: u64) {
        self.sum.fetch_add(word, Relaxed);
        let n = self.asked.fetch_add(1, Relaxed) as usize;
        self.last[n % KEPT].iter().zip([tick, key, word]).for_each(|(kept, new)| kept.store(new, Relaxed));
    }

    /// `name=asked:sum` and up to `last` of the last answers, `:step/object/word`.
    fn field(&self, row: &mut Row<'_>, name: &str, last: usize) {
        row.key(name).append_u64(self.asked.load(Relaxed));
        row.append_text(":").append_hex_u64(self.sum.load(Relaxed));
        for one in &self.last[..last] {
            let [tick, key, word] = one.each_ref().map(|w| w.load(Relaxed));
            if tick != 0 {
                row.append_text(":").append_u64(tick).append_text("/").append_hex_u64(key);
                row.append_text("/").append_hex_u64(word & 0xffff_ffff);
            }
        }
    }
}

/// A call of `PLACE_OF`.
const fn call_at(rva: u32) -> facts::Site {
    facts::Site::new(rva, &[], None, PLACE_OF, SiteKind::Call, 0)
}

/// The switch.
fn on() -> bool {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = u32::from(text.get(..length) == Some(&b"1"[..]));
    SWITCHED.store(value, Relaxed);
    value != 0
}

/// A step begins (frame thread, no pathing pass runs): the calls are ours before the first one of the session
/// is made.
pub(crate) fn step_begin() {
    if TRIED.load(Relaxed) == 0 && on() {
        TRIED.store(1, Relaxed);
        TOLD.iter().for_each(Told::clear);
        for call in 0..CALLS {
            // one that cannot be ours stays X4's: the row says so
            let _ = take(&SITES[call], &PLACES[call], &STUBS[call], Code::of(OURS[call]));
        }
        radar::begin();
    }
}

/// X4's call goes to ours through a jump; or false, and nothing is changed.
fn take(site: &Site, place: &'static facts::Site, kept: &Cell<Option<Stub<PAGE>>>, ours: Code) -> bool {
    if site.installed() {
        return true;
    }
    site.aim_call(place, c"copy_counts", None);
    let Some(stub) = kept.get().or_else(|| Stub::near(place, ours, |start| site.reaches(start))) else {
        return false;
    };
    kept.set(Some(stub));
    site.aim_call(place, c"copy_counts", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    TRIED.store(0, Relaxed);
    SITES.iter().fold(radar::restore(), |ok, site| (!site.installed() || site.restore()) && ok)
}

/// In the place of X4's question at call `CALL`: X4 answers, the answer is counted.
extern "C" fn place_of<const CALL: usize>(
    object: usize,
    place: usize,
    speed: usize,
    parent: usize,
    flag: u8,
    with_speed: u8,
) {
    let Some(own) = image::address(PLACE_OF).as_c_fn::<PlaceOf>() else { return };
    own(object, place, speed, parent, flag, with_speed);
    if !in_step() {
        return;
    }
    let (place, speed) = (Address::new(place), Address::new(speed));
    let answer: Answer = core::array::from_fn(|i| {
        let (from, at) = if i < PLACE { (place, i) } else { (speed, i - PLACE) };
        from.offset(at * 4).load_plain::<u32>()
    });
    let (tick, key) = (gate::tick(), key_of(Address::new(object)));
    TOLD[CALL].add(tick, key, word_of(tick, key, &answer));
}

/// The session's step runs.
fn in_step() -> bool {
    gate::active() && gate::boot_phase() == 3 && gate::tick() != 0
}

/// An object's name on every PC.
fn key_of(object: Address) -> u64 {
    world_identity::portable_key(object.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// What one answer adds to the sum. The fourth float of every vector is left out: it is padding, and can be
/// another one on each PC.
fn word_of(tick: u64, key: u64, answer: &Answer) -> u64 {
    let parts = answer.chunks_exact(4).flat_map(|vector| &vector[..3]);
    parts.fold(mix(tick) ^ key, |word, &part| mix(word ^ u64::from(part)))
}

/// The status row's fields: `cc_armed` (bit 0 is the first call), then of each call `asked:sum` and its last
/// answers `:step/object/word`; then the radar's.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !on() {
        return;
    }
    let armed = SITES.iter().enumerate().fold(0, |bits, (i, site)| bits | u32::from(site.installed()) << i);
    row.uint("cc_armed", armed);
    NAMES.into_iter().zip(&TOLD).for_each(|(name, told)| told.field(row, name, KEPT));
    radar::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer's word hangs on its step, its object and every float of the place and the speed, not on the
    /// padding.
    #[test]
    fn an_answer_has_its_own_word() {
        let answer: Answer = core::array::from_fn(|i| i as u32);
        let word = word_of(6165, 7, &answer);
        assert_eq!(word, word_of(6165, 7, &answer));
        assert_ne!(word, word_of(6166, 7, &answer));
        assert_ne!(word, word_of(6165, 8, &answer));
        for i in 0..answer.len() {
            let mut other = answer;
            other[i] ^= 1;
            assert_eq!(word == word_of(6165, 7, &other), i % 4 == 3, "float {i}");
        }
    }
}
