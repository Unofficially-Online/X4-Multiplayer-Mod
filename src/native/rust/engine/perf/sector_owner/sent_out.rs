//! WHAT A POD WAS SENT OUT FOR GOES WITH IT. A pod has no order: the script that launches it starts another one for its pilot and
//! gives it what it needs, the ship to board, the place on its hull, the boarding. When a sector is handed over, and at each
//! border of an owned one, every ship's pilot begins anew with X4's first script (`pilot::start`), which looks for an order. A drone
//! has a mother ship and is told to dock there, and that is right. A pod has none and is told to wait where it is, for ever.
//! READING of X4's scripts, for no game has had a boarding in it: a boarding goes on when no pod is on its way any longer, without
//! an end to the waiting. So one whose pods wait never goes on, and the marines sit in them.
//! IT TAKES NO SECOND PLAYER. The sector of a boarding is everybody's from the order on (`boarded`), and that is a hand-over:
//! MEASURED in five games, 218 to 586 steps from the wish to the opening. The pods leave some 60 steps behind the order.
//!
//! So the owner tells with the notes of such a pilot which of these scripts (`ERRANDS`) he runs, and what it was given
//! (`NAMES`). When he begins anew, that script begins, with the same, by X4's own start for a script with parameters. The notes go
//! with that. A pod says once more that it has started: X4 has it in its group and in the boarding already, and leaves it at that.
//! WHO HAS NOTHING TO DO, a pod that sticks to the hull, begins nothing: told to wait, it would turn where it hangs. That is one
//! without a script at the FIRST word of a hand-over. The scripts end behind it, and the owner may tell once more before the pilot
//! begins anew: a drone has no script then either, and its notes say `FIRST`, so it flies home.
//! `sown_so_told`: such pilots told by this PC. `sown_so_went`: those that went on with it, `sown_so_idle` those left alone, and
//! `sown_so_sum` one number of all three: the same on every PC, and above 0 `sown_so_went` says that this stands. `sown_so_lost`:
//! what one was sent to is gone, or X4 has no such script: he waits, as before.
//! Not covered: what a drone was sent to fetch, it flies home without it; the people of a crew that is exchanged between two ships:
//! the scripts of both ships begin anew, too, and look for no pod of before; a ship somebody has claimed in the seconds since.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, value};
use x4::{Address, Row, lockstep, registry};

use super::boards::{self, RemoveFn};
use super::events::count;
use super::values::{self, Fresh, NOTHING};
use super::{borders, leave, orders, pilot, rests};

/// One of X4's scripts a pod is sent out with.
struct Errand {
    /// Its name.
    name: &'static [u8],
    /// The names of what it is given that goes with it, as it keeps them.
    given: &'static [&'static [u8]],
    /// The others it asks for and does not use.
    unused: &'static [&'static [u8]],
    /// The first of `given` is what it is sent to: without one there is nothing to do.
    has_target: bool,
}

/// These scripts. In each the way of a turn is in X4's own `debugchance`, too, which is left at nothing.
static ERRANDS: [Errand; 4] = [
    Errand {
        name: b"boarding.pod",
        given: &[b"$target", b"$operation", b"$targetpos", b"$initialwaittime"],
        unused: &[b"$targetrot"],
        has_target: true,
    },
    Errand {
        name: b"move.claim",
        given: &[b"$target", b"$oldrole", b"$recycle"],
        unused: &[],
        has_target: true,
    },
    Errand {
        name: b"move.crewtransferpod",
        given: &[b"$target", b"$origin", b"$arrivaltime"],
        unused: &[],
        has_target: true,
    },
    Errand { name: b"move.escapepod", given: &[b"$origin", b"$attacker"], unused: &[], has_target: false },
];

/// The names in a pilot's notes: which of the scripts it is, counted from 1, `IDLE` or `FIRST`, then what it was given.
pub(super) const NAMES: [&[u8]; 5] =
    [b"$x4mp_sent", b"$x4mp_sent_1", b"$x4mp_sent_2", b"$x4mp_sent_3", b"$x4mp_sent_4"];
