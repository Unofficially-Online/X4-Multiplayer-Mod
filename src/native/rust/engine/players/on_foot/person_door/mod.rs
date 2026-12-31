//! NO PAGE OF ONE PLAYER'S PUTS A PERSON ALL PCS SHARE ON A PLACE, OR ANYBODY INTO A ROOM ALL PCS SHARE (row 254).
//! X4 has one function that puts a person on a place and
//! links them to it (0x6c65c0). READING: nine callers, the actions of scripts, those who walk, and two functions of the menus. The
//! guard (`presentation/ui/replay/ui_guard`) stands at X4's functions for menus, by their names. A mod's page reached this one
//! past all of them. MEASURED in a players' game of 0.29.6: one pair of shared numbers was taken on that PC alone, from the page's
//! own code, and the two games were out of step from there on.
//!
//! So a door stands at the function itself. While a page's own code runs in a session, which it does on its player's PC alone, a
//! person whose number all PCs share is not put, and nobody is put into a room or a ship all PCs share: the place would be taken
//! on that PC alone. X4's answer is that it did not work. X4's own menus lose nothing: their pictures of persons and ships are off in
//! a session (`native_gate_ui_replay_core.lua`, the previews). Everybody else goes through:
//! - a step, and what all PCs carry out together;
//! - a page's own person in a room of its own. What X4 makes to link the two gets its numbers from this PC's own lists then
//!   (`runtime_ids`' scope): which list a new number is of goes by X4's calling places, not by whose person it is, and by a way
//!   nobody knows it would have been the shared one, the same fault once more;
//! - a view: a camera's or a call's own pass, outside the menus' move. A shared person put there would be a fault, too, but none
//!   was ever seen: it is counted.
//!
//! Which is which is asked in that order, the page first. On the PC of players 2 to 8 X4's whole move of the menus runs with the
//! presentation scope open (`players/slots/pilot_present`), so there the open scope says nothing about who asks. MEASURED: with the
//! view asked first, a call made by hand on player 2's PC with that scope open went through, and the games were out of step.
//!
//! NOBODY WHO IS DEAD IS PUT ANYWHERE, whoever asks, a step too (row 187). X4 puts a dead person like a living one (READING), and then
//! the list of all who are in the ship or station names somebody whose memory is given back later. MEASURED (r187m-aboard-2, both
//! PCs): a script put a dead person into a room of a station in 770, and X4 fell in 892 when another counted its people. What
//! lets a script do that is ours to end (`perf/sector_owner/script_ends`); this is the net behind it: `pd_dead` counts, `pd_dead_at`
//! is the step of the last one's. Goal 0: above it a way is left, but X4 lives.
//!
//! Which function the page called is not known: what called the door is told by module and place (`pd_by`), for the first one refused.
//!
//! In the `BACKGROUND` row, EACH PC'S OWN: `pd_on` 1 it stands, 2 it could not be taken; `pd_refused`; `pd_own`, persons of this PC
//! alone put by a page or a view; `pd_bare`, those a page put while another thread had the scope (goal 0); `pd_view`, shared ones
//! put by a view (goal 0).
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Relaxed, SeqCst},
};

use x4::data::{component, npc};
use x4::facts::{Site, SiteKind};
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, Cell, Row, gate, os, registry, stack};

use crate::determinism::attention::view_points::c_api as view;
use crate::determinism::creation::runtime_ids::{
    state as rid_state,
    types::{BLOCK_SHIFT, LOCAL_UI_BLOCK, LOCAL_VIEW_BLOCK, SLOT_MASK},
};
use crate::players::slots::cover_slots;

/// The person, the place, three flags, where on the place, how. X4's answer is in the lowest byte: whether it did.
type PutFn = extern "C" fn(usize, usize, usize, usize, usize, usize, usize) -> usize;

/// X4's first instructions there.
const HEAD: &[u8] = &[0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x08]; // mov rax, rsp; mov [rax + 8], rbx
/// Where that is: the page with our way lies near it. `Doors` looks at the head before it takes it.
static PLACE: Site = Site::new(npc::proposed::function::SETUP_ENTITY.rva, HEAD, None, 0, SiteKind::Entry, 0);
/// Callers of the first one refused that are kept: ours, and those above it.
const CALLERS: usize = 6;

/// The door.
static DOOR: Doors<1> = Doors::untaken();
/// See the head of the file.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static OWN: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static BARE: AtomicU64 = AtomicU64::new(0);
/// See the head of the file.
static VIEW: AtomicU64 = AtomicU64::new(0);
/// The dead somebody was to put on a place,
static DEAD: AtomicU64 = AtomicU64::new(0);
/// and the step of the last one.
static DEAD_AT: AtomicU64 = AtomicU64::new(0);
/// What called the first one refused, the nearest first.
static BY: Cell<[usize; CALLERS]> = Cell::new([0; CALLERS]);

