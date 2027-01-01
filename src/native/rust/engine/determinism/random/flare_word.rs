//! WHETHER A FLARE DRAWS A MISSILE OFF IS THROWN BY A WORD OF THAT MISSILE'S OWN, while sectors have owners.
//!
//! READING: a ship that lets a flare go tells every missile that aims at it, one behind the other (0x4e8750), and each throws
//! once, from one and the same word (0x567880): above what the missile withstands it flies at the flare from then on. So what
//! comes of a missile's throw hangs on how many missiles were told before it, and their order is the one in which they began to
//! aim at the ship on that PC. When the flare has burnt out the missile looks for something to fly at (0x5686d0) and throws again
//! for the nearest flare, now from the word everybody in the step throws from, so by what was thrown before in that step.
//! MEASURED (arms533-0595w7-red, both logs; found by searches): a heatseeker, made alike in 8,838, flew at the ship on PC 1 and
//! at a flare of 8,843 on PC 2. The flare and its number were the same on both, the word at the end of every step to 12,147, too.
//! In 8,983 the ship gave way to the missile on one PC otherwise than on the other, and the game parted. Two more heatseekers of
//! the same pilot were under way. That their order was unlike is INFERENCE: no log had it.
//!
//! So each throws from a word of the step, its own key and the flare's (0: one that has burnt out), the same on every PC. The word
//! that was there comes back behind it: nobody's throws hang on how many missiles there are.
//! `X4MP_FLARE_WORD=0`: X4's own word, on every PC, for the red twin of a test; all is counted the same. A PC that can not put it
//! in ends the session (`stations::refused`). Without owners nothing is put in.
//!
//! In the PERF_NEXT row, each PC's own: `sown_fw_on` 1 it stands, 2 it could not be put in; `sown_fw_asked`, how often a missile
//! was asked, `sown_fw_burnt`, how often that was behind a flare that was no more, or a target; `sown_fw_off`, how often it flew
//! at a flare then. THE SAME ON EVERY PC, where every PC works the sector out and it is not between a hand-over and its opening:
//! `sown_fw_many`, how many of these there were, and `sown_fw_sum`, made of the step, the missile, the flare it was asked about and
//! the one it flies at then. Unlike: a missile was asked on one PC alone, or went another way. `sown_fw_x4s` is made of the word X4
//! had there and of how many missiles were told of that flare before this one, which is all that X4's answer hangs on: UNLIKE WHILE
//! `sown_fw_sum` IS ALIKE SAYS THAT THIS WAS NEEDED.
//!
//! Not covered: the missiles that follow another one when that one ends (0x608650), which throw one behind the other from the
//! word of that event.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::facts::{Site, SiteKind};
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, Row, gate, lockstep, tls};

use super::noise_word::around;
use super::wake_spot::key_of;
use crate::determinism::creation::world_identity;
use crate::perf::sector_owner::{self, craft};
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_FLARE_WORD";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;

/// A missile is told that the ship it aims at let a flare go: the missile, the ship, when, the flare.
type Told = extern "C" fn(Address, Address, f64, Address);
/// A missile looks for something to fly at: the missile, and a word X4 hands through.
type Seeks = extern "C" fn(Address, Address);

/// `mov [rsp + 8], rbx`: how the first begins.
const TOLD_HEAD: &[u8] = &[0x48, 0x89, 0x5c, 0x24, 0x08];
/// `mov rax, rsp; mov [rax + 0x20], rbx`: and the other.
const SEEKS_HEAD: &[u8] = &[0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x20];
/// Where they are.
static TOLD: Site = Site::new(0x0056_7880, TOLD_HEAD, None, 0, SiteKind::Entry, 0);
/// See `TOLD`.
static SEEKS: Site = Site::new(0x0056_86d0, SEEKS_HEAD, None, 0, SiteKind::Entry, 0);
/// In a missile: the runtime ID of the flare it flies at, 0: none.
const FLIES_AT: usize = 0x428;

/// The domain of these words, "X4LFLARE".
const DOMAIN: u64 = 0x5834_4c46_4c41_5245;
/// That of the sum, "X4LFLSUM".
const SUMMED: u64 = 0x5834_4c46_4c53_554d;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// The two.
static DOORS: Doors<2> = Doors::untaken();
/// See the head of the file.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static BURNT: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static OFF: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static MANY: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static X4S: AtomicU64 = AtomicU64::new(0);
/// The flare the last missile was told of, its step,
static TOLD_OF: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// and how many were before that one.
static BEFORE: AtomicU64 = AtomicU64::new(0);

