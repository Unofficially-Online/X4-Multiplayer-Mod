//! X4MP_ZONE_HOLDS (default `1`): who only shows a temporary zone does not keep it.
//!
//! Once a minute X4 asks each temporary zone whether it may go (0x839de0). An empty one stays while somebody holds it,
//! or when somebody held it or let it go less than a second ago: one list for all has a count and a time for each
//! (`reference_table`), and two functions write there, one for a hold and one for a letting go. Whoever does that in the
//! simulation does it on every PC in the same step. This PC's own do not: the guidance of its active mission, which copies
//! its way, looks for a new one and lets the old one go every few steps; the script of its player's own course, which ends
//! it within a step when the ship is there; its map, which copies the missions it draws; and whatever else its menus and
//! pictures ask between two steps (`whose`).
//!
//! MEASURED (a game of players on 0.29.6, two PCs' logs): X4 asked one empty zone on both PCs in the same step; the PC
//! of the player who had an active mission and his map open kept it, the other one took it away, and 24 steps later the
//! worlds were counted as unlike. WHO had held it is not known: no log said so. It does now: `ZONE_KEPT` in the note file,
//! for each empty zone that stays, names the last hold and the last letting go (`asked`).
//!
//! So what this PC alone holds or lets go is kept here (`own`) and never reaches X4's list. The object itself stays in
//! memory as before: who holds a zone there has it by X4's count of references as well. When a zone goes that a way leads
//! through, X4 takes it out of the way and looks for a new one, as it does for a ship that was shot.
//!
//! The value is the host's, the same on every PC; `2` only counts (a test's red side). In `TEMPZONE_LOCAL`: `zh_held`,
//! `zh_let_go` and `zh_sum` are those of missions, orders and scripts, `zh_way` and `zh_way_sum` those of flights, warps
//! and the rest, `zh_empty`, `zh_kept` and `zh_kept_sum` X4's questions: all of them have to be alike on every PC.
//! `zh_own`, `zh_own_now`, `zh_own_full`, `zh_own_strays` and `zh_own_went` are each PC's own. `_full`, goal 0: no room
//! here, X4's list had it; `_strays`, goal 0 but for a course that was in the save (`Own::is_from_save`): let go here, but
//! held in X4's list; `_went`: a zone went that this PC's way or map still named (`ZONE_WENT` in the note file).
//! History: docs/native/history/tempzone_local.md
mod asked;
mod own;
#[cfg(test)]
mod tests;
mod whose;

use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{component, zone};
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, Row, gate, image, stack};

use crate::perf::switches;

use super::types::FRAMES;
use asked::Doing;
use own::Own;

/// The switch.
const SWITCH: &CStr = c"X4MP_ZONE_HOLDS";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;

/// X4's list hears that a zone is held: the zone, and whether a second list hears of it as well.
type Hold = extern "C" fn(Address, u8);
/// X4's list hears that a zone was let go.
type LetGo = extern "C" fn(Address);
/// An event for a zone: the zone, whose event it is, the event, and X4's fourth register.
type Told = extern "C" fn(Address, Address, Address, Address) -> usize;

/// The two functions' first instruction: `mov [rsp + 0x10], rbx`, `mov [rsp + 8], rbx`.
const HEADS: [&[u8]; 2] = [&[0x48, 0x89, 0x5c, 0x24, 0x10], &[0x48, 0x89, 0x5c, 0x24, 0x08]];
/// An event for a zone, by its place in a zone's virtual table.
const TOLD: (usize, u32) = (15, 0x0083_9de0);
/// What X4 knows of a zone's macro: from the word at `MACRO` of the zone.
const ZONE_DEFAULTS: u32 = 0x0085_e170;
/// See `ZONE_DEFAULTS`.
const MACRO: usize = 0x60;
/// The byte of it that says 'temporary'.
const TEMPORARY: usize = 0x521;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// X4's functions are ours.
static TAKEN: AtomicBool = AtomicBool::new(false);
/// The two that write to X4's list.
static DOORS: Doors<2> = Doors::untaken();
/// What this PC alone holds.
static OWN: Own = Own::new();
/// This PC's own holds and lettings go, both.
static OWNS: AtomicU64 = AtomicU64::new(0);
/// Those lettings go of them that were not held here: X4's list has them.
static STRAYS: AtomicU64 = AtomicU64::new(0);
/// Zones that went while this PC still held them here.
static WENT: AtomicU64 = AtomicU64::new(0);
/// The simulation's holds through missions, orders and scripts,
static HELD: AtomicU64 = AtomicU64::new(0);
/// its lettings go,
static GONE: AtomicU64 = AtomicU64::new(0);
/// and which zones, in which steps.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The simulation's others, holds and lettings go,
static WAYS: AtomicU64 = AtomicU64::new(0);
/// and which zones, in which steps.
static WAYS_SUM: AtomicU64 = AtomicU64::new(0);

