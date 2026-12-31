//! X4's own places for the early pass (X4MP_PATH_EARLY). Beside the menus and the picture our display layers put a drawn
//! place in front of X4's: in a ship's row of the view bank written last the pointer to X4's block is changed for one to a
//! block of ours (own_predict: the ships of the players, in the menus and in the drawing; render_display: the pictures
//! between two steps; render_ahead, once its player has switched it on: the ships around them, in the menus). That very
//! bank is what the helpers of an early pass read. Nearly every question of the pass is composed from the live chain
//! (path_transforms); what is left goes to X4's two transform functions: the calls handed back to X4, and a ship that
//! lets go of the one it followed (`let_go`).
//!
//! For the time of such a question the helper puts X4's pointer back into the rows on its way, and ours again behind it.
//! The lock keeps the two apart: a display layer changes a pointer only behind it (`change`; `put` and `take` for a layer
//! whose own list only C can read), a helper holds it for its whole question. A question within that one does not wait for
//! it, and lends what is on its own way as well. A drawing thread that reads the row in that moment draws one ship at its
//! place in the step: a microsecond, a few times an hour. (X4's functions that take only the size from such a block need
//! nothing: ours carries X4's.)
//!
//! Row (PATH_PARALLEL): pe_asks the questions X4 answered for an early pass's helper, pe_drawn those with a drawn place on
//! the way, pe_drawn_lost the pointers somebody else had changed meanwhile (must be 0), pe_player the questions of a
//! helper with X4's own player, the person, at an end (must be 0: a later player's picture puts them at their own seat, in
//! the rows and in the live chain, and nothing here gives them back).
use core::ffi::{c_int, c_void};
use core::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, SeqCst},
    fence,
};

use x4::data::{component, component_view_cache};
use x4::guard::{self, Filter};
use x4::{Address, Row, image, os};

use super::early;
use crate::players::slots::pilot_slots;
use crate::presentation::render::{own_predict, render_display};

/// Links looked at from one end of a question upwards.
const LINKS: usize = 32;
/// Display layers.
const LAYERS: usize = 3;
/// Rows a question can have on its way.
const ROWS: usize = 2 * LINKS;

/// Between a display layer's change of a pointer and a helper's question.
static PLACES: x4::sync::SrwLock = x4::sync::SrwLock::new();
/// Changes of the display layers and ends of loans so far, times two; odd while one is made (always behind the lock). For
/// the radar's search (`settled`).
static CHANGES: AtomicU64 = AtomicU64::new(0);
/// The thread that asks behind it (0: none).
static ASKING: AtomicU32 = AtomicU32::new(0);
/// Blocks a layer has put into rows with `put`, at most (render_ahead's HUD).
const PUT: usize = 64;
/// Those blocks (0: a free place) and X4's own behind them.
static BEHIND: [[AtomicUsize; 2]; PUT] = [const { [const { AtomicUsize::new(0) }; 2] }; PUT];
/// How many places are taken.
static PUTS: AtomicUsize = AtomicUsize::new(0);
/// Questions X4 answered for a helper.
static ASKS: AtomicU64 = AtomicU64::new(0);
/// Of them, those with a drawn place on the way.
static DRAWN: AtomicU64 = AtomicU64::new(0);
/// X4's player while an early pass is out (0: none is).
static PLAYER: AtomicUsize = AtomicUsize::new(0);
/// Questions of a helper with them at an end.
static OF_PLAYER: AtomicU64 = AtomicU64::new(0);
/// Pointers that were not X4's any more when ours were to go back.
static LOST: AtomicU64 = AtomicU64::new(0);

/// `body`, None when it faulted (`filter`). In a unit test it runs bare: the guard is C's.
fn guarded<T>(filter: Filter, body: impl FnOnce() -> T) -> Option<T> {
    if cfg!(test) { Some(body()) } else { guard::catch(filter, body).ok() }
}

/// The pointer at `row` from `from` to `to`; what stood there, NULL when the row is not to be read any more.
fn swap(row: Address, from: Address, to: Address) -> Address {
    guarded(Filter::AccessViolation, || row.compare_exchange_u64(from.value() as u64, to.value() as u64))
        .map_or(Address::NULL, |stood| Address::new(stood as usize))
}

/// `body`, with the lock held, puts drawn places into the rows or takes them out: counted on both sides, so that whoever
/// looks at the rows meanwhile, or has looked before, knows it.
fn counted<R>(body: impl FnOnce() -> R) -> R {
    CHANGES.fetch_add(1, SeqCst);
    let done = body();
    CHANGES.fetch_add(1, SeqCst);
    done
}

/// `body`, a display layer's change, behind the lock and counted.
fn changing<R>(body: impl FnOnce() -> R) -> R {
    PLACES.with_exclusive(|| counted(body))
}

