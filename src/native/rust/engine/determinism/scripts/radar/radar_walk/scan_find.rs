//! The Gravidar sector scan's call of X4's walk, redirected here (C's rwalk_entry): X4's walk when off, ours when
//! on, and in check mode both, compared; a difference turns the module off for the session.
use x4::{Address, CText, Ordering};

use super::bank_read::bank_read;
use super::c_api;
use super::children_find::{Out, children_find};
use super::lean;
use super::state::STATE;
use super::types::{CHECK_MAX, Mode, VECTOR_END};

/// The scan's call: X4's arguments as addresses.
pub struct Scan {
    /// The component whose children are walked.
    pub component: Address,
    /// The scan's vector (C's rwalk_vector *).
    pub out: Address,
    /// X4's accept filter.
    pub accept: Address,
    /// X4's descend record (C's rwalk_descend *), NULL for none.
    pub descend: Address,
    /// Nonzero: the vector is emptied first.
    pub clear: u8,
}

/// Entries of X4's vector `out` (end - begin, in pointers).
fn entries_count(out: Address) -> usize {
    let begin = out.load_plain::<Address>().value();
    let end = out.offset(VECTOR_END).load_plain::<Address>().value();
    end.wrapping_sub(begin) / 8
}

/// The own vector's first `n` entries equal X4's vector's entries from `had` on (C's memcmp).
fn own_same(out: Address, had: usize, n: usize) -> bool {
    let begin = out.load_plain::<Address>().offset(had * 8);
    (0..n).all(|i| begin.offset(i * 8).load_plain::<usize>() == STATE.own.at(i))
}

/// Find the scan's objects in the module's mode.
pub fn scan_find(scan: &Scan) {
    let mode = STATE.mode.load(Ordering::Relaxed);
    let mut counts = (0i64, 0i64);
    if mode == Mode::OFF.value() {
        c_api::walk_native(scan);
        return;
    }
    let walks = STATE.walks.load(Ordering::Relaxed);
    STATE.walks.store(walks.wrapping_add(1), Ordering::Relaxed);
    let run = |out: &mut Out, counts: &mut (i64, i64)| {
        if mode == Mode::LEAN.value() || mode == Mode::LEAN_CHECK.value() {
            lean::walk(scan, out, bank_read(), counts);
        } else {
            children_find(scan.component, out, scan.accept, scan.descend, bank_read(), counts);
        }
    };
    if mode == Mode::ON.value() || mode == Mode::LEAN.value() {
        if scan.clear != 0 {
            scan.out.offset(VECTOR_END).store_plain(scan.out.load_plain::<Address>());
        }
        let mut out = Out::X4(scan.out);
        run(&mut out, &mut counts);
    } else {
        let mut mine = Out::Own(0);
        run(&mut mine, &mut counts);
        let had = if scan.clear != 0 { 0 } else { entries_count(scan.out) };
        c_api::walk_native(scan);
        let n = entries_count(scan.out).wrapping_sub(had);
        STATE.checked.fetch_add(1, Ordering::SeqCst);
        if n as i64 != counts.1 || (n <= CHECK_MAX && !own_same(scan.out, had, n)) {
            STATE.bad.fetch_add(1, Ordering::SeqCst);
            STATE.mode.swap(Mode::OFF.value(), Ordering::SeqCst);
            STATE.stage.set(CText::of(c"differs"));
            STATE.failures.set(STATE.failures.get() + 1);
        }
    }
    if counts.0 != 0 {
        let children = STATE.children.load(Ordering::Relaxed);
        STATE.children.store(children.wrapping_add(counts.0), Ordering::Relaxed);
    }
    if counts.1 != 0 {
        let taken = STATE.taken.load(Ordering::Relaxed);
        STATE.taken.store(taken.wrapping_add(counts.1), Ordering::Relaxed);
    }
}
