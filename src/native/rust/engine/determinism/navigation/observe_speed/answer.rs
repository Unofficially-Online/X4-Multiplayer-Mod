//! The speed a craft in the move "observe" gets for its target, and what is counted of it (the pathing pass's threads).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::lockstep::mix;
use x4::{Address, Row, float, gate, image, math};

use super::{ON, SPEED_OF};
use crate::determinism::creation::world_identity;
use crate::determinism::navigation::path_transforms::{STANDS, Speed, asking_ship, speed_read};

/// X4's question: the object, where its speed and its spin are added, up to which parent (0: its own alone), one more
/// that nobody reads, 1: published.
pub(super) type SpeedOf = extern "C" fn(usize, usize, usize, usize, u8);

/// What happened (the status row): `COUNT_NAMES`.
static COUNTS: [AtomicU64; COUNT_NAMES.len()] = [const { AtomicU64::new(0) }; COUNT_NAMES.len()];
/// Their names: questions; targets that stand; those that stand and the published copy says they fly, or the other way
/// round; other speeds that are not the published ones (a step older, mostly); speeds nobody could tell; questions
/// outside a step (X4's own answer).
const COUNT_NAMES: [&str; 6] = ["os_asked", "os_stand", "os_left", "os_unlike", "os_untold", "os_other"];
/// Questions in a step.
const ASKED: usize = 0;
/// Targets that stand.
const STAND: usize = 1;
/// One of the two answers has a direction, the other has none.
const LEFT: usize = 2;
/// Both have one, and they are not the same.
const UNLIKE: usize = 3;
/// Nobody could tell the speed.
const UNTOLD: usize = 4;
/// Questions outside a step.
const OTHER: usize = 5;
/// The sum of all answers, each with its step, its craft and its target: the same on every client.
static SUM: AtomicU64 = AtomicU64::new(0);

/// How many of the `LEFT` ones the row names.
const NAMED: usize = 4;
/// Of one: the step, the craft's key, the target's, the published speed and the simulation's in cm/s.
const WORDS: usize = 5;
/// The last ones, the newest at `(LEFT's count - 1) % NAMED`.
static LAST: [[AtomicU64; WORDS]; NAMED] = [const { [const { AtomicU64::new(0) }; WORDS] }; NAMED];

/// One more of `count`; how many there were.
fn bump(count: usize) -> u64 {
    COUNTS[count].fetch_add(1, Relaxed)
}

/// The session's step runs: the simulation answers. Everywhere else X4 does.
fn in_step() -> bool {
    gate::active() && gate::boot_phase() == 3 && gate::tick() != 0
}

/// It has a direction: X4 divides by the length plus next to nothing, so a creeping ship has one too.
fn flies(speed: &Speed) -> bool {
    speed[..3].iter().any(|&part| part != 0.0)
}

/// Which count two answers belong to; None: they are the same.
fn unlike(published: &Speed, ours: &Speed) -> Option<usize> {
    if flies(published) != flies(ours) {
        Some(LEFT)
    } else if published[..3] != ours[..3] {
        Some(UNLIKE)
    } else {
        None
    }
}

/// The length of a speed in whole cm/s (a row's number).
fn length(speed: &Speed) -> u64 {
    let square = speed[..3].iter().map(|&part| f64::from(part) * f64::from(part)).sum::<f64>();
    float::to_u64_c(math::sqrt(square) * 100.0)
}

/// What one answer adds to the sum in step `tick`.
fn told(tick: u64, craft: u64, target: u64, speed: &Speed) -> u64 {
    speed[..3]
        .iter()
        .fold(mix(tick) ^ mix(craft) ^ target, |word, part| mix(word ^ u64::from(part.to_bits())))
}

/// In the place of X4's question in the step of the move "observe".
pub(super) extern "C" fn speed_of(target: usize, out: usize, up_to: usize, unread: usize, published: u8) {
    let Some(own) = image::address(SPEED_OF).as_c_fn::<SpeedOf>() else { return };
    let at = Address::new(out);
    let before = at.load_plain::<Speed>();
    own(target, out, up_to, unread, published);
    if !in_step() {
        bump(OTHER);
        return;
    }
    let x4s: Speed = {
        let after = at.load_plain::<Speed>();
        core::array::from_fn(|i| after[i] - before[i])
    };
    let target = Address::new(target);
    let ours = speed_read(target).unwrap_or_else(|| {
        bump(UNTOLD);
        STANDS
    });
    if super::mode() == ON {
        at.store_plain::<Speed>(core::array::from_fn(|i| before[i] + ours[i]));
    }
    count(target, &x4s, &ours);
}

