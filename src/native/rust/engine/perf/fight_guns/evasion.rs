//! How hard a ship is to hit, asked by every gun that aims at it, one worker at a time.
//! X4 keeps that number in the ship. It goes up when the player's ship is shot at or its pilot acts, and it runs down
//! with the time: the first ask of a step takes the step's share off it and only then stamps the ship with the step's
//! time (Ship's vtable entry `ENTRY`, no lock). Two workers that aim at one ship at the same moment could both find the
//! old stamp and take the share off twice, on one client only: its guns then aim a step's share nearer than the other
//! clients' until the number has run out.
//! Here a ship that is not stamped yet is asked behind a lock. All asks of part 1 have the same time, and what raises
//! the number comes in part 2, so the order of the workers cannot change the result.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::thread_state;
use x4::sync::SrwLock;
use x4::{Address, Cell, Row, image, patch, tls};

/// Ship's own function for it (ship) -> f32.
const FUNCTION: u32 = 0x7d5fc0;
/// The entry with it in every table of a ship: SpaceSuit, ShipExtraSmall, ShipSmall, ShipMedium, Ship, ShipExtraLarge,
/// ShipLarge.
const ENTRIES: [u32; 7] = [0x2b7aaa8, 0x2b7f830, 0x2b81fb0, 0x2b84538, 0x2b86b90, 0x2b9bb80, 0x2b9e0f0];
/// The entry's place in such a table.
const SLOT: usize = 0x20f8;
/// Ship: the number (f32).
const VALUE: usize = 0xafc;
/// Ship: when the number last ran down (f64).
const STAMP: usize = 0xb00;

/// X4's function.
type Evasion = extern "C" fn(usize) -> f32;

/// One ship is brought to the step's time at a time.
static LOCK: SrwLock = SrwLock::new();
/// The entries that hold ours (bits).
static TAKEN: Cell<u32> = Cell::new(0);
/// Asks behind the lock.
static LOCKED: AtomicU64 = AtomicU64::new(0);
/// Of them, the ship was brought to this time by another thread while this one waited: without the lock both could
/// have taken the share off.
static SAVED: AtomicU64 = AtomicU64::new(0);
/// 1: an entry was not X4's own, nothing taken (row).
static REFUSED: AtomicU32 = AtomicU32::new(0);

/// `call` at time `now`: alone while the ship's `stamp` is another one.
fn ask<R>(now: f64, stamp: impl Fn() -> f64, call: impl FnOnce() -> R) -> R {
    if stamp() == now {
        return call(); // the number only gets read
    }
    LOCK.with_exclusive(|| {
        LOCKED.fetch_add(1, Relaxed);
        SAVED.fetch_add(u64::from(stamp() == now), Relaxed);
        call()
    })
}

/// The entry of every ship.
extern "C" fn evasion(ship: usize) -> f32 {
    let x4 = image::address(FUNCTION).as_c_fn::<Evasion>().expect("evasion");
    let Some(now) = tls::block_load::<f64>(thread_state::GAME_TIME) else {
        return LOCK.with_exclusive(|| x4(ship));
    };
    ask(now, || Address::new(ship + STAMP).load_plain(), || x4(ship))
}

/// The number and its time (bits) as they stand now; None when `object` is no ship. For the aim trace.
pub(super) fn seen(object: Address) -> Option<[u64; 2]> {
    let entry = object.load_plain::<usize>() + SLOT;
    ENTRIES.iter().any(|&own| image::address(own).value() == entry).then(|| {
        [u64::from(object.offset(VALUE).load_plain::<u32>()), object.offset(STAMP).load_plain::<u64>()]
    })
}

/// Frame thread, between two steps: take every entry or none.
pub(super) fn install() -> bool {
    let x4 = image::address(FUNCTION);
    let own = |&entry: &u32| image::mapped(entry) && image::address(entry).read::<Address>() == Some(x4);
    if !ENTRIES.iter().all(own) {
        REFUSED.store(1, Relaxed);
        return false;
    }
    for (i, &entry) in ENTRIES.iter().enumerate() {
        if !patch::swap_entry(image::address(entry), x4, ours()) {
            restore();
            return false;
        }
        TAKEN.set(TAKEN.get() | (1 << i));
    }
    true
}

/// Our function.
fn ours() -> Address {
    Address::new(evasion as *const () as usize)
}

/// The gate's stop (or a failed install): X4's entries back.
pub(super) fn restore() -> bool {
    for (i, &entry) in ENTRIES.iter().enumerate() {
        let bit = 1 << i;
        if TAKEN.get() & bit != 0
            && patch::swap_entry(image::address(entry), ours(), image::address(FUNCTION))
        {
            TAKEN.set(TAKEN.get() & !bit);
        }
    }
    TAKEN.get() == 0
}

/// Fields fg_ev_*: which thread came first is this client's own affair, so the two counts may differ between clients.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("fg_ev_in", u64::from(TAKEN.get()));
    row.u64("fg_ev_refused", u64::from(REFUSED.load(Relaxed)));
    row.u64("fg_ev_locked", LOCKED.load(Relaxed));
    row.u64("fg_ev_saved", SAVED.load(Relaxed));
}

#[cfg(test)]
mod tests {
    extern crate std;

    use core::cell::Cell;
    use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst};
    use std::{thread, time::Duration};

    use super::ask;

    /// A ship as X4 keeps it: the number (in shares) and its stamp (a step).
    struct Ship {
        number: AtomicU32,
        stamp: AtomicU64,
        /// Asks that found an old stamp.
        inside: AtomicU32,
    }

    impl Ship {
        /// X4's function at step `now`, made slow between its look at the stamp and its write, as a busy PC does.
        fn evasion(&self, now: u64) {
            if self.stamp.load(SeqCst) == now {
                return;
            }
            self.inside.fetch_add(1, SeqCst);
            for _ in 0..100 {
                if self.inside.load(SeqCst) > 1 {
                    break;
                }
                thread::sleep(Duration::from_millis(2));
            }
            self.number.fetch_sub(1, SeqCst);
            self.stamp.store(now, SeqCst);
        }
    }

    /// Two guns aim at one ship in step 8, last asked in step 7: shares taken off.
    fn two_guns(gun: impl Fn(&Ship) + Sync) -> u32 {
        let ship = Ship { number: AtomicU32::new(100), stamp: AtomicU64::new(7), inside: AtomicU32::new(0) };
        thread::scope(|s| {
            s.spawn(|| gun(&ship));
            s.spawn(|| gun(&ship));
        });
        100 - ship.number.load(SeqCst)
    }

    /// X4's function alone loses a share to the second gun; behind `ask` a step takes exactly one.
    #[test]
    fn a_step_takes_one_share() {
        assert_eq!(two_guns(|ship| ship.evasion(8)), 2, "the fault");
        assert_eq!(two_guns(|ship| ask(8.0, || ship.stamp.load(SeqCst) as f64, || ship.evasion(8))), 1);
    }

    /// A ship at the step's time is only read: no lock, so an ask inside an ask cannot hang.
    #[test]
    fn a_stamped_ship_is_only_read() {
        let asked = Cell::new(0);
        let inner = || ask(8.0, || 8.0, || asked.set(asked.get() + 1));
        ask(7.0, || 6.0, inner);
        assert_eq!(asked.get(), 1);
    }
}
