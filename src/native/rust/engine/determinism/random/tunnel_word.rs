//! X4MP_TUNNEL_WORD (default `1`, `stations`): X4 fills a highway's tunnel by a random word of that highway's own.
//!
//! X4 fills the tunnel round a rider with small ships (0x5ef820, highway_players/tunnel_fills). READING: how many places it
//! fills in a pass, one to three, which ship each gets, where that begins and how fast it is, all of it comes from the word
//! that everybody in the step throws from. So one throw more on one PC earlier in that step, whoever made it, may be one ship
//! more there: other shared numbers, and the worlds part. With a word made of the step and the highway's key a stray throw
//! changes nothing here, and a tunnel costs whoever throws behind it no number.
//!
//! WHY THIS ONE ALONE (row 402). MEASURED (noise402-0593): 189 ways to a shared number in its steps. READING of X4's 116
//! functions that throw, laid beside them: every other maker in those ways has a word of its own, by its script, its event,
//! its death, the making of a ship (`spawn_rng`, a station's small traffic too) or `engine_rng`. A maker that did not come in
//! that game is not in this list.
//! IT IS NOT ROW 466: there one PC had places to fill and the other none, with the same word on both.
//!
//! Not `1`: X4's own, on every PC. The same value on every client. A client that can not put it in ends the session
//! (`stations::refused`).
//!
//! In the PERF_NOW row, each PC's own: `sown_tm_on` 1 it stands, 2 it could not be put in; `sown_tm_passes`; `sown_tm_threw`,
//! the passes that threw something: above 0 says that this stands. THE SAME ON EVERY PC: `sown_tm_sum`, made of the step, the
//! highway and the word each of these passes left behind, where every PC works the sector out and it does not stand between a
//! hand-over and its opening. Unlike says that a tunnel was filled otherwise, in the row it happens in.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::facts::{Site, SiteKind};
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, Row, gate, lockstep, tls};

use super::noise_word::around;
use super::wake_spot::{in_step, key_of};
use crate::determinism::navigation::highway_players::find_highway;
use crate::perf::sector_owner::craft;
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_TUNNEL_WORD";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;

/// A highway's scene fills its tunnel, or some places of it.
type Fill = extern "C" fn(Address);

/// `mov rax, rsp; push rbp; push rbx`: how it begins.
const HEAD: &[u8] = &[0x48, 0x8b, 0xc4, 0x55, 0x53];
/// Where it is.
static PLACE: Site = Site::new(0x005e_f820, HEAD, None, 0, SiteKind::Entry, 0);

/// The domain of these words.
const DOMAIN: u64 = 0x5834_4c54_554e_4e4c;
/// That of the sum.
const SUMMED: u64 = 0x5834_4c54_554e_5355;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// The one.
static DOORS: Doors<1> = Doors::untaken();
/// See the head of the file.
static PASSES: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static THREW: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static SUM: AtomicU64 = AtomicU64::new(0);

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

/// The word the tunnel of the highway `key` is filled from in `step`.
const fn word(step: u64, key: u64) -> u64 {
    lockstep::seed(DOMAIN, step, key, 0, 0, 0)
}

/// What a pass that left the word `left` behind adds to the sum.
const fn summed(step: u64, key: u64, left: u64) -> u64 {
    lockstep::seed(SUMMED, step, key, left, 0, 0)
}

/// In X4's place.
extern "C" fn on_fill(scene: Address) {
    let x4s = || {
        if let Some(x4) = DOORS.x4::<Fill>(0) {
            x4(scene);
        }
    };
    let Some(highway) = Some(scene).filter(|_| in_step()).and_then(find_highway) else { return x4s() };
    PASSES.fetch_add(1, Relaxed);
    let (step, key) = (gate::tick(), key_of(highway.value()));
    let is_everybodys = craft::is_everybodys(highway);
    let left = || {
        if let Some(left) = tls::random_word().filter(|&left| left != word(step, key)) {
            THREW.fetch_add(1, Relaxed);
            if is_everybodys {
                SUM.fetch_add(summed(step, key, left), Relaxed);
            }
        }
    };
    around(word(step, key), tls::random_word, |word| _ = tls::set_random_word(word), |_| left(), x4s);
}

/// Where, and what stands there.
fn doors() -> [Door; 1] {
    [Door { at: PLACE.rva, head: HEAD, ours: Code::of::<Fill>(on_fill) }]
}

/// At the start of a step, on the frame thread: it is ours, tried once a session.
pub(crate) fn step_begin() {
    if is_wanted() {
        DOORS.take(&PLACE, doors);
    }
}

/// This client could not take X4's function: the others throw otherwise.
pub(crate) fn refused() -> bool {
    is_wanted() && DOORS.state() == 2
}

/// X4's function back, at the gate's stop; the counts begin anew with the next session.
pub(crate) fn restore() -> bool {
    [&PASSES, &THREW, &SUM].into_iter().for_each(|count| count.store(0, Relaxed));
    DOORS.give_back(doors)
}

/// The part of the PERF_NOW row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("sown_tm_on", DOORS.state()).u64("sown_tm_passes", PASSES.load(Relaxed));
    row.u64("sown_tm_threw", THREW.load(Relaxed)).hex64("sown_tm_sum", SUM.load(Relaxed));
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

    /// The ships a tunnel gets by `word`, one to three, each with a number of its own.
    fn fill(word: &Cell<u64>) -> [u64; 3] {
        let many = thrown(word) as u32 % 3 + 1;
        core::array::from_fn(|at| if (at as u32) < many { thrown(word) } else { 0 })
    }

    /// The same by the highway's own word.
    fn fill_apart(word: &Cell<u64>, step: u64, key: u64) -> [u64; 3] {
        let ships = Cell::new([0; 3]);
        let own = super::word(step, key);
        around(own, || Some(word.get()), |to| word.set(to), |_| {}, || ships.set(fill(word)));
        ships.get()
    }

    /// THE FAULT: one PC threw once more before a tunnel is filled. X4 makes other ships there; ours are the same, and whoever
    /// throws next has what they would have had without the tunnel.
    #[test]
    fn a_stray_throw_changes_no_tunnel() {
        let begin = || [const { Cell::new(0x27ca_1daa_0b93_34e6_u64) }; 2];
        let [here, there] = begin();
        thrown(&here);
        assert_ne!(fill(&here), fill(&there), "as X4 has it");
        let [here, there] = begin();
        thrown(&here);
        let before = [here.get(), there.get()];
        assert_eq!(fill_apart(&here, 7255, 0x8_b613), fill_apart(&there, 7255, 0x8_b613));
        assert_eq!([here.get(), there.get()], before);
    }

    /// A word hangs on the step and the highway; the sum on what was thrown as well.
    #[test]
    fn each_tunnel_has_a_word_of_its_own() {
        let all =
            [word(7255, 0x8_b613), word(7256, 0x8_b613), word(7255, 0x8_b614), summed(7255, 0x8_b613, 0)];
        for (i, one) in all.iter().enumerate() {
            assert!(!all[..i].contains(one), "{i}");
        }
        assert_ne!(summed(7255, 0x8_b613, 1), summed(7255, 0x8_b613, 2));
    }

    /// Only `1` is ours.
    #[test]
    fn the_switch_has_one_value() {
        assert_eq!([&b""[..], b"0", b"1", b"2", b"11"].map(read), [0, 0, 1, 0, 0]);
    }

    /// Our jump fits into the head.
    #[test]
    fn the_head_is_whole() {
        assert!(doors().iter().all(|door| (5..=16).contains(&door.head.len())));
    }
}
