//! The engine's side of the save boundary (C: periodic_save/c_kept_engine.h, psave_checks_native): join's
//! pins, no engine save pending, X4's IsSavingPossible answering yes; then X4's modified byte cleared as the
//! join save clears it. Tests put their own check in its place (psave_checks).
use x4::data::game_class::global::{MODIFIED_FLAG, SAVE_COUNTDOWN};
use x4::{Row, image};

use super::c_api;

/// IsSavingPossible's yes (its other codes are reasons: kept in the row as is_saving_possible_<code>).
const SAVING_POSSIBLE: u32 = 1;

/// 1 when X4 may save now, else 0 with the reason in `why` (snprintf's cut, as C writes it).
pub fn checks(why: &mut [u8]) -> i32 {
    if c_api::join_pins_check(why) == 0 {
        return 0;
    }
    if image::load_value::<i32>(&SAVE_COUNTDOWN) != 0 {
        Row::begin(why).append_text("engine_save_pending");
        return 0;
    }
    // 5 no player, 6 somebody is in X4's one conversation, 7 one is about to begin, 8 an animation camera on X4's player
    // (a sit-down or stand-up still playing), 9 a cutscene; never 10, a question on this PC's monitor (save_question)
    let possible = c_api::is_saving_possible();
    if possible != SAVING_POSSIBLE {
        Row::begin(why).append_text("is_saving_possible_").append_uint(possible);
        return 0;
    }
    if image::load_value::<u8>(&MODIFIED_FLAG) != 0 {
        image::store_value::<u8>(&MODIFIED_FLAG, 0); // as the join save
    }
    1
}
