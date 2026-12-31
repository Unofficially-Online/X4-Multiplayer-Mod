//! The menu behind an answer. When its player says so, a ship that has asked them something opens the map or the page of a ship
//! for them (X4's script player.interaction, the only ship script that opens one).
//! READING: in an owned sector that script runs on the owner's PC alone. There X4 marks its manager of talks, so that the talk
//! waits for the menu, and on the other PCs the talk was over: one manager of talks went on otherwise than the others, and a
//! player who has the ship in another PC's sector saw no menu.
//!
//! So the owner tells the menu, beside the talk (`talks`) and the picture (`questions`). The talk ends on every PC as one without
//! a menu does, and in the step of the record the menu opens as any other one, on its player's PC. When another talk
//! of theirs goes on then it ends on every PC, as X4 does it for a menu; when that is somebody else's there is no menu
//! (md_presentation has the same rule for a mission's).
//!
//! `sown_qm_done`, `_busy` and `_sum` are the same on every PC, and `_done` above 0 says that this stands. `sown_qm_told`, `_left`
//! and `_dropped` are each PC's own; `_dropped`, a menu that had no room or no name for what it shows, has the goal 0.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::script_node;
use x4::{Address, Row, gate, guard, lockstep};

use super::commands::{Runs, runs};
use super::events::count;
use super::player_news::{release, with_given};
use super::values::{Fresh, Maker, Reader};
use super::{leave, news, values};
use crate::presentation::ui::menus::md_presentation;

/// The first word of such news, where that for a script has its `news::Ear`.
pub(super) const CODE: u32 = 18;
/// In X4's action: the menu's name,
const NAME: usize = 0x28;
/// and what the menu is given.
const GIVEN: [usize; 2] = [0x48, 0x58];
/// Words of X4's action, past the last of `GIVEN`.
const ACTION: usize = 0x68 / size_of::<u64>() + 1;
/// Letters of a menu's name, at most.
const LETTERS: usize = 60;
/// The random word's domain of `SUM`, "X4LMENUS".
const DOMAIN: u64 = 0x5834_4c4d_454e_5553;

/// Menus this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// those of a script that only ends here, whose owner tells them,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// and those that could not be told, and did not open.
static DROPPED: AtomicU64 = AtomicU64::new(0);
/// Menus that opened,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and those that did not beside another player's talk: the same on every PC.
static BUSY: AtomicU64 = AtomicU64::new(0);
/// Made of both: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &LEFT, &DROPPED, &DONE, &BUSY, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// A script comes to X4's action `node` in `frame`, which opens a menu for the player in the slot that `whose` gives. True: not
/// here and now.
pub(crate) fn opens(node: Address, frame: usize, whose: impl Fn() -> u32) -> bool {
    // Without sharing nothing of the node is read.
    let is_one = || {
        let kind = node.offset(script_node::proposed::TYPE).load_plain::<u32>();
        kind == script_node::proposed::TYPE_CONVERSATION_MENU
    };
    if !super::requested() || !is_one() {
        return false;
    }
    match runs() {
        Runs::Everyone => return false,
        Runs::Elsewhere => count(&LEFT),
        Runs::Here => {
            let is_sent = news::send(|out| {
                out.word(CODE);
                out.word(whose());
                out.letters(values::first_letters(node.offset(NAME), LETTERS).bytes());
                GIVEN.into_iter().for_each(|at| with_given(node.offset(at), frame, |given| out.value(given)));
            });
            count(if is_sent { &TOLD } else { &DROPPED });
        }
    }
    true
}

/// Every PC: the menu that `from` tells opens for its player. None: it is not whole.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (slot, name) = (from.word()?, from.letters()?);
    let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), slot.into(), values::hash(name), 0, 0);
    SUM.store(sum, Relaxed);
    let mut action = [0u128; ACTION.div_ceil(2)]; // its kind is 0: a menu of its own, not one a talk waits for
    let at = Address::new(action.as_mut_ptr().expose_provenance());
    let maker = Maker::of_x4(leave::runtime_of);
    let open = || {
        GIVEN.into_iter().try_for_each(|place| maker.value(&mut from, at.offset(place)))?;
        at.offset(NAME).store_plain::<[u64; 4]>(values::string(name));
        let mut frame = Fresh::new(); // nothing in it is worked out in a frame
        Some(if md_presentation::open_told(slot, at, frame.at()) { &DONE } else { &BUSY })
    };
    guard::finally(open, || GIVEN.into_iter().for_each(|place| release(at.offset(place))))
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_qm_told", &TOLD),
        ("sown_qm_left", &LEFT),
        ("sown_qm_dropped", &DROPPED),
        ("sown_qm_done", &DONE),
        ("sown_qm_busy", &BUSY),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_qm_sum", SUM.load(Relaxed));
}
