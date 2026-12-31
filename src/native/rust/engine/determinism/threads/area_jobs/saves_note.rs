//! The saves to come (C's areaj_save_at; a save's arming, and a hot join): behind the step of such a tick every job in
//! flight is answered (posts_apply::posts_settle), so a save holds no job and no answer on its way.
use super::state::STATE;
use super::types::SAVES;

/// A save at `save_tick`, asked for at `now`: every client asks for the same tick, each when it hears of the save (C's
/// areaj_save_at). A tick that has passed makes room.
pub fn save_note(save_tick: u64, now: u64) {
    if STATE.defer_on.get() == 0 || save_tick == 0 || save_tick < now {
        return;
    }
    let mut saves = STATE.saves.get();
    if saves.contains(&save_tick) {
        return;
    }
    if let Some(free) = saves.iter_mut().find(|tick| **tick == 0 || **tick < now) {
        *free = save_tick;
    }
    STATE.saves.set(saves);
}

/// `tick` is a save's (C's areaj_save_due).
pub fn save_due(tick: u64) -> bool {
    tick != 0 && STATE.saves.get().contains(&tick)
}

/// No save is asked for (a session begins).
pub fn saves_forget() {
    STATE.saves.set([0; SAVES]);
}
