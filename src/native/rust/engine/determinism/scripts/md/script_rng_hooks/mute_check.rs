//! The join mute: while a hot joiner is between its load and its admission, an MD cue does not hear the event
//! keyword session/join/join.h set, and a mod's cue hears nothing the load raises (its check is skipped; the cue
//! stays waiting). No cue hears 'player made' for a body our build puts into a room (c_shared_load.h).
use x4::c::Opaque;
use x4::data::md_keyword::proposed::EVENT_PLAYER_CREATED;
use x4::data::{cue, script_event_handler, value};
use x4::{Address, Ordering};

use super::c_api;
use super::state::STATE;

/// Whether `handler` does not hear its event now; each such cue is counted (C's script_rng_cue_muted).
pub fn cue_muted(handler: Opaque) -> bool {
    let keyword = STATE.mute_keyword.load(Ordering::SeqCst) as u32;
    let load = c_api::load_asked() != 0;
    let made = c_api::made_now() != 0;
    if (keyword == 0 && !load && !made) || handler.value() == 0 {
        return false;
    }
    let event = Address::new(handler.value()).offset(script_event_handler::EVENT_ID).read::<u32>();
    let Some(event) = event else {
        return false;
    };
    if made && event == EVENT_PLAYER_CREATED {
        c_api::made_unheard();
        return true;
    }
    if keyword != 0 && event == keyword {
        STATE.muted.fetch_add(1, Ordering::SeqCst);
        return true;
    }
    if !load || event == 0 || about_a_cue(handler) || c_api::load_deaf(handler) == 0 {
        return false;
    }
    c_api::load_unheard();
    true
}

/// The event is another cue's (signalled, completed): the session may have had it waiting. Those of X4's set-up
/// script are asked for before the check (md_timed_silent).
fn about_a_cue(handler: Opaque) -> bool {
    Address::new(handler.value()).offset(cue::EVENT_OBJECT_KIND).read::<u32>()
        == Some(value::SCRIPT_VALUE_TYPE_CUE)
}
