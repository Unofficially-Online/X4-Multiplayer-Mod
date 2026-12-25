//! A simulation event on its way to a listener of X4's user interface while the UI helper runs: the listener's code
//! would change the memory the helper reads. Seen before the delivery; the main thread then finishes the helper
//! first (the lane's own early join) and delivers as always. Waiting never changes a result.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, image};

/// The lane's early join: waits for the helper, then applies the lane (`apply` runs again, empty, at the usual place).
static JOIN: Cell<Option<fn()>> = Cell::new(None);
/// Answers per virtual table: the table, bit 0 set for a class of X4's user interface.
static KNOWN: [AtomicUsize; 256] = [const { AtomicUsize::new(0) }; 256];
/// Deliveries looked at.
static SEEN: AtomicU64 = AtomicU64::new(0);
/// Of them with a listener of the user interface.
static FOR_UI: AtomicU64 = AtomicU64::new(0);
/// Early joins made.
static JOINED: AtomicU64 = AtomicU64::new(0);

/// A class's complete object locator lies before its virtual table; the RVA of its type there.
const TYPE_IN_LOCATOR: usize = 0xc;
/// The decorated name in a type descriptor.
const NAME_IN_TYPE: usize = 0x10;
/// Bytes of a name we look at.
const NAME: usize = 128;

/// Main thread, once: how the UI lane finishes its helper early.
#[allow(dead_code)] // the HUD lane's join
pub(crate) fn on_ui_delivery(join: fn()) {
    JOIN.set(Some(join));
}

/// The decorated class name ends in the outermost namespace UI.
fn in_ui(name: &[u8]) -> bool {
    let end = name.iter().position(|&byte| byte == 0).unwrap_or(name.len());
    name[..end].ends_with(b"@UI@@")
}

/// The class behind a virtual table of X4 belongs to the user interface (looked up once per table).
fn ui_class(table: usize) -> bool {
    let known = &KNOWN[(table >> 3) % KNOWN.len()];
    let kept = known.load(Relaxed);
    if kept & !1 == table {
        return kept & 1 != 0;
    }
    let base = image::base() as usize;
    let answer = Address::new(table.wrapping_sub(8))
        .read::<usize>()
        .and_then(|locator| Address::new(locator).offset(TYPE_IN_LOCATOR).read::<u32>())
        .and_then(|rva| Address::new(base + rva as usize + NAME_IN_TYPE).read::<[u8; NAME]>())
        .is_some_and(|name| in_ui(&name));
    known.store(table | usize::from(answer), Relaxed);
    answer
}

/// Main thread, before a delivery while the UI lane is armed: `list` = X4's list of the type's listeners (0: none).
pub(super) fn before(list: usize) {
    SEEN.fetch_add(1, Relaxed);
    if list == 0 {
        return;
    }
    let word = |at: usize| Address::new(at).load_plain::<usize>();
    let (begin, end) = (word(list + 8), word(list + 0x10));
    if !(begin..end).step_by(8).any(|at| ui_class(word(word(at)))) {
        return;
    }
    FOR_UI.fetch_add(1, Relaxed);
    let Some(join) = JOIN.get() else { return };
    JOINED.fetch_add(1, Relaxed);
    // A post that delivers at once already holds the lock: the helper may need it to end.
    super::unlocked(join);
}

/// Counters.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("pev_ui_seen", SEEN.load(Relaxed));
    row.u64("pev_ui_deliver", FOR_UI.load(Relaxed));
    row.u64("pev_ui_joined", JOINED.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only classes whose outermost namespace is UI.
    #[test]
    fn names_of_the_user_interface() {
        assert!(in_ui(b".?AVAnarkMailEventInterface@XAnark@UI@@\0rest"));
        assert!(in_ui(b".?AVTargetSystem@ICom@UI@@\0"));
        assert!(!in_ui(b".?AVShip@U@@\0@UI@@"));
        assert!(!in_ui(b""));
    }
}
