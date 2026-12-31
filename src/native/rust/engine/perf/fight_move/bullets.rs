//! The bullets of a step whose ships move after the walk, while `fight_guns` leaves them to the walk (its bit 4 off).
//! X4 moves everything a zone holds in two lists, the ships' first and the bullets' last: a bullet's ray meets the ships
//! where this step puts them. Our ships move only after the walk, so the bullets wait too: listed in the walk, flown one
//! by one on the frame thread after the last ship and gun, in the walk's order. No helper touches a bullet here.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::component;
use x4::{Address, Cell, Row, lockstep, os, tls};

use super::batch::{self, Both};
use super::{owned, sites};
use crate::perf::fight_guns;

/// Bullets of one walk; more fly in the walk (counted).
const CAP: usize = 8192;

/// Bullets: runtime ID and object.
struct List {
    /// They.
    held: Cell<[(u64, usize); CAP]>,
    /// How many.
    count: Cell<u32>,
}

/// The common walk's, and those of the owned sector whose Move runs in the middle of it.
static LISTS: [List; 2] = [const { List { held: Cell::new([(0, 0); CAP]), count: Cell::new(0) } }; 2];

/// The list of the ships that are listed or moved now.
fn now() -> &'static List {
    &LISTS[usize::from(owned::sector() != 0)]
}

/// Bullets flown after the ships.
static RUN: Both = Both::new();
/// Bullets gone before their turn.
static GONE: Both = Both::new();
/// Bullets the full list left to the walk (must stay 0).
static OVER: Both = Both::new();
/// Their time.
static TIME: Both = Both::new();
/// Digest of the keys in the order they flew: equal on all clients.
static DIGEST: AtomicU64 = AtomicU64::new(0);

/// The runtime ID at `object` (0: unreadable).
fn id_of(object: usize) -> u64 {
    Address::new(object).offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)
}

/// Frame thread, before the walk.
pub(super) fn open() {
    now().count.set(0);
}

/// A bullet's Move was called: true when it waits for the ships (the frame thread in a walk that lists its ships).
pub(crate) fn list(object: Opaque) -> bool {
    if !batch::collecting() {
        return false;
    }
    let list = now();
    let n = list.count.get();
    if n as usize >= CAP {
        OVER.add(1);
        return false;
    }
    list.held.set_at(n as usize, (id_of(object.value()), object.value()));
    list.count.set(n + 1);
    true
}

/// Frame thread, the walk, the ships and the guns done: the bullets, through every hook of ours.
pub(crate) fn run() {
    let list = now();
    let count = list.count.get();
    if count == 0 {
        return;
    }
    list.count.set(0);
    let start = os::now_ns();
    let mut digest = DIGEST.load(Relaxed);
    batch::on_own_words(|| {
        for i in 0..count as usize {
            let (id, object) = list.held.at(i);
            if id == 0 || id_of(object) != id {
                GONE.add(1);
                continue;
            }
            // Its runtime ID names it here only: a client that joined later may have it under another one.
            let key = fight_guns::bullets::key(Address::new(object));
            digest = lockstep::mix(digest ^ key);
            tls::set_random_word(batch::bullet_word(key));
            sites::move_of(object);
            RUN.add(1);
        }
    });
    if owned::sector() == 0 {
        DIGEST.store(digest, Relaxed);
    }
    TIME.add(os::now_ns().saturating_sub(start));
}

/// Fields fm_b*.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, count) in [("fm_b_run", &RUN), ("fm_b_gone", &GONE), ("fm_b_over", &OVER), ("fm_b_ns", &TIME)]
    {
        row.u64(name, count.common());
    }
    row.u64("fm_b_dg", DIGEST.load(Relaxed));
}

/// Fields sown_oh_b_*.
pub(super) fn own_fields(row: &mut Row<'_>) {
    for (name, count) in [
        ("sown_oh_b_run", &RUN),
        ("sown_oh_b_gone", &GONE),
        ("sown_oh_b_over", &OVER),
        ("sown_oh_b_ns", &TIME),
    ] {
        row.u64(name, count.own());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Outside a walk of ours a bullet flies at once.
    #[test]
    fn lists_only_in_the_walk() {
        assert!(!list(Opaque::of_value(0)));
        assert_eq!(now().count.get(), 0);
    }
}
