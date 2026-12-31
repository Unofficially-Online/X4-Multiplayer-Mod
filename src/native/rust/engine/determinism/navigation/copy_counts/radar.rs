//! What the radar gets for the place of a thing in its sector, out of X4's published copy (0x10cb052, in the
//! maker of its scan's entries, 0x10caef0). With the radar's search beside the menus (X4MP_PATH_EARLY=3) the call is
//! `radar_beside`'s, and nothing is counted here.
//!
//! Whom a pilot can see is decided there, by the distances of these places. X4's answer stands. `cc_radar`
//! has all of them, `cc_wreck` those of dead ships: nothing steers a dead ship any more, so its copy is as old
//! as the last request for it. `cc_wreck_off` is the one that was furthest from the simulation's place.
//!
//! `cc_radar_sums` and `cc_radar_keyed` name the thing: sixteen sums each, by the last hex digit of the
//! thing's key, of the answers' words and of the words times the key. One thing with another place on one PC
//! is one unlike cell, and there the difference of the second sum is that of the first times the key.
//! `cc_radar_mm` has the sums of the places' three coordinates in mm: how far, or only another turn.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, linear_deceleration_controller, positional, thread_state};
use x4::facts::{self, SiteKind};
use x4::guard::{self, Filter};
use x4::hook::Code;
use x4::lockstep::mix;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, float, gate, image, math, tls};

use super::{PAGE, Told, in_step, key_of};
use crate::perf::pipe_path::early;

/// X4's question for an object's place under a parent, out of the published copy.
const PLACE_IN: u32 = 0x003d_de10;
/// The radar's call of it.
static PLACE: facts::Site = facts::Site::new(0x010c_b052, &[], None, PLACE_IN, SiteKind::Call, 0);
/// The call, patched.
static SITE: Site = Site::new();
/// Its jump (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);