/// The switch's value for its text: on, if it does not say 0.
fn read(text: &[u8]) -> u32 {
    u32::from(text != b"0")
}

/// Each throws from a word of its own.
fn is_on() -> bool {
    if SWITCHED.load(Relaxed) == UNREAD {
        let mut text = [0; 8];
        let length = switches::setting(SWITCH, &mut text) as usize;
        SWITCHED.store(read(text.get(..length).unwrap_or(&[])), Relaxed);
    }
    SWITCHED.load(Relaxed) == 1
}

/// The word the missile with the key `missile` throws from in `step`, for the flare with the key `flare`; 0: behind one.
const fn word(step: u64, missile: u64, flare: u64) -> u64 {
    lockstep::seed(DOMAIN, step, missile, flare, 0, 0)
}

/// What one of them adds to the sum, when it flies `at` a flare then, 0: at none.
const fn summed(step: u64, missile: u64, flare: u64, at: u64) -> u64 {
    lockstep::seed(SUMMED, step, missile, flare, at, 0)
}

/// How many missiles were told of the flare with the key `flare` in `step` before this one. X4 tells them one behind the other.
fn place(step: u64, flare: u64) -> u64 {
    let last = [TOLD_OF[0].swap(step, Relaxed), TOLD_OF[1].swap(flare, Relaxed)];
    let place = if last == [step, flare] { BEFORE.load(Relaxed) + 1 } else { 0 };
    BEFORE.store(place, Relaxed);
    place
}

/// X4's own for `missile`, with a word of its own in a step of the session, and counted. Not on the frame thread alone: X4's
/// word is a thread's, and a shot can look for its target on another one.
fn asked(missile: Address, flare: Address, x4s: impl FnOnce()) {
    let is_in_step = gate::active() && gate::boot_phase() == 3 && gate::tick() != 0;
    let key = if is_in_step { key_of(missile.value()) } else { 0 };
    if key == 0 {
        return x4s();
    }
    let (step, about, before) = (gate::tick(), key_of(flare.value()), tls::random_word());
    let place = if about == 0 { 0 } else { place(step, about) };
    if is_on() {
        around(word(step, key, about), tls::random_word, |word| _ = tls::set_random_word(word), |_| {}, x4s);
    } else {
        x4s();
    }
    let at = missile.offset(FLIES_AT).load_plain::<u64>();
    ASKED.fetch_add(1, Relaxed);
    BURNT.fetch_add(flare.is_null().into(), Relaxed);
    OFF.fetch_add((at != 0).into(), Relaxed);
    if craft::is_everybodys(missile) {
        let at = if at == 0 { 0 } else { world_identity::portable_key(at) };
        MANY.fetch_add(1, Relaxed);
        SUM.fetch_add(summed(step, key, about, at), Relaxed);
        X4S.fetch_add(lockstep::seed(SUMMED, step, key, about, before.unwrap_or(0), 1 + place), Relaxed);
    }
}

/// In X4's place.
extern "C" fn on_told(missile: Address, ship: Address, time: f64, flare: Address) {
    asked(missile, flare, || {
        if let Some(x4) = DOORS.x4::<Told>(0) {
            x4(missile, ship, time, flare);
        }
    });
}

/// In X4's place.
extern "C" fn on_seeks(missile: Address, along: Address) {
    asked(missile, Address::NULL, || {
        if let Some(x4) = DOORS.x4::<Seeks>(1) {
            x4(missile, along);
        }
    });
}

/// Where, and what stands there.
fn doors() -> [Door; 2] {
    [
        Door { at: TOLD.rva, head: TOLD_HEAD, ours: Code::of::<Told>(on_told) },
        Door { at: SEEKS.rva, head: SEEKS_HEAD, ours: Code::of::<Seeks>(on_seeks) },
    ]
}

/// At the start of a step, on the frame thread, in a game whose sectors have owners: they are ours, tried once a session.
pub(crate) fn step_begin() {
    if sector_owner::requested() {
        DOORS.take(&TOLD, doors);
    }
}

/// This client could not take X4's functions: the others throw otherwise.
pub(crate) fn refused() -> bool {
    sector_owner::requested() && DOORS.state() == 2
}

