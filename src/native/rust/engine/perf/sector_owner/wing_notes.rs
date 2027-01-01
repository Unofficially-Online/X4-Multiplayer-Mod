//! Notes that a ship's script writes at somebody else, in another world: its ship is in a sector one PC works out, and
//! who gets the note is outside, or the other way round. X4 keeps such notes with the person, and every PC has its own.
//!
//! The distance a wing flies at is one (`$squad_formationdist`, at the leader's pilot). A follower whose escort order ends
//! takes it away there, wherever it is itself, and the next one of the wing to begin writes its own. With a follower in a
//! sector of its own, two or more sectors away, that happened on its owner's PC alone (MEASURED in the two saves of
//! q65-first: 759 m on one PC and 737 m on the other, for a wing in a sector every PC works out, whose leader and
//! wingman flew apart from then on).
//! It is a matter of those who fly together. So nobody writes it, or takes it away, over a border; and a script outside
//! that asks for the one of a leader in an owned sector finds none (`asked`), and flies at its own distance.
//!
//! The groups of a leader are two more: `$escortgroup`, who flies with it, and `$fleet`, all of its fleet. A script joins
//! and leaves them by the note's name. That, too, happened on one PC alone (MEASURED in the same two saves: a fleet of 72
//! on one PC and 65 on the other, whose seven were in a sector of their own), and what is in the group of a leader in an
//! owned sector its owner alone knows, while escorts outside looked there (MEASURED in m65q-host). So a script gets no
//! such group over a border, whichever side it runs on, and makes none there: X4 looks for the group before a ship joins,
//! makes one where it finds none, and lets the ship join only when that could be written. Who is in a group stays in it
//! until a script on its leader's side takes it out. A group goes with its leader (`groups`).
//!
//! AN END WE MAKE IS NO END OF AN ESCORT. When a sector changes hands, or a ship crosses, every PC ends the scripts of the
//! pilots and begins them anew with the same orders (`pilot::stop`). X4's script of an escort takes the ship out of its leader's
//! groups when it is ended, and the distance away. At a hand-over the leader's notes are made anew first when he is told in an
//! earlier record than his escort, and it is the escort's end that says then who is in his group (READING): on the owner's PC it
//! does not come through any more behind the last record, on the others it is the end of what that ship was about when the sector
//! got its owner. MEASURED (six games of kits 0519 and 0520 on one save, with the groups of that save): of 566 leaders in sectors that
//! were looked at behind their hand-over, 53 had an escort whose scripts ended in a later record, and 26 of these were otherwise
//! in what is ordered and kept in mind there, a round of some 70 steps each time. Of the 513 others none was. So a script we end
//! gets no such note from anybody, on every PC: the escort stays in its leader's groups, where it is when it begins anew, as in
//! X4 itself, where nothing ends. `sown_wn_stays` counts these questions, each PC its own: the scripts it ends are its own.
//!
//! WHOSE WING DOCKS FIRST is a note, too: `$blockingdockapproach`, at the officer of the ship they dock at. The leader of a wing
//! writes itself there, all others wait, and when it is through a signal goes out: the first leader who hears it writes itself in.
//! One of them can be in another sector. MEASURED (row 501, count95u-new-w, kit 0595u, both logs and three pairs of saves): the
//! carrier ae6b1 lay in 711, everybody's since 36,836. In the saves of 38,856 the turn was dd1a9's on both PCs, in those of 42,799
//! it was dd22a's on PC 2, beside the carrier, and dd3aa's on PC 1: of that fleet, too, but in 625, a sector of PC 1's. Its script
//! heard the signal on that PC alone and took the turn there. Wings beside the carrier waited on one PC and flew on the other, and
//! in 41,864 one of them began `move.generic` on PC 2 alone, with a number all PCs share.
//! So nobody takes that turn, or gives it back, over a border, and a script outside that asks whose it is at a ship in an owned
//! sector finds nobody's (`asked`). A leader from another sector flies there all the same, and takes its turn when it has come.
//! `sown_wn_turns` counts such writes, each PC's own; above 0 this was needed and stands.
//! IT IS A TURN ONLY WHILE ITS HOLDER AND THE SHIP ARE IN ONE WORLD. The ship can go through a gate while the holder is on its way, or
//! the holder can leave. X4's script takes the name away then, behind a look whether it stands there still, and neither gets
//! over the border; the other wings would wait until the holder has docked or fallen. So beside the ship, on either side of a
//! border, the turn of somebody in another world is nobody's, and the next wing takes it (READING). Outside all PCs hear that alike:
//! the officer's notes are, and in whose sector the holder is. Whether a holder in an owned sector still lives, which its owner
//! knows some steps before the others, is no longer asked there either. `sown_wn_turns_void`: how often, each PC's own.
//! `X4MP_DOCK_TURNS=0`: all of the turn as X4 does it, for the red twin of a test; the same on every PC.
//!
//! A build ship's answer to a site is written over no border either (`builders`). What other notes are is only counted, in tests that
//! log what is asked for.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::value;
use x4::{Address, Row, gate, net, registry};

