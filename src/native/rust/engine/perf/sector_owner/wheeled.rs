//! A SHIP THAT CROSSES CAN STEER, or X4 leaves it where it is and says nothing.
//! X4's pathing sends a ship over a border with an event that asks for the controller that steers, and a ship without one does
//! not go (READING, 0x6cf760). Between two sectors of one owner a ship goes without its state (`leave::follow`), and nothing
//! gave it that controller where it had none here. That is so behind a station's dock. The ship has left it at its owner since
//! the last turn and lies in it here still; it lets go of it right before the crossing (`aboard`), and hangs in space with
//! what the dock moved it by (READING, own_snap/steers_of.h). So it is with one that a turn let out and that has not had
//! another turn since. A script's warp, X4's way through a gate, asks for no controller (READING, 0xbf53c0): such a ship goes.
//! FOUND BY READING, NOT BY A GAME. In near32-save (0532) the ship b021a stood in one sector on PC 1 and in another on PC 2,
//! from a step between 9,593 and 11,165 to the end in 21,593: a turn leaves a ship that is in another sector here where it is.
//! WHY IS NOT KNOWN. In PC 2's save it is at rest in space, with a controller, and every other ship of that game that lay in a
//! dock here at such a crossing did go over.
//! THE CURE. In the record's step every PC gives such a ship X4's controller first (`gives`), by the function its pilot's
//! order to fly comes to. Its owner's has one. `X4MP_SECTOR_WHEEL=0` leaves that out, for the red game.
//! ONLY A SHIP GETS IT (row 601). A mission's script moves a whole station into another sector (`warp`), and between two sectors of
//! one owner that is a crossing like a ship's. It was given a controller that steers as well. X4 makes a station's body as one that
//! stands for good, and then it was to be one that moves: X4 wrote a speed where such a body has no place for one, and ended
//! (READING, 0x51bd40, 0xbf3b0, 0x13c4d90; five classes of ships say of themselves that their body can move). MEASURED (the
//! public server, 0.29.9.3, 1 January 2027, step 45,751): X4 ended so on both PCs, called from here. That it was the headquarters
//! is INFERENCE, no row names it: the Terran story moves that station some 20 seconds behind a line of its scientist, and the
//! line had been spoken 20 seconds before.
//! A station crosses as a script's warp does, without one. `X4MP_WHEEL_SHIPS=0`: everything gets one, the red game, it ends X4. In
//! `PERF_NEXT`: `sown_we_no_ship`, things that are no ship and would have got one: above 0 this was needed and stands; `_key` and
//! `_step`, the last one.
//! And whether X4 did it is looked at behind every crossing that a record had it make (`came`), also of a ship that is told
//! whole. Each PC's own: `sown_we_given`, ships that got a controller so; `sown_we_refused`, those X4 left in the sector they
//! were in, and the first of them, `sown_we_refused_key`, `_step` and `_why`. The goal is 0: such a ship is in two places.
//! WHY (`Why`, looked at right before the delivery, share-audit's wish) is a sum: 1, the event asks for a controller and
//! the ship has none; 2, the space it goes to is about to go; 4, the ship itself is. At 1 and 4 X4 leaves the ship where it
//! is. At 2 it does more: a ship in space is taken out of the world, only one in a dock stays (READING, 0x83ae10). Two more ways
//! out that say nothing (READING, 0x6cf760, 0x83a8e0): 8, the event does not let a ship change its sector, and the space is in
//! another one; 16, the space hangs in no world yet (X4 puts it there itself first, and only when that fails the ship stays).
//! 0 is none of the five, and with `sown_we_refused` 0 a ship in two places was taken over and put back by something else: such
//! a way was the zone a turn makes (own_snap.h, `own_snap_make_kids`; `kids_elsewhere=` in the row of a turn).
//! WHAT IT LOOKED LIKE. A ship that lies in another space behind the delivery than the one it was sent into gets a row of
//! its own, `SECTOR_OWNER_STAYED`: the first `SHOWN` that are in another sector, and the first `ASIDE_SHOWN` of the others.
//! `sown_we_aside` counts all of them. `asks` and `crosses` are the event's two words, `was` and `is` the space it lay in
//! before and lies in now, `hangs` 1 when the space `to` hung in the world before, `of` what that one hung in and `why` the sum
//! above. Where `why` is 0 and the ship lies where it lay, X4's last question was answered with no: may this ship lie in this
//! space (READING, 0x7cfd40).
//! NOT COVERED: a ship with a player in it that has none; it is counted when X4 leaves it.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, going_node, universe};
use x4::{Address, Row, gate, image, net};

use super::events::count;
use super::{comes_out, leave, local, pieces, pilot, wings, wrote};

