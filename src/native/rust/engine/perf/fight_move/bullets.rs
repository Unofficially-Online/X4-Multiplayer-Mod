//! The bullets of a step whose ships move after the walk, while `fight_guns` leaves them to the walk (its bit 4 off).
//! X4 moves everything a zone holds in two lists, the ships' first and the bullets' last: a bullet's ray meets the ships
//! where this step puts them. Our ships move only after the walk, so the bullets wait too: listed in the walk, flown one
//! by one on the frame thread after the last ship and gun, in the walk's order. No helper touches a bullet here.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::component;
use x4::{Address, Cell, Row, lockstep, os, tls};

use super::{batch, sites};
use crate::perf::fight_guns;

/// Bullets of one walk; more fly in the walk (counted).
const CAP: usize = 8192;

/// The walk's bullets: runtime ID and object.
static LIST: Cell<[(u64, usize); CAP]> = Cell::new([(0, 0); CAP]);
/// How many.
static COUNT: Cell<u32> = Cell::new(0);
/// Bullets flown after the ships.
static RUN: AtomicU64 = AtomicU64::new(0);
/// Bullets gone before their turn.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Bullets the full list left to the walk (must stay 0).
static OVER: AtomicU64 = AtomicU64::new(0);
/// Their time.
static TIME: AtomicU64 = AtomicU64::new(0);
/// Digest of the keys in the order they flew: equal on all clients.
static DIGEST: AtomicU64 = AtomicU64::new(0);

/// The runtime ID at `object` (0: unreadable).
fn id_of(object: usize) -> u64 {
    Address::new(object).offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)
}

/// Frame thread, before the walk.
pub(super) fn open() {
    COUNT.set(0);
}

/// A bullet's Move was called: true when it waits for the ships (the frame thread in a walk that lists its ships).
pub(crate) fn list(object: Opaque) -> bool {
    if !batch::collecting() {
        return false;
    }
    let n = COUNT.get();
    if n as usize >= CAP {
        OVER.fetch_add(1, Relaxed);
        return false;
    }
    LIST.set_at(n as usize, (id_of(object.value()), object.value()));
    COUNT.set(n + 1);
    true
}

/// Frame thread, the walk, the ships and the guns done: the bullets, through every hook of ours.
pub(crate) fn run() {
    let count = COUNT.get();
    if count == 0 {
        return;
    }
    COUNT.set(0);
    let start = os::now_ns();
    let mut digest = DIGEST.load(Relaxed);
    batch::on_own_words(|| {
        for i in 0..count as usize {
            let (id, object) = LIST.at(i);
            if id == 0 || id_of(object) != id {
                GONE.fetch_add(1, Relaxed);
                continue;
            }
            // Its runtime ID names it here only: a client that joined later may have it under another one.
            let key = fight_guns::bullets::key(Address::new(object));
            digest = lockstep::mix(digest ^ key);
            tls::set_random_word(batch::bullet_word(key));
            sites::move_of(object);
            RUN.fetch_add(1, Relaxed);
        }
    });
    DIGEST.store(digest, Relaxed);
    TIME.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
}

/// Fields fm_b*.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, count) in [
        ("fm_b_run", &RUN),
        ("fm_b_gone", &GONE),
        ("fm_b_over", &OVER),
        ("fm_b_ns", &TIME),
        ("fm_b_dg", &DIGEST),
    ] {
        row.u64(name, count.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Outside a walk of ours a bullet flies at once.
    #[test]
    fn lists_only_in_the_walk() {
        assert!(!list(Opaque::of_value(0)));
        assert_eq!(COUNT.get(), 0);
    }
}
