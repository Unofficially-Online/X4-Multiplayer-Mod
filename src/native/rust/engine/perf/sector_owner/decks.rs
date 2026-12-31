//! WHAT HANGS IN A SHIP AND HAS A BODY OF ITS OWN LIES WHERE THE SHIP LIES: its decks (X4's `NavContext`) and its dock area.
//! X4 has a scene of its physics for the sector its player is in, and `view_scenes` has one for each other player's. When a
//! ship goes to another sector X4 takes that ship's own body away and makes it anew in the scene there, and does nothing about what
//! hangs in it (READING: slots 586 and 587 of a Destructible and `Ship::Move`). In the plain game that never shows: only the
//! player's own ship keeps all its attention on such a way, and X4's scene goes along with that one. Here another player's ship
//! goes from one scene to another, and its decks and its dock stayed in the scene of the sector it had left.
//! MEASURED (crew68, crew70 and words308-0570, kits 0568 and 0570): from the step player 1's battleship crossed into a sector
//! that is everybody's (8,847, 8,835, 8,858) its two decks and its dock area stood elsewhere on the two PCs in every posing, up
//! to 33 of them, and `sown_pb_places` was unlike for good. The ship itself was alike, the fighter in its dock, too, and so was
//! every word of the three things themselves that says where they hang. On player 2's PC they stood still for two or three steps
//! while the ship flew at 115 m/s: so is a place that is worked out over the way from one cluster to another. That they lay in
//! the other scene is INFERENCE, and `_moved` shows it.
//! What it does to a game: whoever flies to that dock flies through it on one PC and against it on the other (INFERENCE).
//!
//! So in the step in which every PC poses the bodies of a ship that crossed, or of a sector that opened (`poses`), each PC looks
//! first whether something there hangs in a ship and has its bodies in another scene than that ship. X4 takes those away and
//! makes them anew, by the pair of calls it has for it and uses itself when somebody comes into a room (READING, `Room`'s slot
//! 701). They are posed with all others then. Which PC had them elsewhere is each one's own, so nothing is told.
//! A DOCK AREA'S BODY IS A THIRD ONE (`THIRD_BODY`). X4 makes it when the thing comes into view, in the scene of that moment, and
//! takes it away when it goes out of view; neither a ship's way to another sector nor that pair of calls touches it (READING, slots
//! 701, 904 and 905). So a dock lay on in the scene its ship had left, and until 30 Dec it was not looked at here. MEASURED
//! (decks308-0582, kit 0582, with the cure for the first two): both decks were made anew and stood alike, the dock area 92e28 stood
//! elsewhere on the two PCs in all 15 posings behind the crossing of 8,778, and `sown_pb_places` stayed unlike to the end. X4 has
//! two calls for that body as well, and with those it is made anew here. A ship can have such a body, too: it is
//! measured by the scene of the ship's own first body.
//! Each PC's own: `sown_dk_moved`, things that lay elsewhere and were made anew, above 0 says that this was needed;
//! `sown_dk_thirds`, how many of them by their third body; `sown_dk_last`, the key of the last; and `sown_dk_docked`, bodies of
//! ships in a ship that lie elsewhere: nothing is done about them, for X4 makes a ship's body itself (`Ship::Move`). Must stay 0:
//! `sown_dk_left`, things that lie elsewhere behind it or have no body any more, and `sown_dk_full`, those there was no room for.
//! Not covered: what the physics kept of a touch with such a deck, which only the PC that had it in the right scene can have.

use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{destructible, physics_body_record};
use x4::{Address, Row, registry};

use super::attention::runtime_of;
use super::events::count;
use super::{hangs, leave, local, pilot, poses};

/// Things that can lie elsewhere in one step.
const ROOM: usize = 64;

/// X4 makes the bodies of this thing where it hangs now, or takes them away.
type BodiesFn = extern "C" fn(Address);

