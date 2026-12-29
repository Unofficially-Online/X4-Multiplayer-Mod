//! The read probe (X4MP_OWN_PROBE=1 with X4MP_PIPE_PATH=2; rows only): does anything the pass read live change
//! before its join? Every pose the pass composed up the live parent chain (path_transforms) is kept with its input;
//! at the join, Move done and nothing swapped yet, it is composed once more and compared bit for bit. A difference is
//! a pose that Move changed. rdp_calls kept, rdp_same, rdp_parent differing with other parents above the object (Move
//! waits before it changes one: writers.rs), rdp_pose differing under the same parents (nothing waited: another
//! client's pass may have read it after the change), rdp_other without a composed answer now, rdp_lost past the ring;
//! rdp= the last differing ones: tick:site:object key:class:frame key:controller vtable:mm apart.
//! pds= every step since the last row, FIRST TICK:then per step 12 hex digits, to compare between the clients: what the
//! pass composed at sites 0-6, at the later sites, and the poses and velocities it wrote for its ships, 4 digits each.
//! The first step whose digits part, and which four, says whether the pass read or worked differently.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::{
    component, navigation_agent, navigation_controller, pathing_agent, pathing_state, thread_state,
};
use x4::{Address, Row, gate, guard, image, tls};

use crate::determinism::navigation::path_parallel::writes_probe;

/// Calls kept in one pass.
const CALLS: usize = 4096;
/// Words of a kept call: site, a, b, a's parent, the input and the result (8 words each).
const WORDS: usize = 4 + 8 + 8;
/// Differing calls shown in a row.
const SHOWN: usize = 12;
/// Words of a shown call.
const SHOWN_WORDS: usize = 7;
/// Steps whose sums are kept for the next row.
const STEPS: usize = 64;
/// The first site of the later group of `pds`.
const LATER_SITES: u32 = 7;
/// Words of a ship's state in the sum: its pose and its two velocities.
const STATE_WORDS: usize = 12;
/// FNV-1a's offset basis and prime.
const FNV: (u64, u64) = (0xcbf2_9ce4_8422_2325, 0x0100_0000_01b3);

/// The probe is on (the arm).
static ENABLED: AtomicBool = AtomicBool::new(false);
/// Calls handed a place this pass.
static TAKEN: AtomicU32 = AtomicU32::new(0);
/// The kept calls.
static KEPT: [[AtomicU64; WORDS]; CALLS] = [const { [const { AtomicU64::new(0) }; WORDS] }; CALLS];
/// The differing calls, a ring.
static LAST: [[AtomicU64; SHOWN_WORDS]; SHOWN] =
    [const { [const { AtomicU64::new(0) }; SHOWN_WORDS] }; SHOWN];
/// Written to the ring so far.
static LAST_AT: AtomicU64 = AtomicU64::new(0);
/// Counts: kept, same, other parents, another pose, no composed answer, past the ring.
static COUNTS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
/// The running pass's sums: sites 0-6, the later ones.
static SUMS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The last steps: tick, the three sums' 16 bits each.
static DONE: [[AtomicU64; 2]; STEPS] = [const { [const { AtomicU64::new(0) }; 2] }; STEPS];
/// Steps written there, and those already shown.
static DONE_AT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// A transform matrix.
type Matrix = [f32; 16];

/// One kept call.
#[derive(Clone, Copy)]
pub(crate) struct Kept {
    /// The site.
    pub site: u32,
    /// The object.
    pub a: Address,
    /// The frame.
    pub b: Address,
    /// The parents above the object when it was read (chain_mark).
    pub chain: u64,
    /// The matrix handed in.
    pub input: Matrix,
    /// The composed result.
    pub result: Matrix,
}

/// What a kept call gives now.
pub(crate) struct Now {
    /// The composed result; None: no composed answer.
    pub result: Option<Matrix>,
    /// The parents above the object.
    pub chain: u64,
    /// The object's key, its class and the frame's key.
    pub names: [u64; 3],
    /// The controller's vtable RVA.
    pub controller: u32,
}

