//! X4MP_NOISE_WORD (default `1`, `stations`): what X4 throws for the noises, the glow and the moving parts of a thing
//! costs the simulation no number.
//!
//! When X4 lays a thing out it begins that thing's noises, a station's hum or a bay's machines: for each it throws when
//! it is heard next (0x759f80), one or two numbers of the word all share. It lays a thing out when somebody comes near,
//! or when it is shown for the first time. And when a module, a satellite or a detector goes on or off, it throws how
//! long its glow takes (0x752430, 0x7525a0), if the attention it has here is high enough. With sectors that have an
//! owner both are each PC's own. So one PC threw more than the other, and whoever throws behind it in that step has
//! another number on each PC, until the word is laid anew with the next step.
//!
//! MEASURED (the LEAD, 80 games of 0584 to 0592): the common word was unlike in 15 of 15,612 rows and alike in the
//! next one. courses428-0592: in step 2,900 ten animation files were loaded and ten bodies posed on PC 2 alone, which
//! threw once more; in 3,440 eleven and twelve on PC 1 alone, which threw three times more. READING: that way of X4's
//! (0x754770) begins the noises, too (0x759c10). INFERENCE: these are the throws. None of those games parted by it.
//!
//! Here each of the three throws from a word of its own, of the step, the thing and the noise, so it is the same
//! wherever the thing is laid out in one step, and the common word stands behind it where it stood before. X4 begins a
//! noise once more when it was heard (0x753c40), through the same door; that is an event, which has its own word anyway
//! (`event_rng`).
//!
//! THE MOVING PARTS. MEASURED (noise402-0594, with the three above, both logs, the word of every step): 7 of 12,097 steps
//! were unlike still, six by one throw and one by five. In each of them one PC alone lays things out, and the odd throw
//! lies before or behind that thing's effects, not in them. READING: the last that X4 does for a thing it lays out is to
//! begin its moving parts (0x754d30). A part's plan may have several states to begin with, each with a weight; which one
//! it is X4 throws where it makes the plan (0x11692af), one number a part. The later picks have their own word since long
//! (`anim_clock`), this one had none. INFERENCE: that is the throw. So the whole beginning of a thing's parts has a word
//! of its own here, too. Which state a part begins with is the same on every PC that lays the thing out in this step.
//!
//! Not `1`: X4's own, on every PC. The same value on every client. A client that can not put it in ends the session
//! (`stations::refused`).
//!
//! In the PERF_NOW row, each PC's own: `sown_nz_on` 1 it stands, 2 it could not be put in; `sown_nz_noises`,
//! `sown_nz_glows`; `sown_nz_owned`, those of things in a sector with an owner; `sown_nz_kept`, those that would have
//! left the common word elsewhere. Above 0 says that this stands. `sown_nz_parts`, things whose parts began, and
//! `sown_nz_parts_kept`, those of them that threw: above 0 says that the second half stands.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::facts::{Site, SiteKind};
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, Row, gate, guard, lockstep, tls};

use super::wake_spot::{in_step, key_of};
use crate::perf::{sector_owner, switches};

/// The switch.
const SWITCH: &CStr = c"X4MP_NOISE_WORD";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;

/// A noise of a thing is heard next: the thing, the noise (its name's hash first), how, where from, whether now as well.
/// 0: it has none of that name.
type Noise = extern "C" fn(Address, Address, u32, usize, u8) -> u64;
/// A thing's glow goes on or off: the thing, whether slowly.
type Glow = extern "C" fn(Address, u8);
/// The moving parts of a thing begin: the thing.
type Parts = extern "C" fn(Address);

/// `mov rax, rsp; mov [rax + 8], rbx`: how the first begins.
const NOISE_HEAD: &[u8] = &[0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x08];
/// `mov [rsp + 0x20], rbx`: how the two others do.
const GLOW_HEAD: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x20];
/// `mov [rsp + 0x10], rbx`: how the last does.
const PARTS_HEAD: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x10];
/// Where the first is: the page with our ways lies near it. `Doors` looks at each head before it takes it.
static PLACE: Site = Site::new(0x0075_9f80, NOISE_HEAD, None, 0, SiteKind::Entry, 0);
/// The glow goes off,
const GLOW_OFF: u32 = 0x0075_2430;
/// or on.
const GLOW_ON: u32 = 0x0075_25a0;
/// A thing's parts begin.
const PARTS: u32 = 0x0075_4d30;

/// The domain of these words.
const DOMAIN: u64 = 0x5834_4c4e_4f49_5345;