/// The counters and the sum for one question.
fn count(target: Address, x4s: &Speed, ours: &Speed) {
    let key = |id: u64| world_identity::portable_key(id);
    let (craft, target) =
        (key(asking_ship()), key(target.offset(component::RUNTIME_ID.offset).load_plain::<u64>()));
    let tick = gate::tick();
    bump(ASKED);
    if !flies(ours) {
        bump(STAND);
    }
    SUM.fetch_add(told(tick, craft, target, ours), Relaxed); // helpers ask in any order: a sum is the same in each
    let Some(kind) = unlike(x4s, ours) else { return };
    let n = bump(kind) as usize;
    if kind == LEFT {
        let words = [tick, craft, target, length(x4s), length(ours)];
        LAST[n % NAMED].iter().zip(words).for_each(|(place, word)| place.store(word, Relaxed));
    }
}

/// Nothing happened yet (a session begins).
pub(super) fn forget() {
    COUNTS.iter().chain(LAST.iter().flatten()).for_each(|word| word.store(0, Relaxed));
    SUM.store(0, Relaxed);
}

/// The status row's fields; `os_last`: the last targets of `os_left`, `step:craft:target:published/simulation's` with
/// the speeds in cm/s.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, count) in COUNT_NAMES.into_iter().zip(&COUNTS) {
        row.u64(name, count.load(Relaxed));
    }
    row.hex64("os_sum", SUM.load(Relaxed)).key("os_last");
    let mut none = true;
    for [tick, craft, target, x4s, ours] in LAST.each_ref().map(|one| one.each_ref().map(|w| w.load(Relaxed)))
    {
        if tick == 0 {
            continue;
        }
        if !none {
            row.append_text(",");
        }
        none = false;
        row.append_u64(tick).append_text(":").append_hex_u64(craft);
        row.append_text(":").append_hex_u64(target);
        row.append_text(":").append_u64(x4s).append_text("/").append_u64(ours);
    }
    if none {
        row.append_text("-");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A speed along x.
    fn along(x: f32) -> Speed {
        [x, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    }

    /// A parked ship whose published speed is the one of its last flight is the case this module is for; a speed that
    /// is only a step older is another one.
    #[test]
    fn a_speed_left_over_is_told_from_an_older_one() {
        assert_eq!(unlike(&along(84.0), &STANDS), Some(LEFT));
        assert_eq!(unlike(&STANDS, &along(84.0)), Some(LEFT));
        assert_eq!(unlike(&along(84.0), &along(84.5)), Some(UNLIKE));
        assert_eq!(unlike(&along(84.0), &along(84.0)), None);
        assert_eq!(unlike(&STANDS, &along(-0.0)), None);
    }

    /// A creeping ship has a direction, a spin alone has none.
    #[test]
    fn any_speed_but_none_has_a_direction() {
        assert!(flies(&along(1e-6)));
        assert!(!flies(&STANDS) && !flies(&[0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]));
    }

    /// An answer's word hangs on its step, its craft, its target and the speed.
    #[test]
    fn an_answer_has_its_own_word() {
        let word = told(6165, 7, 9, &along(1.0));
        assert_eq!(word, told(6165, 7, 9, &along(1.0)));
        for other in [
            told(6166, 7, 9, &along(1.0)),
            told(6165, 8, 9, &along(1.0)),
            told(6165, 7, 8, &along(1.0)),
            told(6165, 7, 9, &STANDS),
        ] {
            assert_ne!(word, other);
        }
    }

    /// The row's numbers are whole cm/s.
    #[test]
    fn a_length_in_whole_centimetres() {
        assert_eq!(length(&[3.0, 0.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0]), 500);
        assert_eq!(length(&STANDS), 0);
    }
}