/// The arm; `always`: also without the probe's own switch (X4MP_V3_SCRIPTS=1 compares).
pub(super) fn arm(on: bool, always: bool) {
    let mut value = [0; 4];
    let asked = super::switches::setting(c"X4MP_OWN_PROBE", &mut value) == 1 && value[0] == b'1';
    for count in COUNTS.iter().chain(&SUMS).chain(&DONE_AT) {
        count.store(0, Relaxed);
    }
    LAST_AT.store(0, Relaxed);
    TAKEN.store(0, Relaxed);
    ENABLED.store(on && (asked || always), Release);
}

/// Calls are kept now (one load while the probe is off).
#[inline]
pub(crate) fn open() -> bool {
    ENABLED.load(Relaxed) && super::keeping()
}

/// Before a release: nothing kept yet.
pub(super) fn before_release() {
    if ENABLED.load(Relaxed) {
        TAKEN.store(0, Relaxed);
        SUMS[0].store(0, Relaxed);
        SUMS[1].store(0, Relaxed);
    }
}

/// `words` folded into `start` (FNV-1a over words).
fn fold(start: u64, words: impl IntoIterator<Item = u64>) -> u64 {
    words.into_iter().fold(start, |h, w| (h ^ w).wrapping_mul(FNV.1))
}

/// A sum's 16 bits for the row.
fn short(sum: u64) -> u64 {
    (sum ^ (sum >> 16) ^ (sum >> 32) ^ (sum >> 48)) & 0xffff
}

/// What the pass wrote for its ships: the poses and velocities in the write bank, by the ship's ID, in any order.
fn wrote() -> u64 {
    let bank = navigation_controller::proposed::global::BANK_READ.rva;
    let write = 1 - (image::address(bank).load_plain::<u32>() & 1) as usize;
    let mut sum = 0u64;
    writes_probe::each_agent(|agent| {
        let state = agent
            .offset(pathing_agent::proposed::STATE_SLOTS)
            .offset(write * pathing_state::BANK_SIZE as usize)
            .read::<[u64; STATE_WORDS]>();
        let id = agent
            .offset(navigation_agent::COMPONENT)
            .read::<Address>()
            .and_then(|ship| ship.offset(component::RUNTIME_ID.offset).read::<u64>());
        if let (Some(state), Some(id)) = (state, id) {
            sum = sum.wrapping_add(fold(fold(FNV.0, [id]), state));
        }
    });
    sum
}

/// Two floats a word.
fn pack(matrix: &Matrix, at: usize) -> u64 {
    u64::from(matrix[2 * at].to_bits()) | (u64::from(matrix[2 * at + 1].to_bits()) << 32)
}

/// The matrix of eight words.
fn unpack(words: &[AtomicU64]) -> Matrix {
    let mut matrix = [0.0; 16];
    for (pair, word) in matrix.chunks_exact_mut(2).zip(words) {
        let word = word.load(Relaxed);
        pair[0] = f32::from_bits(word as u32);
        pair[1] = f32::from_bits((word >> 32) as u32);
    }
    matrix
}

/// Keep one composed call (any thread of the pass).
pub(crate) fn keep(call: &Kept) {
    let result = (0..8).map(|n| pack(&call.result, n));
    let sum = fold(fold(FNV.0, [u64::from(call.site)]), result);
    SUMS[usize::from(call.site >= LATER_SITES)].fetch_add(sum, Relaxed);
    let at = TAKEN.fetch_add(1, AcqRel) as usize;
    let Some(slot) = KEPT.get(at) else {
        COUNTS[5].fetch_add(1, Relaxed);
        return;
    };
    let head = [u64::from(call.site), call.a.value() as u64, call.b.value() as u64, call.chain];
    for (word, value) in slot.iter().zip(head) {
        word.store(value, Relaxed);
    }
    for n in 0..8 {
        slot[4 + n].store(pack(&call.input, n), Relaxed);
        slot[12 + n].store(pack(&call.result, n), Relaxed);
    }
    COUNTS[0].fetch_add(1, Relaxed);
}

/// The farthest axis two results are apart, mm.
fn apart(a: &Matrix, b: &Matrix) -> u64 {
    let far = (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0f32, f32::max);
    x4::float::to_u64_c(f64::from(far * 1000.0))
}