/// X4's functions back, at the gate's stop; the counts begin anew with the next session.
pub(crate) fn restore() -> bool {
    let counts = [&ASKED, &BURNT, &OFF, &MANY, &SUM, &X4S, &BEFORE, &TOLD_OF[0], &TOLD_OF[1]];
    counts.into_iter().for_each(|count| count.store(0, Relaxed));
    DOORS.give_back(doors)
}

/// The part of the PERF_NEXT row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("sown_fw_on", DOORS.state()).u64("sown_fw_asked", ASKED.load(Relaxed));
    row.u64("sown_fw_burnt", BURNT.load(Relaxed)).u64("sown_fw_off", OFF.load(Relaxed));
    row.u64("sown_fw_many", MANY.load(Relaxed)).hex64("sown_fw_sum", SUM.load(Relaxed));
    row.hex64("sown_fw_x4s", X4S.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;

    use super::*;

    /// X4's next number of a word, from 0 to 1.
    fn thrown(word: &Cell<u64>) -> f64 {
        let next = word.get().wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        word.set(next.rotate_right(30));
        f64::from(word.get() as u32) / f64::from(u32::MAX)
    }

    /// The flare of the case.
    const FLARE: u64 = 0x8022_8b02_b0eb_6cfa;
    /// The ship's word as it lets the flare go: 0.85, 0.09 and 0.48 come of it, so the first told is another one than the others.
    const SHIPS: u64 = 0x1d80_9753_e9ff_a27d;

    /// Which of `missiles`, told of the flare in this order, throw above one half: X4's way, all from the ship's word.
    fn x4s(missiles: [u64; 3]) -> [(u64, bool); 3] {
        let word = Cell::new(SHIPS);
        let mut all = missiles.map(|missile| (missile, thrown(&word) >= 0.5));
        all.sort_unstable();
        all
    }

    /// The same, each from a word of its own; and what the ship throws from then.
    fn ours(missiles: [u64; 3]) -> ([(u64, bool); 3], u64) {
        let ships = Cell::new(SHIPS);
        let mut all = missiles.map(|missile| {
            let is_off = Cell::new(false);
            let own = super::word(8843, missile, FLARE);
            let throws = || is_off.set(thrown(&ships) >= 0.5);
            around(own, || Some(ships.get()), |to| ships.set(to), |_| {}, throws);
            (missile, is_off.get())
        });
        all.sort_unstable();
        (all, ships.get())
    }

    /// THE FAULT: two PCs tell the three missiles in another order, and other ones fly at the flare; not with words of their own,
    /// and the ship's next throw is what it would have been without them.
    #[test]
    fn the_order_of_the_missiles_says_nothing() {
        let [a, b, c] = [0x8022_1ac4_df15_1371, 0x8022_2e0f_f14e_5b3c, 0x8022_86e3_e544_20ee];
        let orders = [[a, b, c], [a, c, b], [b, a, c], [b, c, a], [c, a, b], [c, b, a]];
        assert!(orders.iter().any(|&order| x4s(order) != x4s(orders[0])), "as X4 has it");
        let first = ours(orders[0]);
        assert_eq!(first.1, SHIPS);
        assert!(orders.iter().all(|&order| ours(order) == first));
    }

    /// A word hangs on the step, the missile and the flare; the sum on what the missile flies at then as well.
    #[test]
    fn each_has_a_word_of_its_own() {
        let all =
            [word(8843, 1, 2), word(8844, 1, 2), word(8843, 2, 2), word(8843, 1, 0), summed(8843, 1, 2, 0)];
        for (i, one) in all.iter().enumerate() {
            assert!(!all[..i].contains(one), "{i}");
        }
        assert_ne!(summed(8843, 1, 2, 0), summed(8843, 1, 2, 2));
    }

    /// Those told of one flare in one step are counted, each flare and each step anew.
    #[test]
    fn a_missile_has_its_place() {
        let asked = [(7, 3), (7, 3), (7, 3), (7, 4), (7, 3), (8, 3), (8, 3), (9, 5), (9, 5)];
        assert_eq!(asked.map(|(step, flare)| place(step, flare)), [0, 1, 2, 0, 0, 0, 1, 0, 1]);
    }

    /// Only `0` is X4's.
    #[test]
    fn the_switch_has_one_value() {
        assert_eq!([&b""[..], b"0", b"1"].map(read), [1, 0, 1]);
    }

    /// Our jumps fit into the heads.
    #[test]
    fn the_heads_are_whole() {
        assert!(doors().iter().all(|door| (5..=16).contains(&door.head.len())));
    }
}