/// X4's question: the object, where its place goes (16 floats, composed into what stands there), the
/// parent, 0.
type PlaceIn = extern "C" fn(usize, usize, usize, usize) -> usize;
/// X4's live question: the object, the place, the game time, the parent, 0.
type PlaceAt = extern "C" fn(usize, *mut Place, f64, usize, u8);
/// A place as X4 wants it: where, then the three axes.
#[repr(C, align(16))]
struct Place([f32; 16]);
/// No place, no turn.
const HERE: [f32; 16] = [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// All answers.
static ALL: Told = Told::new();
/// The cells: the answers' words, and the words times their keys, each by the last hex digit of the key.
static CELLS: [[AtomicU64; 16]; 2] = [const { [const { AtomicU64::new(0) }; 16] }; 2];
/// The places' coordinates in mm.
static MM: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Those for dead ships.
static WRECKS: Told = Told::new();
/// The dead ship whose copy was furthest from the simulation: how far in cm, the step, its key.
static OFF: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// A session's first step: the call is ours, the counts are 0.
pub(super) fn begin() {
    ALL.clear();
    WRECKS.clear();
    CELLS.iter().flatten().chain(&MM).for_each(|sum| sum.store(0, Relaxed));
    OFF.iter().for_each(|word| word.store(0, Relaxed));
    if !SITE.installed() && !early::asks_for_radar_beside() {
        // the row says when it stays X4's
        let _ = super::take(&SITE, &PLACE, &STUB, Code::of(place_in as PlaceIn));
    }
}

/// At the gate's stop.
pub(super) fn restore() -> bool {
    !SITE.installed() || SITE.restore()
}

/// In the place of the radar's question: X4 answers, the answer is counted (the radar's thread).
extern "C" fn place_in(object: usize, place: usize, parent: usize, flag: usize) -> usize {
    let Some(own) = image::address(PLACE_IN).as_c_fn::<PlaceIn>() else { return 0 };
    let result = own(object, place, parent, flag);
    if in_step() {
        let (thing, answer) = (Address::new(object), Address::new(place).load_plain::<[f32; 16]>());
        let (tick, key) = (gate::tick(), key_of(thing));
        let word = word_of(key, &answer);
        ALL.add(tick, key, word);
        let cell = (key & 15) as usize;
        CELLS[0][cell].fetch_add(word, Relaxed);
        CELLS[1][cell].fetch_add(word.wrapping_mul(key), Relaxed);
        MM.iter().zip(&answer).for_each(|(sum, &at)| {
            sum.fetch_add(mm(at), Relaxed);
        });
        if thing.offset(component::CREATION_MODE).load_plain::<u32>() != 0 {
            WRECKS.add(tick, key, word);
            if let Some(off) = off_by(thing, parent, &answer) {
                keep_furthest(off, tick, key);
            }
        }
    }
    result
}

/// What one answer adds to the sum, without its step: the radar's pass runs beside others. The fourth float of
/// every vector is padding.
fn word_of(key: u64, answer: &[f32; 16]) -> u64 {
    let parts = answer.chunks_exact(4).flat_map(|vector| &vector[..3]);
    parts.fold(mix(key), |word, part| mix(word ^ u64::from(part.to_bits())))
}

/// A coordinate in whole mm, as a word whose sums and differences are right for negative ones too.
fn mm(at: f32) -> u64 {
    float::to_i64_c(f64::from(at) * 1000.0).cast_unsigned()
}

/// How far (cm) the published place of a drifting wreck is from the simulation's at this thread's time. Only
/// of one with a wreck's own drift: its place is a formula of the time, asking for it changes nothing.
fn off_by(wreck: Address, parent: usize, published: &[f32; 16]) -> Option<u64> {
    let controller = wreck.offset(positional::MOVEMENT_CONTROLLER).read::<Address>()?;
    if controller.is_null() {
        return None;
    }
    let drifts = image::address(linear_deceleration_controller::global::VTABLE.rva);
    let block = tls::x4_block();
    if controller.read::<Address>()? != drifts
        || block.is_null()
        || block.offset(thread_state::INITIALIZED).load_plain::<u8>() == 0
    {
        return None;
    }
    let time = block.offset(thread_state::GAME_TIME).load_plain::<f64>();
    let ask = image::address(component::function::TRANSFORM_RELATIVE_TO.rva).as_c_fn::<PlaceAt>()?;
    let mut live = Place(HERE);
    guard::catch(Filter::Any, || ask(wreck.value(), &raw mut live, time, parent, 0)).ok()?;
    Some(apart(published, &live.0))
}

/// The distance of two places in whole cm.
fn apart(a: &[f32; 16], b: &[f32; 16]) -> u64 {
    let steps = a[..3].iter().zip(b).map(|(&a, &b)| f64::from(a) - f64::from(b));
    float::to_u64_c(math::sqrt(steps.map(|step| step * step).sum::<f64>()) * 100.0)
}

/// The furthest one is kept (one thread writes).
fn keep_furthest(off: u64, tick: u64, key: u64) {
    if off > OFF[0].load(Relaxed) {
        OFF.iter().zip([off, tick, key]).for_each(|(kept, new)| kept.store(new, Relaxed));
    }
}

/// The status row's fields.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("cc_radar_armed", u32::from(SITE.installed()));
    ALL.field(row, "cc_radar", 0);
    let named = [("cc_radar_sums", &CELLS[0][..]), ("cc_radar_keyed", &CELLS[1]), ("cc_radar_mm", &MM)];
    for (name, sums) in named {
        row.key(name);
        for (i, sum) in sums.iter().enumerate() {
            row.append_text(if i == 0 { "" } else { "/" }).append_hex_u64(sum.load(Relaxed));
        }
    }
    WRECKS.field(row, "cc_wreck", super::KEPT);
    let [off, tick, key] = OFF.each_ref().map(|word| word.load(Relaxed));
    row.key("cc_wreck_off").append_u64(off);
    if tick != 0 {
        row.append_text(":").append_u64(tick).append_text("/").append_hex_u64(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place's word hangs on its object and on every float but the padding.
    #[test]
    fn a_place_has_its_own_word() {
        let word = word_of(7, &HERE);
        assert_ne!(word, word_of(8, &HERE));
        for i in 0..HERE.len() {
            let mut other = HERE;
            other[i] += 0.5;
            assert_eq!(word == word_of(7, &other), i % 4 == 3, "float {i}");
        }
    }

    /// The two sums of a cell name the one thing that got another place, however often it was asked for: the
    /// second difference is the first one times the key.
    #[test]
    fn the_sums_name_the_thing() {
        let sums = |moved: f32| {
            [0x17_u64, 0x27, 0x001e_67c7].iter().fold([0_u64; 2], |sums, &key| {
                let mut there = HERE;
                there[0] = if key == 0x27 { moved } else { 5.0 };
                let word = word_of(key, &there);
                (0..3).fold(sums, |[words, keyed], _| {
                    [words.wrapping_add(word), keyed.wrapping_add(word.wrapping_mul(key))]
                })
            })
        };
        let (one, other) = (sums(1.0), sums(1.5));
        let [words, keyed] = [0, 1].map(|i| one[i].wrapping_sub(other[i]));
        assert_ne!(words, 0);
        assert_eq!(keyed, words.wrapping_mul(0x27));
    }

    /// Sums of mm are right over zero.
    #[test]
    fn coordinates_are_summed_in_mm() {
        assert_eq!(mm(1.5), 1500);
        assert_eq!(mm(-1.5).wrapping_add(mm(1.25)).cast_signed(), -250);
    }

    /// The distance is that of the places, not of the axes, in cm.
    #[test]
    fn two_places_are_apart_in_cm() {
        let mut there = HERE;
        (there[0], there[2], there[5]) = (3.0, -4.0, 9.0);
        assert_eq!(apart(&HERE, &there), 500);
        assert_eq!(apart(&there, &there), 0);
    }
}
