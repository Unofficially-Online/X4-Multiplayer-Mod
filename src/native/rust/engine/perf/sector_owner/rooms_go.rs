//! THE ROOMS X4 TAKES OUT OF A SHIP OR STATION BY ITSELF. Crew quarters, a common room, a brig hang on a nav context a script has
//! made, and are there while somebody is near. When X4 finds the ship or station less near than `nearby`, and it was nearer before,
//! it ends them at once, with everybody in them (`GO`, called at two places: a ship's or station's change of nearness).
//! How near it is each PC works out from the views that count there, so a player's own ship may be left by its rooms on every PC
//! but his. Outside of a record that is held back like any other end in a sector with an owner: the owner tells it, the others
//! drop theirs (`leave::hold_death`). While a record is done X4's functions run as they are, and so did this one. A crossing is a
//! record, and X4 looks at the ship anew in it.
//! MEASURED (battle53-three, kit 0553f, three logs): player 1's battleship 92dab crossed between two sectors of its own PC about
//! step 4,141. On PCs 2 and 3 alone two things more left the world for the scripts there (`sown_ln_heard` 343 | 345 | 345), and
//! from 4,187 on PC 1 told of a member of the crew, 170fc5 in the common room 92dc0, whom and which the others had no more
//! (`sown_ps_missed`). In 4,903 his script, on PC 1 alone, took four shared numbers, and the worlds parted. shipped49f-66b has the
//! same marks in the same steps. INFERENCE: that it was this; no log has the nearness of that ship on PC 2.
//! So in a sector with an owner the owner tells it, in a record or not, and the others keep the rooms until then.
//! A ship that lies in no sector just then keeps its rooms on every PC: X4 looks again where it comes to lie.
//!
//! THE SCRIPTS HEAR OF IT FIRST. X4 says that the rooms go (`events::ROOMS_GO`), its script takes everybody out in that same
//! call, and only then X4 ends them (READING, 0x464160 and 0x4d4da0). In a sector with an owner that event is kept and told
//! some steps later (`events::nearness`), but the rooms went at once: `leave::hold_death` keeps no nav context. So whoever
//! was in one ended with it, in the midst of what the scripts did with them.
//! MEASURED (kits 0563 and 0565, one scene, player 1 teleports out of a station in 769): the event was kept at that moment and
//! told later; in some of the games people who had been in such a room were dead in 765 or 770 and still stood in the station's
//! list of all who are in it; some 90 to 120 steps later the last who held them let go and they were freed. X4 fell in 892, at
//! the address of one of them, when a mission script counted the station's people.
//! NOW the rooms wait: the owner's X4 ends none at once. When the event has gone to all, the owner tells whose rooms and which
//! (`records::ROOMS`), behind it, and in the record's step every PC ends them by X4's own function, those that never had the
//! place near, too. If somebody has come near again by then they still go: the scripts have been told so, and make new ones.
//! INFERENCE until a game has shown it: that nobody is left in them then, and that X4 falls there no more.
//!
//! In `PERF_YOUNG`, each PC's own. `sown_rq_stay`: rooms this PC would have ended in another PC's sector: above 0
//! this was needed and stands; `_last`, the ship or station of the last ones. `_told`: the owner's, told.
//! `_nowhere`: of a ship in no sector. `_open`: in a record and in everybody's sector, where X4 goes on as it is.
//! In `PERF_SINCE`: `sown_rq_gone`, records done, and `_sum`, one number of them: the same on every PC, `_gone` above 0 says that
//! this stands. `_longest`, the most steps from X4's word to the record's step. Goals 0: `_people`, who was in such rooms still
//! when they went; `_void`, this PC had no such rooms; `_player`, a player stands in them, so they stay; `_nameless`, not
//! everybody can be told which, so they went at once on this PC; `_full`, no room to remember them, so they stay.
//! Not covered: those of `_open`. The rooms go there on the PCs alone that had the ship near before.
//!
//! WHETHER THAT EVER COMES (row 490, a witness, nothing is done about it). MEASURED (75 games of kits 0583 to 0595t on three
//! machines, both logs): `_open` is 0 in all of them. But it counts only what X4 ends in a record; what it ends in everybody's
//! sector at any other time stood in no number. In `PERF_NEXT`: `sown_rq_free`, all rooms X4 went on to end in everybody's sector,
//! in a record or not, and `sown_rq_free_sum`, one number of them, whose, which and in which step, in no order. Both the same on
//! every PC: unlike, one PC alone took rooms out of a ship that all of them work out.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, guard, registry};

use super::events::{self, count};
use super::records::{self, Numbers};
use super::wanted::x4s;
use super::{Decides, attention, built, decides, leave, local, persons, scans};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// X4 ends the rooms on a nav context of a ship or station: that one, the nav context or a room on it.
pub(super) type GoFn = extern "C" fn(Address, Address);
/// Where that stands (9.00). A script's own action calls it, too, at a place of its own, and is let be.
pub(super) const GO: u32 = 0x45_5be0;

