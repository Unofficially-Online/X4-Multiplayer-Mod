//! WHAT A SCRIPT SAYS TO A CHAIR COUNTS ON EVERY PC (rows 303 and 413 of sharing).
//! X4's people turn the chair they walk to away from its desk, sit down, and leave it facing the desk again: one script of X4's
//! says so to the chair (`animate_chair`). READING (0xbcfa00, 0x456440, 0x771860): that does nothing at all where the room with
//! the chair is not shown at its nearness. In the plain game nobody sees such a room. Here the players have the same world and
//! each their own nearness while a sector has an owner: the chair turns on the PC with a player near, the script goes on alike on
//! all of them, and nobody makes up for it when the sector opens. X4 sets a chair by itself only for somebody who sits, when
//! their body is made (0x6c65c0). An empty one stays in the first state it has.
//! MEASURED (docks406-0582, both logs): behind the opening of 6,768 the third chair of the freighter 4fa10 faced its desk on
//! PC 1 and was turned away on PC 2, in every posing: its seven solid parts were the only ones of 301 in another state, and the
//! body had another shape on each PC (`sown_po_shapes`). One of the crew walked to a chair on that bridge, and the script that
//! waits until they are within 3 m of it went on in 7,135 on PC 2 and in 7,136 on PC 1, with a shared number each: the worlds
//! parted. INFERENCE: that it was this chair, and that the place of a seat goes with the part of the chair that turns.
//!
//! So every PC notes what the scripts say to each chair, ahead of X4, whether X4 does it or not, and from it how the chair stands:
//! X4's states of a chair (`animation_sequences.xml`) in short, a kind and whether it faces its desk. Where every PC poses the
//! bodies of a sector that opened or of a ship that crossed (`poses`), each chair there that a script has spoken to is told
//! by X4's own events, at once, to stand so. X4 has no way from a state to itself: a chair that stands so already does nothing, and
//! so nothing moves beside the player who was near. One on its way is there at once.
//! The same on every PC: `sown_gs_told`, what scripts said, `sown_gs_sum`, a number of it all, and `sown_gs_chairs`, chairs told
//! at a posing. Each PC's own: `sown_gs_deaf`, how much of `_told` X4 did nothing about here; `sown_gs_put`, chairs that
//! stood otherwise and were put right, above 0 says that this was needed, and `sown_gs_last`, the key of the last one's room.
//! Must stay 0: `sown_gs_full`, there was no room for a chair, and `sown_gs_left`, X4's events could not be sent.
//! Not covered: a chair nobody has spoken to since sectors have owners (it stands as X4 made it, on every PC alike unless
//! somebody sat down there by themselves), one a player sits in or has left (`chairs`; what scripts say to it while a player of
//! places 2 to 8 sits there: `helm_chairs`), what a script says while the chair still turns (X4 drops it, READING of the states),
//! and a word for later that has not come yet at the second posing.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::{animation, component, connection_record};
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::events::count;
use super::{attention, fences, helm_chairs, leave, loops, poses};

/// X4 turns a chair: the thing it is in, that and the connection of the seat, what to do, the kind of chair the person has (may
/// be null), and in how many seconds, less than 0: now.
pub(super) type TurnFn = extern "C" fn(Address, Address, u32, Address, f64);
/// Where that stands (9.00) for a bridge or cockpit,
pub(super) const ON_BRIDGE: u32 = 0x45_6440;
/// and for a room.
pub(super) const IN_ROOM: u32 = 0x77_1860;
/// Whether something is shown at a nearness: the thing, that, and 0 for the world, not the picture.
type ShownFn = extern "C" fn(Address, i32, i32) -> u8;

/// In a connection: what it hangs on,
const HANGS_ON: usize = 0x40;
/// and in that the record of the part (READING, 0x4562b0).
const RECORD: usize = 0x170;

/// Chairs scripts have spoken to, at most: more than the people who walk near the players of a session.
const ROOM: usize = 1024;