/// The switch's value for its text: 1, 2 (count only; X4's list hears of everything), else 0; unset (no build of ours:
/// the native Linux X4) is X4's way.
fn read(text: &[u8]) -> u32 {
    match text {
        b"1" => 1,
        b"2" => 2,
        _ => 0,
    }
}

/// The switch's value.
fn switch() -> u32 {
    if SWITCHED.load(Relaxed) == UNREAD {
        let mut text = [0; 8];
        let length = switches::setting(SWITCH, &mut text) as usize;
        SWITCHED.store(read(text.get(..length).unwrap_or(&[])), Relaxed);
    }
    SWITCHED.load(Relaxed)
}

/// One number for zone `id` in a step, to be added up in any order.
fn mixed(id: u64, tick: u64, what: u64) -> u64 {
    let word = id ^ tick.rotate_left(40) ^ what;
    word.wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29).wrapping_mul(0xbf58_476d_1ce4_e5b9)
}

/// The game runs, not its load.
fn is_playing() -> bool {
    gate::active() && gate::boot_phase() == 3
}

/// The zone's number.
fn id_of(zone: Address) -> u64 {
    zone.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// X4 makes and takes away such zones by itself.
fn is_temporary(zone: Address) -> bool {
    let Some(defaults) = image::address(ZONE_DEFAULTS).as_c_fn::<extern "C" fn(Address) -> Address>() else {
        return false;
    };
    let known = defaults(zone.offset(MACRO).load_plain::<Address>());
    !known.is_null() && known.offset(TEMPORARY).load_plain::<u8>() != 0
}

/// X4's own, behind the first door: `zone` is held.
fn x4_holds(zone: Address, second: u8) {
    if let Some(hold) = DOORS.x4::<Hold>(0) {
        hold(zone, second);
    }
}

/// X4's own, behind the second one: `zone` is let go.
fn x4_lets_go(zone: Address) {
    if let Some(let_go) = DOORS.x4::<LetGo>(1) {
        let_go(zone);
    }
}

/// `zone` is held or let go by the call that returns to `back`; true: X4's list does not hear of it. The calls above are
/// looked at only where a record of a way or the map can be among them: flights hold zones hundreds of times a step.
#[inline(always)]
fn is_kept_here(zone: Address, back: Address, is_hold: bool) -> bool {
    let mut frames = [0u32; FRAMES];
    frames[0] = image::rva900_of(back) as u32;
    let is_record = whose::is_record(frames[0]);
    let count = if is_record { stack::capture_rvas(0, &mut frames) } else { 1 };
    let frames = frames.get(..count).unwrap_or(&[]);
    let (id, tick) = (id_of(zone), gate::tick());
    // The mission that is active in a save is so on every PC while it loads: its way is this PC's own from then on.
    let is_playing = is_playing();
    let is_course = is_playing && is_record && whose::is_course();
    let is_own = is_course
        || (is_record && (whose::is_own(frames) || (is_playing && whose::is_ui(frames))))
        || (is_playing && whose::is_shown());
    if !is_own && !is_playing {
        return false;
    }
    let is_cure = switch() == 1;
    let is_kept = if is_own {
        OWNS.fetch_add(1, Relaxed);
        let is_here = is_cure && if is_hold { OWN.add(id) } else { OWN.take(id) };
        if is_cure && !is_here && !is_hold {
            STRAYS.fetch_add(1, Relaxed);
        }
        is_here || (is_cure && !is_hold && OWN.is_from_save(is_course))
    } else if !is_hold && is_cure && asked::count(id) < 1 && OWN.take(id) {
        // Held between two steps and let go in one, as when its zone goes: X4's list never heard of it, and no other PC
        // does it.
        OWNS.fetch_add(1, Relaxed);
        true
    } else {
        told_by_all(id, tick, is_record, is_hold);
        false
    };
    if !is_kept {
        asked::note(id, frames, Doing { is_hold, is_own });
    }
    is_kept
}

/// The simulation holds zone `id` or lets it go, on every PC.
fn told_by_all(id: u64, tick: u64, is_record: bool, is_hold: bool) {
    let (count, sum) = match (is_record, is_hold) {
        (false, _) => (&WAYS, &WAYS_SUM),
        (true, true) => (&HELD, &SUM),
        (true, false) => (&GONE, &SUM),
    };
    count.fetch_add(1, Relaxed);
    sum.fetch_add(mixed(id, tick, u64::from(is_hold)), Relaxed);
}

/// Code of ours calls, not X4's: a zone that another PC told of, or the cells of one who joins. It writes X4's list as that
/// PC has it.
fn is_ours_calling(back: Address) -> bool {
    !image::contains(back.as_c())
}

/// X4's list is to hear that a zone is held.
extern "C" fn hold(zone: Address, second: u8, back: Address) {
    if second != 0 || is_ours_calling(back) || !is_kept_here(zone, back, true) {
        x4_holds(zone, second);
    }
}

/// X4's list is to hear that a zone was let go.
extern "C" fn let_go(zone: Address, back: Address) {
    if is_ours_calling(back) || !is_kept_here(zone, back, false) {
        x4_lets_go(zone);
    }
}

x4::return_address_hook!(x4zh_hold, hold, 2);
x4::return_address_hook!(x4zh_let_go, let_go, 1);

/// FindZoneAt and its like answered with `zone`, for the simulation: X4's list has the time.
pub(super) fn touched(zone: Address, back: Address) {
    if TAKEN.load(Relaxed) && !zone.is_null() && is_playing() {
        asked::touch(id_of(zone), image::rva900_of(back) as u32, whose::is_shown());
    }
}

/// An event for a zone: its own is the question whether it may go.
extern "C" fn told(zone: Address, whose: Address, event: Address, more: Address) -> usize {
    if whose == zone && is_playing() && is_temporary(zone) {
        asked::look(zone, || {
            let is_shown = OWN.has(id_of(zone));
            WENT.fetch_add(is_shown.into(), Relaxed);
            is_shown
        });
    }
    image::address(TOLD.1).as_c_fn::<Told>().map_or(0, |x4s| x4s(zone, whose, event, more))
}

/// The two doors.
fn doors() -> [Door; 2] {
    [
        Door {
            at: zone::proposed::function::REFERENCE_ADD.rva,
            head: HEADS[0],
            ours: Code::of::<unsafe extern "C" fn()>(x4zh_hold),
        },
        Door {
            at: zone::proposed::function::REFERENCE_RELEASE.rva,
            head: HEADS[1],
            ours: Code::of::<unsafe extern "C" fn()>(x4zh_let_go),
        },
    ]
}

/// The place in a zone's table where X4's `TOLD` stands.
fn entry() -> Address {
    image::address(zone::global::VTABLE.rva).offset(TOLD.0 * 8)
}

/// Ours for it.
fn ours() -> Address {
    Code::of::<Told>(told).address()
}

/// Before the load: the three are ours; None: they are, or they are not wanted; else why not.
pub(super) fn take() -> Option<&'static CStr> {
    if switch() == 0 {
        return None;
    }
    if TAKEN.load(Relaxed) {
        forget_counts(); // another session in the same X4: what this PC holds of the old one, it still lets go
        return None;
    }
    if !whose::is_known() {
        return Some(c"hold_calls");
    }
    OWN.empty(|_| {});
    forget_counts();
    if !DOORS.take(&zone::proposed::function::REFERENCE_ADD, doors) {
        return Some(c"hold_doors");
    }
    if !x4::patch::swap_entry(entry(), image::address(TOLD.1), ours()) {
        DOORS.give_back(doors);
        return Some(c"hold_entry");
    }
    TAKEN.store(true, Relaxed);
    None
}