use super::commands::{self, Fate, fate, lies};
use super::events::count;
use super::firsts::Firsts;
use super::groups::GROUP;
use super::wanted::x4s;
use super::{Decides, asked, asks, boards, builders, decides, learned, local, shared_tables, wrote};
use crate::determinism::scripts::md::script_rng;

/// X4 writes a note: who gets it, its name, what is in it (X4's 'none': the note goes). Whether it could.
pub(super) type WriteFn = extern "C" fn(Address, Address, Address) -> usize;
/// See `WriteFn`. All of a script's `set_value` and `remove_value` come through the one call where `trade::sites` stands.
pub(super) const WRITE: u32 = 0xcc_b200;

/// The distance a wing flies at.
pub(super) const DISTANCE: &[u8] = b"$squad_formationdist";

/// The groups of a leader: who escorts it, and its whole fleet.
pub(super) const GROUPS: [&[u8]; 2] = [b"$escortgroup", b"$fleet"];

/// Whose wing docks first at a ship: a note at its officer.
pub(super) const TURN: &[u8] = boards::TURNS[1];
/// 0: that note is X4's own.
const SWITCH: &CStr = c"X4MP_DOCK_TURNS";

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// Notes of a turn to dock that nobody wrote or took away.
static TURNS: AtomicU64 = AtomicU64::new(0);
/// Times such a turn was nobody's, for its holder was in another world than the ship.
static TURNS_VOID: AtomicU64 = AtomicU64::new(0);
/// Notes of the distance that nobody wrote or took away,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// and those of a group.
static GROUPS_LEFT: AtomicU64 = AtomicU64::new(0);
/// Groups of a leader outside that a ship in this PC's sectors asked for and did not get.
static GROUPS_IN: AtomicU64 = AtomicU64::new(0);
/// Such notes a script asked for that we ended, and did not get.
static STAYS: AtomicU64 = AtomicU64::new(0);
/// Notes over a border, those too: the hash of the name, how often, when first and by which script.
static OVER: Firsts<32> = Firsts::new();

/// Another session begins.
pub(super) fn forget() {
    OVER.forget();
    let mut text = [0u8; 4];
    IS_ON.store(net::environment_variable(SWITCH, &mut text) == 0 || text[0] != b'0', Relaxed);
}

/// The number a note with this name has in the row, FNV-1 of its letters.
pub(super) fn number(name: &[u8]) -> u32 {
    name.iter().fold(0x811c_9dc5, |number: u32, &letter| number.wrapping_mul(0x100_0193) ^ u32::from(letter))
}

/// `asked`, X4's own words for what a script asks for or writes, is the note of a leader's group.
pub(super) fn is_group(asked: Address) -> bool {
    GROUPS.iter().any(|own| asked::is_note(asked, own))
}

/// `asked`, X4's own words, is the note of whose wing docks first.
pub(super) fn is_turn(asked: Address) -> bool {
    asked::is_note(asked, TURN) && IS_ON.load(Relaxed)
}

/// Who has the turn at a ship in the world `ship` has it while it is in that world itself. `holder`: its own; None: it is gone, and X4
/// sees that.
pub(super) fn holds(ship: Decides, holder: Option<Decides>) -> bool {
    holder.is_none_or(|own| own == ship)
}