/// What a script says: the kind of chair, and whether it is to face its desk; None: the kind alone.
pub(super) type Word = (i32, Option<bool>);

/// How a chair stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Stands {
    /// X4's number of the event that gives it its kind,
    pub(super) kind: i32,
    /// and whether it faces its desk.
    pub(super) is_active: bool,
}

impl Stands {
    /// How it stands behind `word`. X4 gives it another kind only while it is turned away.
    pub(super) fn hears(self, (kind, active): Word) -> Self {
        let kind = if self.is_active { self.kind } else { kind };
        Self { kind, is_active: active.unwrap_or(self.is_active) }
    }
}

/// A chair scripts have spoken to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Chair {
    /// The runtime ID of what it is in,
    pub(super) on: u64,
    /// where X4 has the name of its part, each PC's own,
    pub(super) name: usize,
    /// how it stands,
    pub(super) stands: Stands,
    /// and what it hears later, and when by the time of the game.
    pub(super) later: Option<(f64, Word)>,
}

impl Chair {
    const NONE: Self = Self { on: 0, name: 0, stands: Stands { kind: 0, is_active: false }, later: None };

    /// One X4 has just made: turned away.
    pub(super) const fn new(on: u64, name: usize, kind: i32) -> Self {
        Self { on, name, stands: Stands { kind, is_active: false }, later: None }
    }

    /// The same at the time `now`.
    pub(super) fn at(self, now: f64) -> Self {
        match self.later {
            Some((due, word)) if due <= now => Self { stands: self.stands.hears(word), later: None, ..self },
            _ => self,
        }
    }

    /// At the time `now` a script says `word` to it, for `delay` seconds later if that is above 0.
    pub(super) fn told(self, now: f64, delay: f64, word: Word) -> Self {
        let own = self.at(now);
        if delay > 0.0 {
            return Self { later: Some((now + delay, word)), ..own };
        }
        Self { stands: own.stands.hears(word), ..own }
    }
}

/// The chairs,
static ALL: [Cell<Chair>; ROOM] = [const { Cell::new(Chair::NONE) }; ROOM];
/// and how many.
static USED: AtomicUsize = AtomicUsize::new(0);

/// See the head.
static TOLD: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static CHAIRS: AtomicU64 = AtomicU64::new(0);
static DEAF: AtomicU64 = AtomicU64::new(0);
static PUT: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static LEFT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    USED.store(0, Relaxed);
    [&TOLD, &SUM, &CHAIRS, &DEAF, &PUT, &LAST, &FULL, &LEFT]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// Those of the `used` ones of `all` that are not `there` any more leave, and the others stay in their order.
pub(super) fn clear(all: &[Cell<Chair>], used: &AtomicUsize, there: impl Fn(u64) -> bool) {
    let mut left = 0;
    for at in 0..used.load(Relaxed) {
        let own = all[at].get();
        if there(own.on) {
            all[left].set(own);
            left += 1;
        }
    }
    used.store(left, Relaxed);
}

/// The place of the chair with the part's name at `name` in the thing `on`, a new one behind the `used` ones of `all` if it has
/// none yet; None: there is no room.
pub(super) fn place<'a>(
    all: &'a [Cell<Chair>],
    used: &AtomicUsize,
    [on, name]: [u64; 2],
    kind: i32,
) -> Option<&'a Cell<Chair>> {
    let name = name as usize;
    let many = used.load(Relaxed);
    let known = all[..many].iter().find(|own| own.get().on == on && own.get().name == name);
    known.or_else(|| {
        let own = all.get(many)?;
        own.set(Chair::new(on, name, kind));
        used.store(many + 1, Relaxed);
        Some(own)
    })
}

/// Where X4 has the name of the part the live connection at `seat` belongs to.
pub(super) fn name_at(seat: Address) -> Option<Address> {
    let known = |at: Address| at.read::<Address>().filter(|own| !own.is_null());
    let record = known(known(seat.offset(HANGS_ON))?.offset(RECORD))?;
    known(record.offset(connection_record::proposed::NAME))
}