/// See `NAMES`: he has nothing to do.
const IDLE: u32 = 0;
/// See `NAMES`: he has no order, and what he runs is none of these: he begins anew with X4's first script.
const FIRST: u32 = ERRANDS.len() as u32 + 1;
/// The type of a whole number, as X4's scripts keep it.
const NUMBER: u32 = 1;
/// What one script is given, at most.
const MOST: usize = 5;

/// Pilots with such a script this PC told of.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Those that went on with it here,
static WENT: AtomicU64 = AtomicU64::new(0);
/// those left alone,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// one number of all,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and those that could not go on.
static LOST: AtomicU64 = AtomicU64::new(0);

/// What the owner tells of what a pilot was sent out for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Told {
    /// What the pilot's notes say, if they do.
    Noted,
    /// Nothing, on no PC.
    No,
    /// See `FIRST`.
    First,
    /// He has nothing to do.
    Idle,
    /// The script `errand` of `ERRANDS`, at the call stack entry `script`.
    Is {
        /// See there.
        errand: usize,
        /// See there.
        script: Address,
    },
}

impl Told {
    /// The names and values the notes get.
    pub(super) fn notes(self) -> impl Iterator<Item = (&'static [u8], Fresh)> {
        let (number, own) = match self {
            Self::Noted | Self::No => (None, None),
            Self::First => (Some(FIRST), None),
            Self::Idle => (Some(IDLE), None),
            Self::Is { errand, script } => (Some(errand as u32 + 1), Some((&ERRANDS[errand], script))),
        };
        let given = own.into_iter().flat_map(|(own, script)| {
            NAMES[1..].iter().zip(own.given).filter_map(move |(&name, &asked)| {
                let place = rests::place_of(script, asked)?;
                (place.load_plain::<u32>() != NOTHING).then(|| (name, Fresh::like(place)))
            })
        });
        number.map(|number| (NAMES[0], Fresh::number(number))).into_iter().chain(given)
    }
}

/// What the `pilot` of `ship` was sent out for, on its owner's PC.
pub(super) fn told(ship: Address, pilot: Address) -> Told {
    let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let told = of(pilot, runtime, || has_no_order(ship));
    if matches!(told, Told::Is { .. }) {
        count(&TOLD);
    }
    told
}

/// `ship` is one of the smallest, no player flies it, and it has no order, not even one to fall back to.
fn has_no_order(ship: Address) -> bool {
    let is_small = ship.component().and_then(|own| own.is_class(class_id::proposed::SHIP_XS as i32));
    is_small == Some(true)
        && !borders::is_flown(ship)
        && orders::queue(ship).next().is_none()
        && orders::default_of(ship).is_none()
}

/// See `told`: of the pilot of the ship with the runtime ID `ship`; `has_no_order` as the function of that name.
pub(super) fn of(pilot: Address, ship: u64, has_no_order: impl FnOnce() -> bool) -> Told {
    let Some(first) = rests::stack(pilot).last() else {
        // His scripts may have ended for an earlier word of the same hand-over: then his notes have it.
        let is_idle = rests::note(pilot, NAMES[0]).is_none() && has_no_order();
        return if is_idle { Told::Idle } else { Told::Noted };
    };
    let errand = ERRANDS.iter().position(|errand| rests::is(first, errand.name)).filter(|&errand| {
        let own = &ERRANDS[errand];
        // Who claims a ship is its pilot in the end, and it is no pod's.
        !own.has_target
            || rests::variable(first, own.given[0]).and_then(object).is_some_and(|target| target != ship)
    });
    match errand {
        Some(errand) => Told::Is { errand, script: first },
        None if has_no_order() => Told::First,
        None => Told::No,
    }
}

/// The runtime ID in a value of this type that holds this, if it names an object.
fn object((kind, held): (u32, u64)) -> Option<u64> {
    (kind == value::TYPE_COMPONENT && held != 0).then_some(held)
}

/// Every PC in the same step: `pilot`, who has no script, goes on with what his notes say he was sent out for. False: they say
/// nothing, or he can not.
pub(super) fn goes_on(pilot: Address) -> bool {
    let runtime = pilot.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let key = leave::key_of(runtime).unwrap_or(0);
    goes_on_with(pilot, key, |id| registry::find(id).is_some(), boards::ours_to_remove(), pilot::start_with)
}

