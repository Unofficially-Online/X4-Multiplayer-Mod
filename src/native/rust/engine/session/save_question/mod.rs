//! A question on this PC's monitor has no say in a save of the session.
//!
//! X4's 'may I save?' (IsSavingPossible) answers 10 while the message this PC's monitor shows asks its player something,
//! and X4's Save asks the same again before it writes. Such a message is shown to one player alone: the question at a
//! furnace is only for the player who tows a wreck there (md/notifications.xml, RecyclableNearFurnace). So that PC refused
//! the autosave that every other PC made at the step, and a save touches the world that makes it.
//!
//! The word that says which message is shown is none while we ask and while X4 saves, as for SETA's conditions
//! (session/seta/conditions_read.rs), and comes back right behind it. The message stays on the monitor all the time.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::notification_manager;
use x4::{Address, Row, gate, image};

/// How often a message was held back since the start: once for the question, once for the save.
static HELD: AtomicU32 = AtomicU32::new(0);
/// The step of the last time.
static STEP: AtomicU64 = AtomicU64::new(0);

/// X4's word for the message this PC's monitor shows; None before X4 has made its messages' manager.
fn word() -> Option<Address> {
    let manager = image::read_global::<Address>(&notification_manager::global::INSTANCE)?;
    (!manager.is_null()).then(|| manager.offset(notification_manager::proposed::DISPLAYED_ID.offset))
}

/// The message's number out of the word at `word`, which is none from now on; 0 when none is shown.
fn take(word: Address) -> i32 {
    let shown = word.read::<i32>().unwrap_or(0);
    if shown != 0 {
        word.store_plain::<i32>(0);
    }
    shown
}

/// The number `take` gave back into the word at `word`; a message shown meanwhile stays.
fn put(word: Address, shown: i32) {
    if shown != 0 && word.read::<i32>() == Some(0) {
        word.store_plain::<i32>(shown);
    }
}

/// From here to `back` X4 finds no message on this PC's monitor; what `back` needs.
pub(crate) fn hold() -> i32 {
    let shown = word().map_or(0, take);
    if shown != 0 {
        HELD.fetch_add(1, Relaxed);
        STEP.store(gate::tick(), Relaxed);
    }
    shown
}

/// The message that `hold` took is the shown one again.
pub(crate) fn back(shown: i32) {
    if let Some(word) = word() {
        put(word, shown);
    }
}

/// The status row's fields: nothing in a game in which no message stood at a save.
pub(crate) fn fields(row: &mut Row<'_>) {
    let held = HELD.load(Relaxed);
    if held != 0 {
        row.uint("save_question", held).u64("save_question_step", STEP.load(Relaxed));
    }
}

/// What session/join asks around its own question and around every save of ours.
mod to_c {
    x4::c_api_function! { [] x4saveq hold() -> i32 = super::hold() }
    x4::c_api_function! { [] x4saveq back(shown: i32) = super::back(shown) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The word `value` as X4 keeps it, for one test.
    fn at(value: &mut i32) -> Address {
        Address::new(core::ptr::from_mut(value) as usize)
    }

    #[test]
    fn the_shown_message_is_away_for_the_save_and_back_behind_it() {
        let mut shown = 0x5001;
        let word = at(&mut shown);
        let kept = take(word);
        assert_eq!((kept, word.read::<i32>()), (0x5001, Some(0)));
        put(word, kept);
        assert_eq!(word.read::<i32>(), Some(0x5001));
    }

    #[test]
    fn without_a_message_nothing_is_written() {
        let mut shown = 0;
        let word = at(&mut shown);
        assert_eq!(take(word), 0);
        word.store_plain::<i32>(7); // one that came meanwhile
        put(word, 0);
        assert_eq!(word.read::<i32>(), Some(7));
        put(word, 0x5001);
        assert_eq!(word.read::<i32>(), Some(7));
    }
}