/// 0: a ship crosses with what moves it here. On without it.
const GIVES: &core::ffi::CStr = c"X4MP_SECTOR_WHEEL";
/// See `GIVES`.
static IS_OFF: AtomicBool = AtomicBool::new(false);
/// 0: what is no ship gets one, too.
const SHIPS: &core::ffi::CStr = c"X4MP_WHEEL_SHIPS";
/// See `SHIPS`.
static IS_FOR_ALL: AtomicBool = AtomicBool::new(false);
/// See above: `sown_we_no_ship`, and the last one's key and step.
static NO_SHIP: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// See above: `sown_we_given`
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// and `sown_we_refused`,
static REFUSED: Refused = Refused::new();

/// See above: `sown_we_aside`.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// So many rows a session, for the ships in another sector
const SHOWN: u64 = 32;
/// and for those in another space of the same one.
const ASIDE_SHOWN: u64 = 8;

/// The ships X4 left where they were.
pub(super) struct Refused {
    /// So many times,
    count: AtomicU64,
    /// and the first one: its key, the step and why.
    first: [AtomicU64; 3],
}

impl Refused {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self { count: AtomicU64::new(0), first: [const { AtomicU64::new(0) }; 3] }
    }

    /// The ship with the key `key` was to go into the sector `to` in step `tick`, and is in the sector `is` now. `why`: see
    /// `Why`. True: X4 did not take it there. A sector X4 makes at every load has no key, and nobody can say.
    pub(super) fn notes(&self, key: u64, [is, to]: [u64; 2], tick: u64, why: Why) -> bool {
        let is_refused = to != 0 && is != to;
        if is_refused && self.count.fetch_add(1, Relaxed) == 0 {
            self.first.iter().zip([key, tick, why.0]).for_each(|(own, word)| own.store(word, Relaxed));
        }
        is_refused
    }

    /// How many, and the first one: its key, the step and why.
    pub(super) fn all(&self) -> [u64; 4] {
        let [key, tick, why] = &self.first;
        [&self.count, key, tick, why].map(|own| own.load(Relaxed))
    }

    /// Another session begins.
    fn forget(&self) {
        self.first.iter().chain([&self.count]).for_each(|own| own.store(0, Relaxed));
    }
}

/// What keeps X4 from taking a ship over a border: see the head of this file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Why(u64);

impl Why {
    /// The event `asks` for a controller and the ship `steers` or not; the space it goes to and the ship are about to go or not
    /// (`goes`).
    pub(super) fn of(asks: bool, steers: bool, goes: [bool; 2]) -> Self {
        let [space, ship] = goes.map(u64::from);
        Self(u64::from(asks && !steers) | space << 1 | ship << 2)
    }

    /// And: the space is in another sector and the event does not let a ship go there (`is_shut`); it hangs in no world yet
    /// (`is_loose`).
    pub(super) fn and(self, is_shut: bool, is_loose: bool) -> Self {
        Self(self.0 | u64::from(is_shut) << 3 | u64::from(is_loose) << 4)
    }

    /// Every PC in the record's step, right before X4 is given the event that takes `ship` into `target`. `crosses`: it lets a
    /// ship change its sector.
    pub(super) fn now([asks, crosses]: [bool; 2], ship: Address, target: Address) -> Self {
        let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        let [from, to] = [ship, target].map(|own| local::sector_key(own.value()));
        let is_loose = target.offset(component::IN_UNIVERSE.offset).load_plain::<u8>() == 0;
        Self::of(asks, wings::agent_of(runtime).is_some(), [target, ship].map(is_about_to_go))
            .and(!crosses && from != to, is_loose)
    }
}

/// What there is to see of a crossing right before X4 is given it.
#[derive(Clone, Copy)]
pub(super) struct Before {
    /// The event's two words,
    words: [bool; 2],
    /// what the ship lies in and what the space it goes to hangs in,
    lies: [Address; 2],
    /// that space hangs in the world,
    hangs: bool,
    /// and what will keep X4 from it.
    why: Why,
}

impl Before {
    /// Every PC in the record's step: see `Why::now`.
    pub(super) fn of(words: [bool; 2], ship: Address, target: Address) -> Self {
        Self {
            words,
            lies: [ship, target].map(comes_out::space_of),
            hangs: target.offset(component::IN_UNIVERSE.offset).load_plain::<u8>() != 0,
            why: Why::now(words, ship, target),
        }
    }
}

/// More nodes than X4 passes on the way down in a tree it keeps even.
const DEPTH: usize = 64;