/// At the join (frame thread; the pass over, Move done, the banks not swapped): every kept call once more.
pub(super) fn at_join(again: impl Fn(&Kept) -> Now) {
    if !ENABLED.load(Relaxed) {
        return;
    }
    let taken = (TAKEN.swap(0, AcqRel) as usize).min(CALLS);
    let sums = [SUMS[0].swap(0, AcqRel), SUMS[1].swap(0, AcqRel), wrote()].map(short);
    let step = &DONE[(DONE_AT[0].load(Relaxed) % STEPS as u64) as usize];
    step[0].store(gate::tick(), Relaxed);
    step[1].store((sums[0] << 32) | (sums[1] << 16) | sums[2], Relaxed);
    DONE_AT[0].fetch_add(1, Release);
    // The frame thread reads as a pathing thread does: without a view.
    let view = tls::x4_block().offset(thread_state::VIEW_SELECTOR);
    let was = view.load_plain::<u32>();
    guard::finally(
        || {
            view.store_plain(0u32);
            compare(taken, again);
        },
        || view.store_plain(was),
    );
}

/// The kept calls composed again and compared.
fn compare(taken: usize, again: impl Fn(&Kept) -> Now) {
    for slot in &KEPT[..taken] {
        let kept = Kept {
            site: slot[0].load(Acquire) as u32,
            a: Address::new(slot[1].load(Relaxed) as usize),
            b: Address::new(slot[2].load(Relaxed) as usize),
            chain: slot[3].load(Relaxed),
            input: unpack(&slot[4..12]),
            result: unpack(&slot[12..20]),
        };
        let now = again(&kept);
        let Some(result) = now.result else {
            COUNTS[4].fetch_add(1, Relaxed);
            continue;
        };
        if result.map(f32::to_bits) == kept.result.map(f32::to_bits) {
            COUNTS[1].fetch_add(1, Relaxed);
            continue;
        }
        COUNTS[if now.chain == kept.chain { 3 } else { 2 }].fetch_add(1, Relaxed);
        let place = &LAST[(LAST_AT.fetch_add(1, Relaxed) % SHOWN as u64) as usize];
        let shown = [
            gate::tick(),
            u64::from(kept.site),
            now.names[0],
            now.names[1],
            now.names[2],
            u64::from(now.controller),
            apart(&result, &kept.result),
        ];
        for (word, value) in place.iter().zip(shown) {
            word.store(value, Relaxed);
        }
    }
}

/// The counts and the last differing calls.
pub(super) fn status(row: &mut Row<'_>) {
    if !ENABLED.load(Relaxed) {
        return;
    }
    let keys = ["rdp_calls", "rdp_same", "rdp_parent", "rdp_pose", "rdp_other", "rdp_lost"];
    for (key, count) in keys.into_iter().zip(&COUNTS) {
        row.u64(key, count.load(Relaxed));
    }
    let written = LAST_AT.load(Relaxed);
    row.key("rdp");
    if written == 0 {
        row.append_text("-");
    }
    for n in written.saturating_sub(SHOWN as u64)..written {
        let words = &LAST[(n % SHOWN as u64) as usize];
        for (at, word) in words.iter().enumerate() {
            if at != 0 {
                row.append_text(":");
            }
            let value = word.load(Relaxed);
            if matches!(at, 2 | 4 | 5) {
                row.append_hex_u64_digits(value, if at == 5 { 8 } else { 16 });
            } else {
                row.append_u64(value);
            }
        }
        row.append_text(",");
    }
    let (at, shown) = (DONE_AT[0].load(Acquire), DONE_AT[1].load(Relaxed));
    DONE_AT[1].store(at, Relaxed);
    let first = shown.max(at.saturating_sub(STEPS as u64));
    row.key("pds");
    if first == at {
        row.append_text("-");
    }
    for n in first..at {
        let step = &DONE[(n % STEPS as u64) as usize];
        if n == first {
            row.append_u64(step[0].load(Relaxed)).append_text(":");
        }
        row.append_hex_u64_digits(step[1].load(Relaxed), 12);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A matrix comes back from its words bit for bit.
    #[test]
    fn a_matrix_keeps_its_bits() {
        let matrix: Matrix = core::array::from_fn(|i| if i == 3 { -0.0 } else { i as f32 * 1.1 });
        let words: [AtomicU64; 8] = core::array::from_fn(|n| AtomicU64::new(pack(&matrix, n)));
        assert_eq!(unpack(&words).map(f32::to_bits), matrix.map(f32::to_bits));
    }
}