/// A display layer's change of the pointer at `row`, `from` to `to`: what stood there (NULL: not to be read). No helper of
/// an early pass is in the middle of a question then. What it needs to find X4's block again (`engines`) is written before.
pub(crate) fn change(row: Address, from: Address, to: Address) -> Address {
    if early::armed() { changing(|| swap(row, from, to)) } else { swap(row, from, to) }
}

/// `change` from X4's block `own` to `ours`, noted for `engines`; false: not done, X4's stands.
pub(crate) fn put(row: Address, own: Address, ours: Address) -> bool {
    if !early::armed() {
        return swap(row, own, ours) == own;
    }
    changing(|| {
        let Some([block, behind]) = BEHIND.iter().find(|[block, _]| block.load(Relaxed) == 0) else {
            return false;
        };
        behind.store(own.value(), Relaxed);
        block.store(ours.value(), Relaxed);
        let done = swap(row, own, ours) == own;
        if done {
            PUTS.fetch_add(1, Relaxed);
        } else {
            block.store(0, Relaxed);
        }
        done
    })
}

/// `put` undone. Another pointer there: X4's, it stands.
pub(crate) fn take(row: Address, ours: Address, own: Address) {
    if !early::armed() {
        swap(row, ours, own);
        return;
    }
    changing(|| {
        swap(row, ours, own);
        if let Some([block, _]) = BEHIND.iter().find(|[block, _]| block.load(Relaxed) == ours.value()) {
            block.store(0, Relaxed);
            PUTS.fetch_sub(1, Relaxed);
        }
    });
}

/// X4's block behind one of `put`'s.
fn behind(ours: Address) -> Option<Address> {
    if PUTS.load(Relaxed) == 0 {
        return None;
    }
    let found = BEHIND.iter().find(|[block, _]| block.load(Relaxed) == ours.value() && !ours.is_null());
    found.map(|[_, own]| Address::new(own.load(Relaxed)))
}

/// The block a layer found where it put `block` (None: it is not one of ours).
fn under(block: Address) -> Option<Address> {
    own_predict::engines_block(block)
        .or_else(|| render_display::engines_block(block))
        .or_else(|| behind(block))
}

/// X4's own block behind a drawn one (None: it is not one of ours).
fn engines(block: Address) -> Option<Address> {
    lowest(block, under)
}

/// What is left when `under` finds nothing more: two layers can lie on one ship.
fn lowest(block: Address, under: impl Fn(Address) -> Option<Address>) -> Option<Address> {
    let mut own = under(block)?;
    for _ in 1..LAYERS {
        let Some(next) = under(own) else { break };
        own = next;
    }
    Some(own)
}

/// An early pass is released (`out`) or joined.
pub(super) fn pass_out(out: bool) {
    let player = if out { pilot_slots::c_api::canonical_player().value() } else { 0 };
    PLAYER.store(player, Relaxed);
}

/// A question about `ends` is asked, whichever way it is answered.
pub(crate) fn asked(ends: [Address; 2]) {
    let player = PLAYER.load(Relaxed);
    if player != 0 && ends.iter().any(|end| end.value() == player) && early::works_for() {
        OF_PLAYER.fetch_add(1, Relaxed);
    }
}

/// The rows of the view bank `bank` from `object` upwards, by the parents that stand in the rows themselves (X4's walk).
fn each_row(bank: usize, object: Address, mut row: impl FnMut(Address)) {
    let mut link = object;
    for _ in 0..LINKS {
        if link.is_null() {
            return;
        }
        let cache = link.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE);
        let Some(parent) = cache.read::<Address>() else { return };
        row(cache.offset(component_view_cache::proposed::POSE_BLOCK));
        link = parent;
    }
}

/// `question`, one X4 answers from the rows of `ends` and what is above them, asked with X4's own pointers in them; as it
/// is on every thread but an early pass's.
pub(crate) fn with_own_places<R>(ends: [Address; 2], question: impl Fn() -> R) -> R {
    if !early::works_for() {
        return question();
    }
    let bank =
        image::read_global::<u32>(&component::global::VIEW_CACHE_LATEST_INDEX).unwrap_or(0) as usize & 1;
    ASKS.fetch_add(1, Relaxed);
    lend(bank, ends, engines, &question).unwrap_or_else(question) // (a fault of X4's own comes again without the lock)
}

/// What `look` sees of the rows with no change of a display layer in between, and the number of changes until then. It is
/// given what finds X4's block behind a drawn one (None: the block is X4's own). Without the lock: the radar's search
/// (`radar_beside`) asks thousands of times a step, and the menus must not wait for it.
pub(super) fn settled<R>(look: impl Fn(fn(Address) -> Option<Address>) -> R) -> (R, u64) {
    loop {
        let before = CHANGES.load(Acquire);
        if before.is_multiple_of(2) {
            let seen = look(engines);
            if stands_since(before) {
                return (seen, before);
            }
        }
        core::hint::spin_loop();
    }
}