/// They still are.
pub(super) fn is_ours() -> bool {
    !TAKEN.load(Relaxed) || (DOORS.state() == 1 && entry().load_plain::<Address>() == ours())
}

/// At the stop: X4's own again, and X4's list has what this PC still holds. False: a place had something else in it.
pub(super) fn restore() -> bool {
    if !TAKEN.load(Relaxed) {
        return true;
    }
    let is_back = x4::patch::swap_entry(entry(), ours(), image::address(TOLD.1));
    let ok = DOORS.give_back(doors) && is_back;
    if ok {
        TAKEN.store(false, Relaxed);
        OWN.empty(|id| {
            // X4 reads nothing of the zone but its number, which it finds as in a zone.
            let stands_in = [0, id];
            x4_holds(Address::new(stands_in.as_ptr() as usize), 0);
        });
    }
    ok
}

/// Another session.
fn forget_counts() {
    asked::forget();
    [&OWNS, &STRAYS, &WENT, &HELD, &GONE, &SUM, &WAYS, &WAYS_SUM]
        .into_iter()
        .for_each(|count| count.store(0, Relaxed));
}

/// The end of the row TEMPZONE_LOCAL.
pub(super) fn fields(row: &mut Row<'_>) {
    if !TAKEN.load(Relaxed) {
        return;
    }
    row.u64("zh_own", OWNS.load(Relaxed));
    OWN.fields(row);
    row.u64("zh_own_strays", STRAYS.load(Relaxed)).u64("zh_own_went", WENT.load(Relaxed));
    row.u64("zh_held", HELD.load(Relaxed)).u64("zh_let_go", GONE.load(Relaxed));
    row.hex_u64("zh_sum", SUM.load(Relaxed));
    row.u64("zh_way", WAYS.load(Relaxed)).hex_u64("zh_way_sum", WAYS_SUM.load(Relaxed));
    asked::fields(row);
}