/// X4 ends such rooms just now, by itself.
static IS_ON: AtomicBool = AtomicBool::new(false);
/// See the head: kept here,
static STAY: AtomicU64 = AtomicU64::new(0);
/// whose the last ones were,
static LAST: AtomicU64 = AtomicU64::new(0);
/// told by this PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// kept on every PC,
static NOWHERE: AtomicU64 = AtomicU64::new(0);
/// and ended as X4 has it.
static OPEN: AtomicU64 = AtomicU64::new(0);

/// Rooms that wait for their record, at most: a big station has a handful, and so has each large ship in its docks.
const ROOM: usize = 256;
/// Records that stay free for all else.
const SPARE: usize = 256;
/// Things above another one, at most.
const PARENTS: usize = 16;
/// How deep the rooms on a nav context are looked for.
const DEEP: u32 = 3;
/// The owner's, on the frame thread: the ship or station and the nav context, by the names all know, and the step of X4's word.
static WAITING: [Cell<[u64; 3]>; ROOM] = [const { Cell::new([0; 3]) }; ROOM];
/// How many wait.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// See the head: records done,
static GONE: AtomicU64 = AtomicU64::new(0);
/// one number of them,
static SUM: AtomicU64 = AtomicU64::new(0);
/// steps at most,
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// who was still in them,
static PEOPLE: AtomicU64 = AtomicU64::new(0);
/// records without such rooms here,
static VOID: AtomicU64 = AtomicU64::new(0);
/// or with a player in them,
static PLAYER: AtomicU64 = AtomicU64::new(0);
/// rooms without a name,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// and those nobody could remember.
static FULL: AtomicU64 = AtomicU64::new(0);
/// See the head: ended by X4 in everybody's sector,
static FREE: AtomicU64 = AtomicU64::new(0);
/// and one number of them.
static FREE_SUM: AtomicU64 = AtomicU64::new(0);

/// What becomes of such rooms.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Fate {
    /// X4 goes on.
    Goes,
    /// The sector's owner tells it, behind the event that says so.
    IsTold,
    /// They stay.
    Stays,
}

/// See the head: whether a record is done (`in_record`), the ship or station `lies` in a sector, and `who` works that one out.
pub(super) fn fate(in_record: bool, lies: bool, who: Decides) -> Fate {
    match (lies, who) {
        (false, _) if in_record => Fate::Stays,
        (false, _) | (true, Decides::Everyone) => Fate::Goes,
        (true, Decides::Here | Decides::Elsewhere) => Fate::IsTold,
    }
}

/// `sum` and the rooms on `inside` of `whole` that went in step `tick`. In no order: two ships may be left in another order on
/// another PC, in the same step.
pub(super) fn with(sum: u64, whole: u64, inside: u64, tick: u64) -> u64 {
    sum.wrapping_add(built::more(0, whole, inside, tick))
}

/// How many of `waiting` rooms may be told now: none while the event that says so `is_kept` still, and no more than leave
/// `SPARE` of the `free` records.
pub(super) fn may_go(waiting: usize, is_kept: bool, free: usize) -> usize {
    if is_kept { 0 } else { waiting.min(free.saturating_sub(SPARE)) }
}

/// Another session begins.
pub(super) fn forget() {
    let here = [&STAY, &LAST, &TOLD, &NOWHERE, &OPEN, &FREE, &FREE_SUM];
    let since = [&GONE, &SUM, &LONGEST, &PEOPLE, &VOID, &PLAYER, &NAMELESS, &FULL];
    here.into_iter().chain(since).for_each(|own| own.store(0, Relaxed));
    COUNT.store(0, Relaxed);
}

/// X4 ends rooms by itself just now: the record that is done has nothing to do with it.
pub(super) fn is_on() -> bool {
    IS_ON.load(Relaxed)
}

/// X4 found the live `whole` less near than before and ends the rooms on `inside`.
pub(super) extern "C" fn on_go(whole: Address, inside: Address) {
    let go = || x4s::<GoFn>(GO)(whole, inside);
    if !super::requested() || gate::boot_phase() != 3 || !gate::on_frame_thread() || inside.is_null() {
        return go();
    }
    let in_record = leave::is_as_is();
    let sector = local::sector_key(whole.value());
    let who = decides(sector);
    match fate(in_record, sector != 0, who) {
        Fate::Goes => {
            OPEN.fetch_add(in_record.into(), Relaxed);
            if sector != 0 {
                let name = |own| leave::key_of(runtime_of(own)).unwrap_or(0);
                count(&FREE);
                FREE_SUM
                    .store(with(FREE_SUM.load(Relaxed), name(whole), name(inside), gate::tick()), Relaxed);
            }
            go();
        }
        Fate::Stays => count(&NOWHERE),
        Fate::IsTold if who == Decides::Here => {
            if !waits(whole, inside) {
                count(&NAMELESS);
                IS_ON.store(true, Relaxed);
                guard::finally(go, || IS_ON.store(false, Relaxed));
            }
        }
        Fate::IsTold => {
            count(&STAY);
            LAST.store(leave::key_of(runtime_of(whole)).unwrap_or(0), Relaxed);
        }
    }
}