/// No display layer has changed a pointer, and no loan has ended, since `settled` gave `changes`.
pub(super) fn stands_since(changes: u64) -> bool {
    fence(SeqCst);
    CHANGES.load(Relaxed) == changes
}

/// The loan itself: `engines` finds X4's block behind a drawn one. None: the question faulted. Within a question of the
/// same thread the lock is held already, and what that one lent is X4's now.
fn lend<R>(
    bank: usize,
    ends: [Address; 2],
    engines: impl Fn(Address) -> Option<Address>,
    question: &impl Fn() -> R,
) -> Option<R> {
    let me = os::thread_id();
    let loan = || {
        let mut lent = [(Address::NULL, Address::NULL, Address::NULL); ROWS];
        let mut count = 0;
        for end in ends {
            each_row(bank, end, |row| {
                let Some((ours, own)) = row.read::<Address>().and_then(|b| Some((b, engines(b)?))) else {
                    return;
                };
                if count < ROWS && swap(row, ours, own) == ours {
                    lent[count] = (row, ours, own);
                    count += 1;
                }
            });
        }
        let outer = ASKING.swap(me, Relaxed);
        let answer = guarded(Filter::Any, question);
        ASKING.store(outer, Relaxed);
        let give_back = || {
            for &(row, ours, own) in lent[..count].iter().rev() {
                if swap(row, own, ours) != own {
                    LOST.fetch_add(1, Relaxed);
                }
            }
        };
        if count != 0 {
            counted(give_back); // who looked during the loan saw X4's block and may ask X4 behind it
        }
        DRAWN.fetch_add(u64::from(count != 0), Relaxed);
        answer
    };
    if ASKING.load(Relaxed) == me { loan() } else { PLACES.with_exclusive(loan) }
}

/// Every counter 0 (the arm).
pub(super) fn reset() {
    for counter in [&ASKS, &DRAWN, &LOST, &OF_PLAYER] {
        counter.store(0, Relaxed);
    }
    for [block, _] in &BEHIND {
        block.store(0, Relaxed);
    }
    PUTS.store(0, Relaxed);
}

/// The row's fields.
pub(super) fn fields(row: &mut Row<'_>) {
    let counters =
        [("pe_asks", &ASKS), ("pe_drawn", &DRAWN), ("pe_drawn_lost", &LOST), ("pe_player", &OF_PLAYER)];
    for (key, counter) in counters {
        row.u64(key, counter.load(Relaxed));
    }
}

/// C's `x4ppath_place_change`, `x4ppath_place_put` and `x4ppath_place_take` (core/gate/hud_thread.h).
mod to_c {
    use super::*;
    x4::c_api_function! { [] x4ppath place_put(row: *mut c_void, own: *mut c_void, ours: *mut c_void) -> c_int
    = c_int::from(super::put(Address::new(row as usize), Address::new(own as usize), Address::new(ours as usize))) }
    x4::c_api_function! { [] x4ppath place_take(row: *mut c_void, ours: *mut c_void, own: *mut c_void)
    = super::take(Address::new(row as usize), Address::new(ours as usize), Address::new(own as usize)) }
    x4::c_api_function! { [] x4ppath place_change(row: *mut c_void, from: *mut c_void, to: *mut c_void) -> *mut c_void
    = super::change(Address::new(row as usize), Address::new(from as usize), Address::new(to as usize)).as_c().cast() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Room for an object of the test: its two rows lie at VIEW_CACHE.
    const OBJECT: usize = component::VIEW_CACHE + 2 * component::VIEW_CACHE_STRIDE;
    /// Such an object.
    #[repr(C, align(16))]
    struct Object([u8; OBJECT]);

    /// The address of something of the test.
    fn at<T>(thing: &T) -> Address {
        Address::new(core::ptr::from_ref(thing) as usize)
    }

    /// `object`'s row in the bank `bank`: its parent and the pointer to its block.
    fn write(object: &mut Object, bank: usize, parent: Address, block: Address) {
        let cache = component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE;
        for (place, word) in [(cache, parent), (cache + component_view_cache::proposed::POSE_BLOCK, block)] {
            object.0[place..place + 8].copy_from_slice(&(word.value() as u64).to_le_bytes());
        }
    }

    /// The pointer to `object`'s block in the bank `bank`.
    fn block(object: Address, bank: usize) -> Address {
        let cache = object.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE);
        cache
            .offset(component_view_cache::proposed::POSE_BLOCK)
            .read::<Address>()
            .expect("the test's own memory")
    }