/// See the head.
static MOVED: AtomicU64 = AtomicU64::new(0);
static THIRDS: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static DOCKED: AtomicU64 = AtomicU64::new(0);
static LEFT: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&MOVED, &THIRDS, &LAST, &DOCKED, &LEFT, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC between two steps: what `is_there` names and hangs in a ship has its bodies in that ship's scene behind it.
pub(super) fn home(is_there: impl Fn(Address) -> bool) {
    let (mut those, mut many) = ([(0, Bodies::Two); ROOM], 0);
    poses::each_body(|record, _, own| {
        let Some(which) = Bodies::of(record, own) else { return };
        let is_elsewhere = ship_of(own, which).is_some_and(|ship| lies_elsewhere(record, records(ship)));
        if !is_elsewhere || !is_there(own) {
            return;
        }
        let one = (runtime_of(own), which);
        if which == Bodies::Two && pilot::is_ship(own) {
            count(&DOCKED);
        } else if !those[..many].contains(&one) {
            match those.get_mut(many) {
                Some(to) => (*to, many) = (one, many + 1),
                None => count(&FULL),
            }
        }
    });
    if many == 0 {
        return;
    }
    local::by_some(|| {
        for &(runtime, which) in &those[..many] {
            let Some(own) = registry::find(runtime).map(Address::of) else { continue };
            which.anew(own);
            count(&MOVED);
            if which == Bodies::Third {
                count(&THIRDS);
            }
            LAST.store(leave::key_by_all(runtime).unwrap_or(0), Relaxed);
            let ship = ship_of(own, which).map(records).unwrap_or_default();
            let now = which.records(own);
            if now.iter().all(Option::is_none) || now.into_iter().flatten().any(|at| lies_elsewhere(at, ship))
            {
                count(&LEFT);
            }
        }
    });
}

/// Which bodies of a thing that can be destroyed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Bodies {
    /// The two that X4 makes and takes away together.
    Two,
    /// The one of its own shapes, a dock area's: see the head.
    Third,
}

impl Bodies {
    /// Those that `record` is one of. None: X4 has it for looks from afar, in a scene of its own, and it does not count.
    pub(super) fn of(record: Address, own: Address) -> Option<Self> {
        [Self::Two, Self::Third].into_iter().find(|which| which.records(own).contains(&Some(record)))
    }

    /// Their records in the live thing `own`.
    fn records(self, own: Address) -> [Option<Address>; 2] {
        match self {
            Self::Two => records(own),
            Self::Third => {
                let third = own.offset(destructible::proposed::THIRD_BODY).read::<Address>();
                [third.filter(|record| !record.is_null()), None]
            }
        }
    }

    /// X4 takes them away and makes them where the live thing `own` hangs now.
    fn anew(self, own: Address) {
        use destructible::proposed::function::{MAKE_THIRD_BODY, REMOVE_THIRD_BODY};
        use destructible::proposed::slot::{CREATE_BODIES, REMOVE_BODIES};
        if self == Self::Third {
            [REMOVE_THIRD_BODY, MAKE_THIRD_BODY].iter().for_each(|run| run.as_c_fn::<BodiesFn>()(own));
            return;
        }
        let table = own.load_plain::<Address>();
        for slot in [REMOVE_BODIES, CREATE_BODIES] {
            if let Some(run) = table.offset(slot.offset()).load_plain::<Address>().as_c_fn::<BodiesFn>() {
                run(own);
            }
        }
    }
}

/// The ship in whose scene those bodies of `own` have to lie: the one it hangs in, and for a ship's third body the ship itself.
fn ship_of(own: Address, which: Bodies) -> Option<Address> {
    hangs::ship_over(if which == Bodies::Third { own } else { hangs::parent_of(own) })
}

/// The records of the two bodies a thing that can be destroyed has.
fn records(own: Address) -> [Option<Address>; 2] {
    let all = own.offset(destructible::PHYSICS_RECORDS).read::<[Address; 2]>().unwrap_or([Address::NULL; 2]);
    all.map(|record| Some(record).filter(|record| !record.is_null()))
}

/// The scene the body with this `record` lies in.
fn scene_of(record: Address) -> Option<Address> {
    record.offset(physics_body_record::proposed::SCENE).read::<Address>().filter(|scene| !scene.is_null())
}

/// The body with this `record` lies in another scene than those of its `ship`; one without a body says nothing.
pub(super) fn lies_elsewhere(record: Address, ship: [Option<Address>; 2]) -> bool {
    let home = ship.into_iter().flatten().next().and_then(scene_of);
    home.is_some() && scene_of(record).is_some_and(|scene| Some(scene) != home)
}

/// Its part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_dk_moved", MOVED.load(Relaxed)).u64("sown_dk_thirds", THIRDS.load(Relaxed));
    row.hex_u64("sown_dk_last", LAST.load(Relaxed));
    row.u64("sown_dk_docked", DOCKED.load(Relaxed)).u64("sown_dk_left", LEFT.load(Relaxed));
    row.u64("sown_dk_full", FULL.load(Relaxed));
}