/// Who asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asker {
    /// A step, or what all PCs carry out together.
    All,
    /// This PC's own cameras and calls, outside the menus' move and the keys.
    View,
    /// A page's own code, on this PC alone: X4 moves its menus, or a key of this PC's goes to them.
    Page,
}

/// Who asks in a phase of this PC alone. `is_menu`: X4 moves its menus now, or a key goes to them; `is_view`: the presentation
/// scope is open, or a picture is drawn. On the PC of players 2 to 8 the menus' move has that scope open, too, so it counts first.
const fn asker_of(is_menu: bool, is_view: bool) -> Asker {
    if is_view && !is_menu { Asker::View } else { Asker::Page }
}

/// What becomes of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// X4 puts them.
    Through,
    /// X4 does, and it is counted: a person of this PC alone, by a page, with this PC's own numbers for the link,
    Own,
    /// or by a view, whose numbers are its own already,
    OwnSeen,
    /// or a shared one, by a view.
    Seen,
    /// Nobody is put.
    Refused,
}

/// See `Way`: who asks, and whether all PCs have the person, and the room or ship they are to be put into.
const fn way(asker: Asker, person: bool, room: bool) -> Way {
    match (asker, person, room) {
        (Asker::All, ..) => Way::Through,
        (Asker::Page, false, false) => Way::Own,
        (Asker::View, false, _) => Way::OwnSeen,
        (Asker::View, true, _) => Way::Seen,
        (Asker::Page, ..) => Way::Refused,
    }
}

/// Who asks now, on the thread that asks.
fn asker() -> Asker {
    if !cover_slots::is_own_phase() {
        return Asker::All;
    }
    asker_of(
        view::ui_move_depth() > 0 || view::dispatch_depth() > 0,
        view::presentation_open() != 0 || view::render_in_slot() != 0,
    )
}

/// All PCs have the component `of`, as its runtime ID says; nothing is nobody's.
fn has_all(of: Address) -> bool {
    of.value() != 0 && of.offset(component::RUNTIME_ID.offset).read::<u64>().is_some_and(is_shared)
}

/// All PCs have what has the runtime ID `runtime`: it is of none of the lists a PC has for its menus and its views. One
/// without a number is nobody's yet.
const fn is_shared(runtime: u64) -> bool {
    match (runtime as u32 & SLOT_MASK).checked_sub(1) {
        Some(at) => !matches!(at >> BLOCK_SHIFT, LOCAL_UI_BLOCK | LOCAL_VIEW_BLOCK),
        None => false,
    }
}

/// Does `work` with `scope`, the thread whose new numbers are this PC's own, set to this thread, `me`; it is given back behind it.
/// Whether it stood: another thread's is left alone, and `work` is done without.
fn in_scope<R>(scope: &AtomicU32, me: u32, work: impl FnOnce() -> R) -> (R, bool) {
    let before = scope.compare_exchange(0, me, SeqCst, SeqCst);
    let done = work();
    if before.is_ok() {
        // Whoever took it in between, as a map's own move does, has put back what it found: `me`.
        let _ = scope.compare_exchange(me, 0, SeqCst, SeqCst);
    }
    (done, before.map_or_else(|held| held == me, |_| true))
}

/// Where, and what stands there.
fn door() -> [Door; 1] {
    [Door { at: PLACE.rva, head: HEAD, ours: Code::of::<PutFn>(on_put) }]
}

/// Somebody is to be put on a place, on any thread.
extern "C" fn on_put(
    person: usize,
    place: usize,
    a: usize,
    b: usize,
    c: usize,
    at: usize,
    how: usize,
) -> usize {
    if person != 0 && registry::is_dead(Address::new(person)) {
        DEAD.fetch_add(1, Relaxed);
        DEAD_AT.store(gate::tick(), Relaxed);
        return 0;
    }
    let x4 = || DOOR.x4::<PutFn>(0).map_or(0, |x4| x4(person, place, a, b, c, at, how));
    let asker = asker();
    if asker == Asker::All {
        return x4();
    }
    // The place is a room or a ship, and where in it.
    let room = Address::new(place).read::<usize>().unwrap_or(0);
    match way(asker, has_all(Address::new(person)), has_all(Address::new(room))) {
        Way::Through => x4(),
        Way::Own => {
            OWN.fetch_add(1, Relaxed);
            let (done, stood) = in_scope(&rid_state::STATE.scope_thread, os::thread_id(), x4);
            BARE.fetch_add(u64::from(!stood), Relaxed);
            done
        }
        Way::OwnSeen => {
            OWN.fetch_add(1, Relaxed);
            x4()
        }
        Way::Seen => {
            VIEW.fetch_add(1, Relaxed);
            x4()
        }
        Way::Refused => {
            if REFUSED.fetch_add(1, Relaxed) == 0 {
                note_callers();
            }
            0
        }
    }
}

/// Keeps what called the door.
fn note_callers() {
    let mut frames = [core::ptr::null_mut(); CALLERS];
    let found = stack::capture(1, &mut frames);
    let mut by = [0; CALLERS];
    by.iter_mut().zip(&frames[..found.min(CALLERS)]).for_each(|(to, own)| *to = own.addr());
    BY.set(by);
}