/// See `goes_on`: `key` is his; `lives`: an object with this runtime ID is there; `remove` is X4's; `start` starts a script for
/// him with what it is given.
pub(super) fn goes_on_with(
    pilot: Address,
    key: u64,
    lives: impl Fn(u64) -> bool,
    remove: RemoveFn,
    start: impl FnOnce(Address, &[u8], Address) -> bool,
) -> bool {
    let Some((NUMBER, number)) = rests::note(pilot, NAMES[0]) else {
        return false;
    };
    let number = number as u32;
    let is_idle = number == IDLE;
    let errand = ERRANDS.get((number as usize).wrapping_sub(1));
    let begun = errand.is_some_and(|errand| {
        let mut given = Given::new();
        given.fill(pilot, errand, lives).is_some_and(|map| start(pilot, errand.name, map))
    });
    for name in NAMES.into_iter().filter(|name| rests::has_note(pilot, name)) {
        boards::take_away(pilot, name, remove);
    }
    if number == FIRST {
        return false;
    }
    count(match (is_idle, begun) {
        (true, _) => &LEFT,
        (_, true) => &WENT,
        _ => &LOST,
    });
    let what = u64::from(number) | u64::from(begun) << 32;
    SUM.store(lockstep::mix(SUM.load(Relaxed) ^ key ^ what), Relaxed);
    is_idle || begun
}

/// Words of a place in one of X4's maps: what is above it, the smaller ones, the greater ones, its balance, the hash of its
/// name, the name, and the value.
const NODE: usize = 11;
/// See `NODE`.
const GREATER: usize = 2;

/// What a script is given, in a map as X4 reads it (0x10652c0): from its first place on, each time to the next greater one,
/// until it is back at the map itself. X4 copies each name and value and keeps nothing of it. The places stand in one row.
pub(super) struct Given {
    /// The map: what is above it, its first place, two words, where to begin, how many there are, two words.
    map: [u64; 8],
    /// The places.
    places: [[u64; NODE]; MOST],
}

impl Given {
    /// Nothing yet.
    const fn new() -> Self {
        Self { map: [0; 8], places: [[0; NODE]; MOST] }
    }

    /// What the notes of `pilot` say `errand` was given; where X4 reads it, as long as this stays where it is. None: what he was
    /// sent to is gone.
    fn fill(&mut self, pilot: Address, errand: &Errand, lives: impl Fn(u64) -> bool) -> Option<Address> {
        let map = self.map.as_mut_ptr() as usize;
        let first = self.places.as_mut_ptr() as usize;
        let place = |at: usize| (first + at * size_of::<[u64; NODE]>()) as u64;
        if errand.has_target {
            rests::note(pilot, NAMES[1]).and_then(object).filter(|&target| lives(target))?;
        }
        let told = errand.given.iter().zip(&NAMES[1..]).map(|(own, name)| (own, rests::note(pilot, name)));
        let all = told.chain(errand.unused.iter().map(|own| (own, None)));
        let mut used = 0;
        for (at, (own, value)) in all.take(MOST).enumerate() {
            // X4 puts the first letter before the others itself.
            let name = &own[1..];
            let (kind, held) = value.unwrap_or((NOTHING, 0));
            let above = if at == 0 { map as u64 } else { place(at - 1) };
            let [a, b, c, d] = values::string(name);
            self.places[at] = [above, 0, 0, 0, values::hash(name), a, b, c, d, kind.into(), held];
            if at > 0 {
                self.places[at - 1][GREATER] = place(at);
            }
            used = at as u64 + 1;
        }
        self.map = [map as u64, place(0), 0, 0, place(0), used, 0, 0];
        Some(Address::new(map))
    }
}

/// What is the same on every PC.
pub(super) const fn counters() -> [&'static AtomicU64; 4] {
    [&WENT, &LEFT, &SUM, &LOST]
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_so_told", TOLD.load(Relaxed));
    row.u64("sown_so_went", WENT.load(Relaxed));
    row.u64("sown_so_idle", LEFT.load(Relaxed));
    row.u64("sown_so_sum", SUM.load(Relaxed));
    row.u64("sown_so_lost", LOST.load(Relaxed));
}