/// A script asks the officer at `object` for `asked`: it is whose wing docks first at its ship, and that one is in another world.
pub(super) fn is_turn_void(object: usize, asked: Address) -> bool {
    if object == 0 || !is_turn(asked) {
        return false;
    }
    let held = boards::held(Address::new(object), TURN);
    if held.is_null() {
        return false;
    }
    let world = |at: usize| decides(local::sector_key(at));
    let holder = registry::find(learned::object_in(held)).map(Address::of).map(|at| world(at.value()));
    let is_void = !holds(world(object), holder);
    if is_void {
        count(&TURNS_VOID);
    }
    is_void
}

/// The thing at `object` is in another world than the script that runs now.
fn is_across(object: usize) -> bool {
    let runs = commands::runs();
    fate(runs, lies(runs, local::sector_key(object))) != Fate::X4s
}

/// A script in an owned sector asks the thing at `object` for `asked`: it is the group of a leader in another world.
pub(super) fn is_group_across(object: usize, asked: Address) -> bool {
    let is_left = is_group(asked) && is_across(object);
    if is_left {
        count(&GROUPS_IN);
    }
    is_left
}

/// A script asks somebody for `asked`, X4's own words for it, and gets nothing: we end it (`ends`), and it would take its ship out
/// of its leader's groups, or the distance of the wing away.
pub(super) fn stays(ends: bool, asked: Address) -> bool {
    let is_kept = ends && (is_group(asked) || asked::is_note(asked, DISTANCE));
    if is_kept {
        count(&STAYS);
    }
    is_kept
}

/// The runtime ID in `who`, X4's value of who gets a note.
fn runtime_of(who: Address) -> u64 {
    who.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>()
}

/// `who`, X4's value of who gets a note, is in another world than the script that runs now.
fn is_over(who: Address) -> bool {
    registry::find(runtime_of(who)).map(Address::of).is_some_and(|at| is_across(at.value()))
}

/// X4's answer when nobody writes the note: that it could. For a group (`what`) that it could not: this note alone would
/// have held the new group, and X4 lets a ship join it only after a yes.
pub(super) fn answer(what: Address) -> usize {
    usize::from(what.load_plain::<u32>() != GROUP)
}

/// A script writes the note `name` at `who`, or takes it away.
pub(super) extern "C" fn on_write(who: Address, name: Address, what: Address) -> usize {
    let is_ours = super::requested()
        && gate::on_frame_thread()
        && gate::boot_phase() == 3
        && who.load_plain::<u32>() == value::TYPE_COMPONENT;
    let is_distance = is_ours && asked::is_note(name, DISTANCE);
    let is_group = is_ours && is_group(name);
    let is_turn = is_ours && is_turn(name);
    if (is_distance || is_group || is_turn || is_ours && asks::wanted()) && is_over(who) {
        if let Some(name) = asked::note(name) {
            OVER.add(number(name.bytes()), gate::tick(), script_rng::running_name);
        }
        if is_distance || is_group || is_turn {
            count(match (is_group, is_turn) {
                (true, _) => &GROUPS_LEFT,
                (_, true) => &TURNS,
                _ => &LEFT,
            });
            return answer(what);
        }
    }
    if is_ours && builders::answers(runtime_of(who), name, what, || is_over(who)) {
        return answer(what);
    }
    if is_ours && learned::is_told(who, name, what) {
        return answer(what);
    }
    shared_tables::notes_place(who, name, what);
    wrote::wrote([who, name, what]);
    x4s::<WriteFn>(WRITE)(who, name, what)
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wn_left", LEFT.load(Relaxed));
    row.u64("sown_wn_groups", GROUPS_LEFT.load(Relaxed));
    row.u64("sown_wn_groups_in", GROUPS_IN.load(Relaxed));
    OVER.show(row, ["sown_wn_n", "sown_wn"]);
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_wn_turns", TURNS.load(Relaxed));
    row.u64("sown_wn_turns_void", TURNS_VOID.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_wn_stays", STAYS.load(Relaxed));
}