/// What throws, by its door.
#[derive(Clone, Copy)]
enum What {
    /// A noise.
    Noise,
    /// A glow that goes off.
    Off,
    /// One that goes on.
    On,
    /// The parts that move.
    Parts,
}

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// The four.
static DOORS: Doors<4> = Doors::untaken();
/// See the head of the file.
static NOISES: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static GLOWS: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static OWNED: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static BEGUN_KEPT: AtomicU64 = AtomicU64::new(0);

/// The switch's value for its text; unset (no build of ours: the native Linux X4) is X4's own.
fn read(text: &[u8]) -> u32 {
    u32::from(text == b"1")
}

/// Ours is wanted.
fn is_wanted() -> bool {
    if SWITCHED.load(Relaxed) == UNREAD {
        let mut text = [0; 8];
        let length = switches::setting(SWITCH, &mut text) as usize;
        SWITCHED.store(read(text.get(..length).unwrap_or(&[])), Relaxed);
    }
    SWITCHED.load(Relaxed) == 1
}

/// The word `what` throws from in `step` for the thing `key`; `name`: which of its noises.
const fn word(step: u64, key: u64, what: What, name: u64) -> u64 {
    lockstep::seed(DOMAIN, step, key, what as u64, name, 0)
}

/// `throws` with `own` as the word that `read` and `put` have; what stood there before stands there again, also when X4
/// unwinds. `kept` hears whether it would have been another one: whether something was thrown.
pub(super) fn around<R: Default>(
    own: u64,
    read: impl Fn() -> Option<u64>,
    put: impl Fn(u64),
    kept: impl FnOnce(bool),
    throws: impl FnOnce() -> R,
) -> R {
    let Some(before) = read() else { return throws() };
    put(own);
    guard::finally(throws, || {
        kept(read() != Some(own));
        put(before);
    })
}

/// X4's `throws` for `thing`, in a step with a word of its own.
fn apart<R: Default>(thing: Address, what: What, name: u64, throws: impl FnOnce() -> R) -> R {
    if !in_step() {
        return throws();
    }
    let (count, threw) = match what {
        What::Noise => (&NOISES, &KEPT),
        What::Off | What::On => (&GLOWS, &KEPT),
        What::Parts => (&BEGUN, &BEGUN_KEPT),
    };
    count.fetch_add(1, Relaxed);
    if !matches!(what, What::Parts) {
        OWNED.fetch_add(sector_owner::has_owner(thing).into(), Relaxed);
    }
    let kept = |is_thrown: bool| _ = threw.fetch_add(is_thrown.into(), Relaxed);
    let own = word(gate::tick(), key_of(thing.value()), what, name);
    around(own, tls::random_word, |word| _ = tls::set_random_word(word), kept, throws)
}

/// In the place of X4's first.
extern "C" fn on_noise(thing: Address, noise: Address, how: u32, from: usize, now: u8) -> u64 {
    let x4 = || DOORS.x4::<Noise>(0).map_or(0, |x4| x4(thing, noise, how, from, now));
    apart(thing, What::Noise, noise.read::<u64>().unwrap_or(0), x4)
}

/// X4's own behind `door`, one of the last two.
fn x4s_glow(door: usize, thing: Address, slowly: u8) {
    if let Some(x4) = DOORS.x4::<Glow>(door) {
        x4(thing, slowly);
    }
}

/// In the place of X4's second.
extern "C" fn on_glow_off(thing: Address, slowly: u8) {
    apart(thing, What::Off, 0, || x4s_glow(1, thing, slowly));
}

/// In the place of X4's third.
extern "C" fn on_glow_on(thing: Address, slowly: u8) {
    apart(thing, What::On, 0, || x4s_glow(2, thing, slowly));
}

/// In the place of X4's fourth.
extern "C" fn on_parts(thing: Address) {
    let x4 = || {
        if let Some(x4) = DOORS.x4::<Parts>(3) {
            x4(thing);
        }
    };
    apart(thing, What::Parts, 0, x4);
}

/// Where, and what stands there.
fn doors() -> [Door; 4] {
    [
        Door { at: PLACE.rva, head: NOISE_HEAD, ours: Code::of::<Noise>(on_noise) },
        Door { at: GLOW_OFF, head: GLOW_HEAD, ours: Code::of::<Glow>(on_glow_off) },
        Door { at: GLOW_ON, head: GLOW_HEAD, ours: Code::of::<Glow>(on_glow_on) },
        Door { at: PARTS, head: PARTS_HEAD, ours: Code::of::<Parts>(on_parts) },
    ]
}

/// At the start of a step, on the frame thread: the four are ours, tried once a session.
pub(crate) fn step_begin() {
    if is_wanted() {
        DOORS.take(&PLACE, doors);
    }
}

/// This client could not take X4's functions: the others throw otherwise.
pub(crate) fn refused() -> bool {
    is_wanted() && DOORS.state() == 2
}