/// The tree with the root `root` holds `object`. `node` reads a node: the lower one, its object and the higher one.
pub(super) fn holds(root: usize, object: usize, node: impl Fn(usize) -> [usize; 3]) -> bool {
    let mut at = root;
    for _ in 0..DEPTH {
        if at == 0 {
            return false;
        }
        let [lower, own, higher] = node(at);
        if own == object {
            return true;
        }
        at = if own < object { higher } else { lower };
    }
    false
}

/// X4 has `object` in its list of what is about to go.
fn is_about_to_go(object: Address) -> bool {
    let own = image::load_global(&universe::global::INSTANCE);
    if own.is_null() {
        return false;
    }
    let word = |at: Address, offset: usize| at.offset(offset).read::<usize>().unwrap_or(0);
    holds(word(own, universe::GOING_ROOT.offset), object.value(), |at| {
        [going_node::LOWER.offset, going_node::OBJECT.offset, going_node::HIGHER.offset]
            .map(|offset| word(Address::new(at), offset))
    })
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(GIVES, &mut text) as usize;
    IS_OFF.store(text.get(..length) == Some(b"0"), Relaxed);
    let length = net::environment_variable(SHIPS, &mut text) as usize;
    IS_FOR_ALL.store(text.get(..length) == Some(b"0"), Relaxed);
    [&GIVEN, &ASIDE].into_iter().chain(&NO_SHIP).for_each(|own| own.store(0, Relaxed));
    REFUSED.forget();
}

/// Every PC in the record's step: `ship`, whose key is `key`, is about to go into another sector of its owner, and lies in no
/// dock.
pub(super) fn gives(key: u64, ship: Address) {
    let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    if IS_OFF.load(Relaxed) || wings::agent_of(runtime).is_some() {
        return;
    }
    if pieces::steer(core::iter::once(key)) != 0 {
        count(&GIVEN);
    }
}

/// The live `object` has nothing that steers it, and this code is about to have X4 give it that: whether it may.
fn is_for(object: Address) -> bool {
    if pilot::is_or_was_ship(object) {
        return true;
    }
    let runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let [times, last @ ..] = &NO_SHIP;
    count(times);
    let words = [leave::key_by_all(runtime).unwrap_or(runtime), gate::tick()];
    last.iter().zip(words).for_each(|(own, word)| own.store(word, Relaxed));
    IS_FOR_ALL.load(Relaxed)
}

/// X4 has delivered the crossing of `ship`, whose key is `key`, into the space `target`, by a record. `before` was looked at
/// before.
pub(super) fn came(key: u64, ship: Address, target: Address, before: Before) {
    let sectors = [ship, target].map(|own| local::sector_key(own.value()));
    let is_refused = REFUSED.notes(key, sectors, gate::tick(), before.why);
    let is = comes_out::space_of(ship);
    if is == target {
        return;
    }
    let aside = ASIDE.fetch_add(1, Relaxed);
    let [refused, ..] = REFUSED.all();
    if is_refused && refused <= SHOWN || !is_refused && aside < ASIDE_SHOWN {
        name(key, [target, is], sectors, before);
    }
}

/// A row for the log: see the head of this file.
fn name(key: u64, [target, is]: [Address; 2], [sector, wanted]: [u64; 2], before: Before) {
    let named = |own: Address| match own.is_null() {
        true => 0,
        false => {
            let runtime = own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
            leave::key_by_all(runtime).unwrap_or(runtime)
        }
    };
    let [was, of] = before.lies.map(named);
    let [asks, crosses] = before.words.map(u64::from);
    wrote::write(|row| {
        row.append_text("SECTOR_OWNER_STAYED ").u64("tick", gate::tick()).hex_u64("ship", key);
        row.hex_u64("to", named(target)).hex_u64("was", was).hex_u64("is", named(is)).hex_u64("of", of);
        row.hex_u64("sector", sector).hex_u64("wanted", wanted).u64("asks", asks).u64("crosses", crosses);
        row.u64("hangs", before.hangs.into()).u64("why", before.why.0);
        true
    });
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    let [refused, key, tick, why] = REFUSED.all();
    row.u64("sown_we_given", GIVEN.load(Relaxed)).u64("sown_we_refused", refused);
    row.u64("sown_we_aside", ASIDE.load(Relaxed));
    row.hex_u64("sown_we_refused_key", key).u64("sown_we_refused_step", tick).u64("sown_we_refused_why", why);
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    let [times, key, step] = NO_SHIP.each_ref().map(|own| own.load(Relaxed));
    row.u64("sown_we_no_ship", times).hex_u64("sown_we_no_ship_key", key).u64("sown_we_no_ship_step", step);
}

/// What session/own_snap/steers_of.h asks.
mod to_c {
    x4::c_api_function! {
        [] x4sown wheel_for(object: usize) -> u32 = super::is_for(x4::Address::new(object)).into()
    }
}
