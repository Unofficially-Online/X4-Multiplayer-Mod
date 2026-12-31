//! A call, or a question, of a script that runs on one PC alone (`perf::sector_owner::questions`): its picture starts on
//! every PC in one step, as that of any other script does. That PC has made its notification by then, because the script
//! needs the number at once. Until that step no monitor hears of it, and it is in no table.
use x4::data::notification_manager;
use x4::{Address, Cell, image};

use super::c_api;
use super::notes_latch;
use super::pictures_apply;
use super::pictures_find::shown_here;
use super::state::STATE;

/// Notifications that wait for their step, at most.
const HELD: usize = 16;
/// Where the notification manager keeps who tells the UI,
const TELLER: usize = 0x30;
/// and where in the table of that one's functions "here is a notification" stands.
const TELLS: usize = 0x2e8;

/// (Who tells the UI, a notification's ID): the monitor's script hears of it.
type TellFn = extern "C" fn(Address, i32);

/// The IDs of those that wait; 0: a free place.
static WAITING: Cell<[i32; HELD]> = Cell::new([0; HELD]);

/// Whose a picture is: the same on every PC.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Whose {
    /// The slot whose monitor it takes in the simulation, 0: everybody's.
    pub(crate) owner: u32,
    /// The slot that sees it, 0: everybody.
    pub(crate) show: u32,
    /// The slot in whose scope the script ran, 0: none.
    pub(crate) scope: u32,
    /// The caller's name on every PC; None: a script that every PC runs made it, and the caller says it.
    pub(crate) caller: Option<u64>,
}

/// The notification `id` waits: no monitor hears of it. False: too many wait.
pub(crate) fn hold(id: i32) -> bool {
    let free = (0..HELD).find(|&at| WAITING.at(at) == 0).filter(|_| id != 0);
    free.into_iter().for_each(|at| WAITING.set_at(at, id));
    free.is_some()
}

/// The notification `id` waits.
pub(super) fn is_held(id: i32) -> bool {
    id != 0 && (0..HELD).any(|at| WAITING.at(at) == id)
}

/// The notification `id` does not wait any longer.
pub(crate) fn let_go(id: i32) {
    (0..HELD).filter(|&at| WAITING.at(at) == id).for_each(|at| WAITING.set_at(at, 0));
}

/// Another session: nothing waits.
pub(crate) fn forget() {
    WAITING.set([0; HELD]);
}

/// This module acts here, so there is something to tell.
pub(crate) fn is_live() -> bool {
    super::pictures_find::live()
}

/// Every PC but the one whose script it is, in the step in which the picture starts: X4's action `node`, made of what was
/// told, makes the notification. Its ID, 0: none.
pub(crate) fn make(node: Address, frame: Address) -> i32 {
    let made = notes_latch::made_by(node, Address::NULL, frame).0;
    if made.is_null() { 0 } else { id_of(made) }
}

/// The ID of the notification `note`.
pub(crate) fn id_of(note: Address) -> i32 {
    note.offset(x4::data::notification::ID).load_plain::<i32>()
}

/// Every PC in the same step: the picture of the notification `id` starts. False: X4 has the notification no more.
pub(crate) fn begin(id: i32, whose: &Whose) -> bool {
    let has_waited = is_held(id);
    let_go(id);
    let note = if id == 0 { Address::NULL } else { c_api::find(id) };
    if note.is_null() {
        return false;
    }
    pictures_apply::begin(note, whose);
    if has_waited && shown_here(whose.show) {
        tell_ui(id);
    }
    true
}

/// The monitor's script hears of the notification `id` as from X4's action.
fn tell_ui(id: i32) {
    let Some(notes) = notes() else { return };
    let teller = notes.offset(TELLER).load_plain::<Address>();
    let teller = if teller.is_null() { teller } else { teller.load_plain::<Address>() };
    if !teller.is_null() {
        let tells = teller.load_plain::<Address>().offset(TELLS).load_plain::<Address>();
        tells.as_c_fn::<TellFn>().into_iter().for_each(|tells| tells(teller, id));
    }
}

/// Every PC in the same step: the notification `id` goes, with its picture, if X4 has it still.
pub(crate) fn end(id: i32) {
    let_go(id);
    if id != 0
        && !c_api::find(id).is_null()
        && let Some(notes) = notes()
    {
        c_api::remove(notes, id);
    }
}

/// X4's notification manager.
fn notes() -> Option<Address> {
    image::address_in(STATE.base.get(), notification_manager::global::INSTANCE.rva)
        .read::<Address>()
        .filter(|notes| !notes.is_null())
}

/// Those that wait.
#[cfg(test)]
mod tests {
    use super::{HELD, forget, hold, is_held, let_go};

    /// Each has its own place until it is let go, and too many are refused.
    #[test]
    fn a_notification_waits_until_its_step() {
        forget();
        assert!(!hold(0) && !is_held(0));
        for id in 1..=HELD as i32 {
            assert!(hold(id) && is_held(id));
        }
        assert!(!hold(99), "no place");
        let_go(3);
        assert!(!is_held(3) && is_held(4) && hold(99) && is_held(99));
        forget();
        assert!(!is_held(4) && !is_held(99));
    }
}