/// X4's functions back, at the gate's stop; the counts begin anew with the next session.
pub(crate) fn restore() -> bool {
    [&NOISES, &GLOWS, &OWNED, &KEPT, &BEGUN, &BEGUN_KEPT]
        .into_iter()
        .for_each(|count| count.store(0, Relaxed));
    DOORS.give_back(doors)
}

/// The part of the PERF_NOW row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("sown_nz_on", DOORS.state());
    row.u64("sown_nz_noises", NOISES.load(Relaxed)).u64("sown_nz_glows", GLOWS.load(Relaxed));
    row.u64("sown_nz_owned", OWNED.load(Relaxed)).u64("sown_nz_kept", KEPT.load(Relaxed));
    row.u64("sown_nz_parts", BEGUN.load(Relaxed)).u64("sown_nz_parts_kept", BEGUN_KEPT.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;

    use super::*;

    /// X4's next number of a word.
    fn thrown(word: &Cell<u64>) -> u64 {
        let next = word.get().wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        word.set(next.rotate_right(30));
        word.get()
    }

    /// `throws` as many numbers as X4 does for a noise, with a word of its own; whether some were.
    fn noise(word: &Cell<u64>, own: u64, throws: u32) -> bool {
        let is_kept = Cell::new(false);
        let x4 = || (0..throws).for_each(|_| _ = thrown(word));
        around(own, || Some(word.get()), |to| word.set(to), |is| is_kept.set(is), x4);
        is_kept.get()
    }

    /// THE FAULT, as in step 3,440: a thing is laid out on one PC alone, with three throws for its noises. Whoever throws
    /// next has the same number on both now, and had another one.
    #[test]
    fn a_noise_on_one_pc_alone_costs_no_common_number() {
        let [here, there] = [const { Cell::new(0x27ca_1daa_0b93_34e6_u64) }; 2];
        (0..3).for_each(|_| _ = thrown(&here));
        assert_ne!(thrown(&here), thrown(&there), "as X4 has it");
        let [here, there] = [const { Cell::new(0x27ca_1daa_0b93_34e6_u64) }; 2];
        assert!(noise(&here, word(3440, 0x5_2517, What::Noise, 7), 3));
        assert_eq!(thrown(&here), thrown(&there));
    }

    /// THE FAULT, as in step 5,056: a thing's effects are made, which put the word back, and then its parts begin, one of
    /// them with a throw. That thing is laid out on one PC alone.
    #[test]
    fn parts_that_begin_on_one_pc_alone_cost_no_common_number() {
        let [here, there] = [const { Cell::new(0x7726_d0a8_2073_8868_u64) }; 2];
        _ = thrown(&here);
        assert_eq!(here.get(), 0x03a8_4e5d_784b_6cad, "the word of that step on PC 2");
        assert_eq!(there.get(), 0x7726_d0a8_2073_8868, "and on PC 1");
        here.set(there.get());
        assert!(noise(&here, word(5056, 0x3_19eb, What::Parts, 0), 1));
        assert_eq!(thrown(&here), thrown(&there));
    }

    /// One that throws nothing is no throw, and a thread without a word of X4's is left alone.
    #[test]
    fn what_throws_nothing_is_not_counted() {
        let word = Cell::new(77);
        assert!(!noise(&word, 5, 0));
        assert_eq!(word.get(), 77);
        let done = around(5, || None, |_| panic!("no word to put"), |_| panic!("none kept"), || 3);
        assert_eq!(done, 3);
    }

    /// A word hangs on the step, the thing, what throws and the noise, and on nothing of one PC's.
    #[test]
    fn each_has_a_word_of_its_own() {
        let all = [
            word(2900, 0x5_2517, What::Noise, 1),
            word(2901, 0x5_2517, What::Noise, 1),
            word(2900, 0x5_253d, What::Noise, 1),
            word(2900, 0x5_2517, What::Noise, 2),
            word(2900, 0x5_2517, What::Off, 0),
            word(2900, 0x5_2517, What::On, 0),
            word(2900, 0x5_2517, What::Parts, 0),
        ];
        for (i, one) in all.iter().enumerate() {
            assert!(!all[..i].contains(one), "{i}");
        }
        assert_eq!(all[0], word(2900, 0x5_2517, What::Noise, 1));
    }

    /// Only `1` is ours.
    #[test]
    fn the_switch_has_one_value() {
        assert_eq!([&b""[..], b"0", b"1", b"2", b"11"].map(read), [0, 0, 1, 0, 0]);
    }

    /// Our jump fits into each head, and no head has a place in it that hangs on where it stands.
    #[test]
    fn the_heads_are_whole() {
        for door in doors() {
            assert!((5..=16).contains(&door.head.len()), "{:x}", door.at);
        }
    }
}