/// The runtime ID of the live thing at `own`.
fn runtime_of(own: Address) -> u64 {
    own.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)
}

/// The owner: the rooms on `inside` wait for their record. False: not everybody can be told which they are.
fn waits(whole: Address, inside: Address) -> bool {
    let names = leave::key_told(runtime_of(whole)).zip(leave::key_told(runtime_of(inside)));
    let Some((whole, inside)) = names else { return false };
    let many = COUNT.load(Relaxed);
    let is_known = WAITING[..many].iter().any(|own| own.get()[..2] == [whole, inside]);
    match WAITING.get(many) {
        _ if is_known => {}
        Some(free) => {
            free.set([whole, inside, gate::tick()]);
            COUNT.store(many + 1, Relaxed);
        }
        None => count(&FULL),
    }
    true
}

/// The owner, behind what the scripts are told of this step: the rooms that wait go into their records.
pub(super) fn say() {
    let many = COUNT.load(Relaxed);
    if many == 0 {
        return;
    }
    let mut is_kept = false;
    events::for_each_kept(|_, keyword| is_kept |= keyword == events::ROOMS_GO);
    let mut told = 0;
    for own in &WAITING[..may_go(many, is_kept, records::free())] {
        let [whole, inside, since] = own.get();
        if !records::tell(records::ROOMS, &[whole, inside, since, 0, 0, 0, 0, 0]) {
            break;
        }
        count(&TOLD);
        told += 1;
    }
    (told..many).for_each(|at| WAITING[at - told].set(WAITING[at].get()));
    COUNT.store(many - told, Relaxed);
}

/// Every PC, in the record's step: those rooms go.
pub(super) fn go(_: u32, _: u8, numbers: &Numbers) {
    let &[whole, inside, since, ..] = numbers;
    count(&GONE);
    SUM.store(built::more(SUM.load(Relaxed), whole, inside, gate::tick()), Relaxed);
    LONGEST.fetch_max(gate::tick().saturating_sub(since), Relaxed);
    let live = |key| leave::here(key).filter(|&own| !registry::is_dead(own));
    let Some((whole, inside)) = live(whole).zip(live(inside)) else {
        return count(&VOID);
    };
    if (1..=PLAYERS_MAX as u32).any(|slot| is_in(scans::player_in(slot), inside)) {
        return count(&PLAYER);
    }
    attention::rooms_of(inside, DEEP, true, &mut |room, _| {
        let people = built::children(room).filter(|&own| persons::is_person(own) && !registry::is_dead(own));
        PEOPLE.fetch_add(people.count() as u64, Relaxed);
    });
    x4s::<GoFn>(GO)(whole, inside);
}

/// The live thing at `own`, if there is one, is in `inside`.
fn is_in(own: Address, inside: Address) -> bool {
    let some = |own: Address| Some(own).filter(|own| !own.is_null());
    let parent = |of: &Address| of.offset(component::PARENT.offset).read::<Address>().and_then(some);
    core::iter::successors(some(own), parent).take(PARENTS).any(|above| above == inside)
}

/// The part of the `PERF_YOUNG` row: this PC's own.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_rq_stay", STAY.load(Relaxed));
    row.hex_u64("sown_rq_last", LAST.load(Relaxed));
    row.u64("sown_rq_told", TOLD.load(Relaxed));
    row.u64("sown_rq_nowhere", NOWHERE.load(Relaxed));
    row.u64("sown_rq_open", OPEN.load(Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_rq_gone", GONE.load(Relaxed)).hex_u64("sown_rq_sum", SUM.load(Relaxed));
    for (name, own) in [
        ("sown_rq_longest", &LONGEST),
        ("sown_rq_people", &PEOPLE),
        ("sown_rq_void", &VOID),
        ("sown_rq_player", &PLAYER),
        ("sown_rq_nameless", &NAMELESS),
        ("sown_rq_full", &FULL),
    ] {
        row.u64(name, own.load(Relaxed));
    }
}

/// The part of the `PERF_NEXT` row: both the same on every PC.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_rq_free", FREE.load(Relaxed)).hex_u64("sown_rq_free_sum", FREE_SUM.load(Relaxed));
}
