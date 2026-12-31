//! The keyed draw (C's erng_frame, erng_run and erng_draw): the refresh delay's draw seeded by (tick, the ship's
//! portable key), at the snapshot load by (0, key) on the load's stream; the thread's word is neither read for the
//! draw nor advanced. Any other frame keeps X4's draw on the thread's word.
use x4::c::Word;
use x4::data::{component, random};
use x4::{Address, gate, lockstep};

use super::c_api::{self, DrawFn};
use super::state::{STATE, bump};
use super::types::{DOMAIN, KEY_NONE, LOAD_STREAM, PHASE_ADMITTED, PHASE_LOADING};
use crate::perf::sector_owner::able;

/// The frame of a keyed draw as (tick, stream): an admitted frame (its tick, stream 0) or the snapshot's load
/// (tick 0, the load's stream, counted); None for any other frame.
pub fn frame() -> Option<(u64, u64)> {
    if gate::active() && gate::boot_phase() == PHASE_ADMITTED {
        return Some((gate::tick(), 0));
    }
    if gate::active() && gate::boot_mode() != 0 && gate::boot_phase() == PHASE_LOADING {
        bump(&STATE.load);
        return Some((0, LOAD_STREAM));
    }
    None
}

/// The ship's portable key and its class; 0 and KEY_NONE without one.
fn ship_key(ship: Address) -> (u64, u32) {
    let mut klass = KEY_NONE;
    let mut key = 0;
    if !ship.is_null()
        && let Some(runtime) = ship.offset(component::RUNTIME_ID.offset).read::<u64>()
        && runtime != 0
    {
        key = c_api::world_identity_key(runtime, &mut klass);
    }
    (key, klass)
}

/// The ship's class (its vtable's 9.00 RVA) when the vtable lies in the image.
fn ship_class(ship: Address) -> Option<u64> {
    if ship.is_null() {
        return None;
    }
    ship.read::<u64>().and_then(c_api::image_rva)
}

/// One draw of `range` for `ship` with `draw` (testable with any draw function).
pub fn run(draw: DrawFn, word: Option<Word<u64>>, range: f32, ship: Address) -> f32 {
    let Some((tick, stream)) = frame() else {
        bump(&STATE.native);
        return c_api::draw_word(draw, word, range);
    };
    keyed(draw, word, range, ship, tick, stream)
}

/// The first refresh also gets a stable seed before the snapshot loads.
pub fn attach_run(draw: DrawFn, word: Option<Word<u64>>, range: f32, ship: Address) -> f32 {
    bump(&STATE.attach_keyed);
    if boot_attach(gate::active(), gate::boot_mode(), gate::boot_phase()) {
        keyed(draw, word, range, ship, 0, super::types::ATTACH_STREAM)
    } else {
        run(draw, word, range, ship)
    }
}

/// True while the initial refresh still belongs to the pre-load stream.
fn boot_attach(active: bool, mode: i32, phase: i32) -> bool {
    active && mode != 0 && phase < PHASE_LOADING
}

/// Check the initial refresh switches to the regular stream at load.
#[test]
fn attach_uses_a_separate_stream_only_before_load() {
    assert!(boot_attach(true, 1, 0));
    assert!(boot_attach(true, 1, 1));
    assert!(!boot_attach(false, 1, 1));
    assert!(!boot_attach(true, 0, 1));
    assert!(!boot_attach(true, 1, PHASE_LOADING));
    assert!(!boot_attach(true, 1, PHASE_ADMITTED));
    assert_ne!(super::types::ATTACH_STREAM, LOAD_STREAM);
}

/// Draw from the ship and step seed, using the class when the ship has no ID yet.
fn keyed(draw: DrawFn, word: Option<Word<u64>>, range: f32, ship: Address, tick: u64, stream: u64) -> f32 {
    let (key, klass) = ship_key(ship);
    if key == 0 {
        if let Some(class) = ship_class(ship) {
            let mut state = lockstep::seed(DOMAIN, tick, 0, class, 1 + stream, u64::from(KEY_NONE));
            bump(&STATE.fallback);
            return draw(&mut state, range);
        }
        bump(&STATE.unmapped);
        return c_api::draw_word(draw, word, range);
    }
    let mut state = lockstep::seed(DOMAIN, tick, key, stream, 0, u64::from(klass));
    bump(&STATE.keyed);
    draw(&mut state, range)
}

/// The trampoline's target: X4's Random::FloatRange, keyed. X4 has just worked out what `ship` can do, and draws for when it
/// does so next.
pub fn draw(word: Option<Word<u64>>, range: f32, ship: Address) -> f32 {
    let drawn = run(random::function::FLOAT_RANGE.as_c_fn(), word, range, ship);
    able::worked_out(ship);
    drawn
}