/// At the start of a step, on the frame thread: the door is ours, tried once a session (`pd_on`).
pub(crate) fn step_begin() {
    DOOR.take(&PLACE, door);
}

/// X4's function back, at the gate's stop; the counts begin anew with the next session.
pub(crate) fn restore() -> bool {
    [&REFUSED, &OWN, &BARE, &VIEW, &DEAD, &DEAD_AT].into_iter().for_each(|own| own.store(0, Relaxed));
    BY.set([0; CALLERS]);
    DOOR.give_back(door)
}

/// The part of the `BACKGROUND` row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("pd_on", DOOR.state());
    row.u64("pd_refused", REFUSED.load(Relaxed));
    row.u64("pd_own", OWN.load(Relaxed));
    row.u64("pd_bare", BARE.load(Relaxed));
    row.u64("pd_view", VIEW.load(Relaxed));
    row.u64("pd_dead", DEAD.load(Relaxed));
    row.u64("pd_dead_at", DEAD_AT.load(Relaxed));
    if REFUSED.load(Relaxed) != 0 {
        row.key("pd_by");
        BY.get().into_iter().filter(|&own| own != 0).for_each(|own| caller(row, Address::new(own)));
    }
}

/// One caller as `/module+place`; code that is in no module, as a page's compiled Lua, is `/?`.
fn caller(row: &mut Row<'_>, at: Address) {
    row.append_text("/");
    let mut name = [0; 32];
    let module = os::module_of(at);
    let length = module.map_or(0, |own| os::module_base_name(own, &mut name));
    let (Some(module), Some(name @ [_, ..])) = (module, name.get(..length)) else {
        row.append_text("?");
        return;
    };
    row.append_chars(name).append_text("+").append_hex_u64((at.value() - module.value()) as u64);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page puts nobody all PCs have, and nobody into what all PCs have; its own person into its own room it puts as before.
    #[test]
    fn a_page_puts_nobody_all_pcs_have() {
        for (person, room) in [(true, true), (true, false), (false, true)] {
            assert_eq!(way(Asker::Page, person, room), Way::Refused);
        }
        assert_eq!(way(Asker::Page, false, false), Way::Own);
    }

    /// Players 2 to 8: their menus move with the presentation scope open, player 1's with it shut, and a page is a page on both.
    #[test]
    fn a_page_is_one_on_every_players_pc() {
        assert_eq!([false, true].map(|scope_open| asker_of(true, scope_open)), [Asker::Page; 2]);
        assert_eq!(asker_of(false, true), Asker::View);
        assert_eq!(asker_of(false, false), Asker::Page, "nobody we know: the door shuts");
    }

    /// Steps and what all PCs carry out together are never asked, and a view is only counted.
    #[test]
    fn nothing_else_is_refused() {
        for room in [false, true] {
            assert_eq!([false, true].map(|person| way(Asker::All, person, room)), [Way::Through; 2]);
            assert_eq!([false, true].map(|person| way(Asker::View, person, room)), [Way::OwnSeen, Way::Seen]);
        }
    }

    /// While X4 puts a page's own person, new numbers are this PC's own, and never behind it.
    #[test]
    fn the_scope_stands_while_x4_works() {
        let scope = AtomicU32::new(0);
        assert_eq!(in_scope(&scope, 7, || scope.load(SeqCst)), (7, true));
        assert_eq!(scope.load(SeqCst), 0);
    }

    /// Who has the scope keeps it: this thread, from a call further out, or another one, and that is told.
    #[test]
    fn a_scope_that_stands_is_left_alone() {
        for (held, stood) in [(7, true), (8, false)] {
            let scope = AtomicU32::new(held);
            assert_eq!(in_scope(&scope, 7, || scope.load(SeqCst)), (held, stood));
            assert_eq!(scope.load(SeqCst), held);
        }
    }

    /// The first and the last number of a list all PCs share, and of the two a PC has for itself.
    #[test]
    fn a_number_says_whether_all_pcs_have_the_person() {
        let ends = |block: u32| [(block << BLOCK_SHIFT) + 1, (block + 1) << BLOCK_SHIFT];
        for block in [0, LOCAL_VIEW_BLOCK - 1] {
            assert_eq!(ends(block).map(|own| is_shared(own.into())), [true; 2]);
        }
        assert!(!is_shared((LOCAL_UI_BLOCK << BLOCK_SHIFT | 1).into()));
        assert_eq!(ends(LOCAL_VIEW_BLOCK).map(|own| is_shared(own.into())), [false; 2]);
        assert!(!is_shared(0), "nobody's yet");
    }

    /// X4's head is long enough for our jump and holds whole instructions.
    #[test]
    fn the_head_has_room_for_the_jump() {
        assert!((5..=16).contains(&HEAD.len()));
        assert_eq!(door()[0].head, HEAD);
    }
}