/// What X4's number of an action does to a chair.
pub(super) const fn does(action: u32) -> Option<bool> {
    match action {
        animation::proposed::TRIGGER_ACTIVATE_CHAIR => Some(true),
        animation::proposed::TRIGGER_DEACTIVATE_CHAIR => Some(false),
        _ => None,
    }
}

/// A script says to the chair at `seat` in the live thing `room` what `action` is, for somebody with this `config`.
fn note(room: Address, seat: Address, action: u32, config: Address, delay: f64) {
    let (Some(name), Some(kind)) = (name_at(seat), poses::chair_kind(config)) else {
        count(&LEFT);
        return;
    };
    let on = attention::runtime_of(room);
    let there = || [on, name.value() as u64];
    let own = place(&ALL, &USED, there(), kind).or_else(|| {
        clear(&ALL, &USED, |own| registry::find(own).is_some());
        place(&ALL, &USED, there(), kind)
    });
    count(&TOLD);
    let words = [leave::key_by_all(on).unwrap_or(0), action.into(), kind as u64, delay.to_bits()];
    let sum = words.into_iter().fold(gate::tick(), |sum, own| lockstep::mix(sum ^ own));
    SUM.store(lockstep::mix(SUM.load(Relaxed) ^ sum), Relaxed);
    let near = attention::here(room);
    if vtable_entry_of_live::<ShownFn>(room.as_c().cast(), component::slot::ACTIVE_AT)(room, near, 0) == 0 {
        count(&DEAF);
    }
    match own {
        Some(own) => own.set(own.get().told(fences::now(), delay, (kind, does(action)))),
        None => count(&FULL),
    }
}

/// A script has X4 turn a chair in the live thing `room`, by X4's function at `AT`, `ON_BRIDGE` or `IN_ROOM`; at `slot` stand
/// that thing again and the connection of the seat.
pub(super) extern "C" fn on_turn<const AT: u32>(
    room: Address,
    slot: Address,
    action: u32,
    config: Address,
    delay: f64,
) {
    let [_, seat] = slot.load_plain::<[Address; 2]>();
    if helm_chairs::holds(room, seat, action) {
        return;
    }
    if attention::is_on() {
        note(room, seat, action, config, delay);
    }
    let own = image::address(AT).as_c_fn::<TurnFn>().expect("script_chairs: X4's turn of a chair");
    own(room, slot, action, config, delay);
}

/// Every PC between two steps, ahead of the posing: each chair scripts have spoken to and that is in one of those `is_there`
/// stands as they said.
pub(super) fn go(is_there: impl Fn(Address) -> bool) {
    let now = fences::now();
    let states = |own: Address| {
        loops::states(own).fold(0, |sum, (at, [state, next])| {
            [at as u64, state, next].into_iter().fold(sum, |sum, own| lockstep::mix(sum ^ own))
        })
    };
    for at in &ALL[..USED.load(Relaxed)] {
        let own = at.get().at(now);
        at.set(own);
        let Some(room) = registry::find(own.on).map(Address::of).filter(|&room| is_there(room)) else {
            continue;
        };
        count(&CHAIRS);
        let before = states(room);
        if !poses::chair_turns(room, Address::new(own.name), own.stands.kind, own.stands.is_active) {
            count(&LEFT);
        } else if states(room) != before {
            count(&PUT);
            LAST.store(leave::key_by_all(own.on).unwrap_or(0), Relaxed);
        }
    }
}

/// Its part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_gs_told", TOLD.load(Relaxed)).hex_u64("sown_gs_sum", SUM.load(Relaxed));
    row.u64("sown_gs_chairs", CHAIRS.load(Relaxed)).u64("sown_gs_deaf", DEAF.load(Relaxed));
    row.u64("sown_gs_put", PUT.load(Relaxed)).hex_u64("sown_gs_last", LAST.load(Relaxed));
    row.u64("sown_gs_full", FULL.load(Relaxed)).u64("sown_gs_left", LEFT.load(Relaxed));
}