    /// A question finds X4's blocks on the way of both ends, ours are back behind it, and the other bank is left alone.
    #[test]
    fn a_question_sees_x4s_own_places_and_the_drawn_ones_come_back() {
        let (own, ours) = ([[0u8; 64]; 2], [[1u8; 64]; 2]);
        let engines = |b: Address| (0..2).find(|&i| at(&ours[i]) == b).map(|i| at(&own[i]));
        let (mut ship, mut sector) = (Object([0; OBJECT]), Object([0; OBJECT]));
        let above = at(&sector);
        write(&mut sector, 1, Address::NULL, at(&ours[1]));
        write(&mut ship, 1, above, at(&ours[0]));
        write(&mut ship, 0, above, at(&ours[0]));
        let (ship, drawn) = (at(&ship), DRAWN.load(Relaxed));
        let seen = lend(1, [ship, above], engines, &|| [block(ship, 1), block(above, 1), block(ship, 0)]);
        assert_eq!(seen, Some([at(&own[0]), at(&own[1]), at(&ours[0])]));
        assert_eq!([block(ship, 1), block(above, 1)], [at(&ours[0]), at(&ours[1])]);
        assert_eq!(DRAWN.load(Relaxed), drawn + 1);
        // Nothing of ours on the way: the same answer, nothing lent.
        write(&mut sector, 1, Address::NULL, at(&own[1]));
        assert_eq!(lend(1, [above, Address::NULL], engines, &|| block(above, 1)), Some(at(&own[1])));
        assert_eq!(DRAWN.load(Relaxed), drawn + 1);
        // A question within a question lends what is on its own way; the outer one's loan stands until its own end.
        let mut other = Object([0; OBJECT]);
        write(&mut other, 1, Address::NULL, at(&ours[1]));
        let other = at(&other);
        let both = || [block(ship, 1), block(other, 1)];
        let within = || (lend(1, [ship, other], engines, &both), both());
        let seen = lend(1, [ship, Address::NULL], engines, &within);
        assert_eq!(seen, Some((Some([at(&own[0]), at(&own[1])]), [at(&own[0]), at(&ours[1])])));
        assert_eq!(both(), [at(&ours[0]), at(&ours[1])]);
    }

    /// Whoever looks at the rows during a loan learns behind it that they have changed: ours are back.
    #[test]
    fn the_end_of_a_loan_counts_as_a_change() {
        let (own, ours) = ([0u8; 64], [1u8; 64]);
        let engines = |b: Address| (b == at(&ours)).then(|| at(&own));
        let mut ship = Object([0; OBJECT]);
        write(&mut ship, 1, Address::NULL, at(&ours));
        let ship = at(&ship);
        let look = || settled(|_| block(ship, 1));
        let (seen, changes) = lend(1, [ship, Address::NULL], engines, &look).expect("no fault");
        assert_eq!((seen, block(ship, 1)), (at(&own), at(&ours)));
        assert!(!stands_since(changes));
        // While one is made the number is odd (nobody settles on what they see), behind it even again and larger.
        let within = changing(|| CHANGES.load(Relaxed));
        assert!(within % 2 == 1 && settled(|_| ()).1 > within);
    }

    /// X4's block is found below two layers.
    #[test]
    fn two_layers_on_one_ship_are_both_looked_through() {
        let [own, first, second] = [0x10, 0x20, 0x30].map(Address::new);
        let under =
            |b: Address| [(first, own), (second, first)].iter().find(|(at, _)| *at == b).map(|(_, to)| *to);
        assert_eq!([second, first, own].map(|b| lowest(b, under)), [Some(own), Some(own), None]);
    }

    /// A layer without a list we can read leaves X4's block with its own, and takes it back.
    #[test]
    fn a_layer_leaves_x4s_block_behind_its_own() {
        let word = Address::new(0x10).value() as u64;
        let row = at(&word);
        let (own, ours) = (Address::new(0x10), Address::new(0x7f30));
        assert!(put(row, own, ours) && row.load_plain::<u64>() == 0x7f30);
        assert!(!put(row, own, ours) && row.load_plain::<u64>() == 0x7f30);
        take(row, ours, own);
        assert_eq!((row.load_plain::<u64>(), behind(ours), behind(Address::NULL)), (0x10, None, None));
    }

    /// A display layer's change takes only the pointer it expects, and says what stood there.
    #[test]
    fn a_change_takes_only_the_pointer_it_expects() {
        let word = Address::new(0x10).value() as u64;
        let row = at(&word);
        assert_eq!(change(row, Address::new(0x20), Address::new(0x30)), Address::new(0x10));
        assert_eq!(row.load_plain::<u64>(), 0x10);
        assert_eq!(change(row, Address::new(0x10), Address::new(0x30)), Address::new(0x10));
        assert_eq!(row.load_plain::<u64>(), 0x30);
    }
}
