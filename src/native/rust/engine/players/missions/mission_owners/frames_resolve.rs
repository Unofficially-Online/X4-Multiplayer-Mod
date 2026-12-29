//! The frame rule: whose frame an MD frame is, by the rules in turn (claimed, a notice, a place event, player 1's
//! place event, a tree script, player 1's offers, a shown script), the scope it enters for that owner, and the
//! code that says what its end closes.
use x4::{Address, CText};

use super::ai_frames_resolve::show_leave;
use super::c_api;
use super::faction_apply::{faction_enter, faction_leave};
use super::mod_events_resolve::mod_slot;
use super::notice_rows_write;
use super::notices_resolve::{camera_shown, notice_enter, notice_leave, notice_slot};
use super::order_apply;
use super::owners_find::{is_cue_at, slot_of};
use super::place_latch::once_check;
use super::place_resolve::{place_denied, story_pass};
use super::scripts_find::script_first;
use super::slot1_active_apply::{a1_enter, a1_enter_cue, a1_leave};
use super::state::{STATE, count};
use super::story_latch::story_frame;
use super::switch_apply::{switch_back, switch_out};
use super::switch_rows_write;
use super::trees_latch::{enter_watch, leave_watch, shown_of};
use super::types::{
    FRAME_A1, FRAME_AI_SHOW, FRAME_AI_SHOW_SHIFT, FRAME_ENTERED, FRAME_FACTION, FRAME_GEN1, FRAME_NOTICE,
    FRAME_ORDER, FRAME_OUTER_SHIFT, FRAME_OWNED, FRAME_OWNED1, FRAME_PRES, FRAME_SHOWN, FRAME_SLOT_BITS,
    FRAME_SWITCH, FRAME_SWITCH_A1, FRAME_TREE, FRAME_WATCH, GEN1_PREFIX, MOD_ROWS, SLOTS_U32,
};

/// The generic missions manager's own generation outside every scope and every slot's generation: player 1's
/// offers (mpp_gen1_frame).
fn gen1_frame(scope: u32) -> bool {
    scope == 0
        && STATE.generating.get() == 0
        && c_api::frame_present() != 0
        && c_api::frame_name().bytes().is_some_and(|name| name.starts_with(GEN1_PREFIX))
}

/// The player whose own frame runs now, 0 none: what that frame shows and says is that player's alone
/// (mpp_show_slot).
pub fn show_slot() -> u32 {
    let k = c_api::scope_slot();
    if k != 0 {
        let own = STATE.depth.get() != 0
            || ((2..=SLOTS_U32).contains(&k) && STATE.ai_show_depth.at(k as usize) != 0);
        return if (2..=SLOTS_U32).contains(&k) && own { k } else { 0 };
    }
    if STATE.depth1.get() != 0 || STATE.ai_show_depth.at(1) != 0 {
        1
    } else if STATE.shown_depth.get() != 0 {
        STATE.shown_slot.get()
    } else {
        0
    }
}

/// The player whose scope is open, or whose own frame runs, on the frame thread; 0 none.
pub(crate) fn acting_slot() -> u32 {
    match c_api::scope_slot() {
        0 => show_slot(),
        slot => slot,
    }
}

/// An MD frame begins (script_rng_enter or sched_run): its code for frame_leave (mpp_frame_enter).
pub fn frame_enter(cue_at: Address) -> u32 {
    let order = order_apply::enter(cue_at);
    let a1 = a1_enter_cue(true, cue_at);
    enter_owner(cue_at) | a1 | order
}

/// An MD or AI frame ends: what its code says it opened is closed, innermost first (mpp_frame_leave).
pub fn frame_leave(code: u32) {
    if code & FRAME_AI_SHOW != 0 {
        show_leave(code);
    }
    if code & super::commands::SHOW != 0 {
        super::commands::leave(code);
    }
    let shown = FRAME_AI_SHOW | super::commands::SHOW | (FRAME_SLOT_BITS << FRAME_AI_SHOW_SHIFT);
    leave_owner(code & !(FRAME_A1 | FRAME_ORDER | shown));
    if code & FRAME_A1 != 0 {
        a1_leave();
    }
    if code & FRAME_ORDER != 0 {
        order_apply::leave();
    }
}

/// Slot k's own frame inside its own scope or a scope it opened: depth, its lines, its notice (the tail of
/// mpp_frame_enter_owner's three entered answers).
fn enter_own(k: u32, notice: u32) {
    STATE.depth.bump();
    c_api::speech_owner_enter(k);
    if notice != 0 {
        notice_enter(k);
    }
}

/// Whose frame this is and the scope it enters: the code says what (mpp_frame_enter_owner).
fn enter_owner(cue_at: Address) -> u32 {
    if c_api::armed() == 0 {
        return 0;
    }
    let scope = c_api::scope_slot();
    if STATE.once_count.get() != 0 {
        once_check(cue_at); // a first player's static cue that waits again is nobody's again
    }
    if STATE.story_slot.get() != 0 {
        story_frame(cue_at, scope);
    }
    let mut k = if STATE.count.get() != 0 || STATE.first_count.get() != 0 { slot_of(cue_at) } else { 0 };
    let mut notice = 0;
    let mut tree = 0;
    // Claimed, or a named script: it runs in its owner's scope wherever it is heard.
    let owned = k != 0;
    // A notice about a player's ship.
    if k == 0 && (STATE.notices_on.get() != 0 || STATE.groups_on.get() != 0) {
        k = notice_slot(cue_at);
        if k != 0 {
            notice = FRAME_NOTICE;
            notice_rows_write::log_row(cue_at, k);
        }
    }
    // Slot k's forwarded place event.
    let place_slot = STATE.place_slot.get();
    if k == 0 && place_slot != 0 && cue_at == STATE.place_cue.get() && scope == place_slot {
        k = scope;
        tree = FRAME_TREE;
        count(&STATE.counts.place_frames);
    }
    // Player 1's own place event.
    if k == 0
        && c_api::place1_open() != 0
        && scope == 0
        && STATE.tree_slot.get() == 0
        && is_cue_at(cue_at)
        && !place_denied(cue_at)
    {
        k = 1;
        tree = FRAME_TREE;
        count(&STATE.counts.place1_frames);
    }
    // An event about a player's own company, in a player's scope or behind player 1's own word, in a mod's script.
    // Inside a place tree the tree's own rule stands: what it makes fire is watched and claimed for its slot.
    if k == 0 && tree == 0 && STATE.tree_slot.get() == 0 && STATE.mod_count.get() != 0 {
        k = mod_slot(cue_at);
        if k != 0 {
            notice = FRAME_NOTICE;
            if STATE.mod_rows.get() < MOD_ROWS {
                STATE.mod_rows.bump();
                notice_rows_write::log_row(cue_at, k);
            }
        }
    }
    // A slot's own tree script (slot 1's too): what it makes fire is that player's, as with a place event.
    let mut first_tree = 0;
    if k >= 1 && tree == 0 && scope == 0 && STATE.tree_slot.get() == 0 && STATE.first_trees.get() != 0 {
        let (named, is_tree) = script_first(cue_at);
        if named == k as i32 && is_tree {
            tree = FRAME_TREE;
            first_tree = 1;
            count(&STATE.counts.first_tree_frames);
        }
    }
    if tree != 0 {
        let roots = STATE.tree_roots.get();
        STATE.tree_roots.set(roots + 1);
        if roots == 0 {
            STATE.tree_slot.set(k);
            STATE.tree_first.set(first_tree);
        }
    }
    // The place tree's bits ride every answer: the leave closes what the enter opened.
    let mut extra = tree;
    // Watched: a nobody's frame inside the tree, player 1's root (a forwarded root: place_fired), and in a slot's
    // approach tree the step that passes a held story on; without a tree a story's step inside a slot's own scope.
    if (k == 0
        || (tree != 0 && STATE.place_slot.get() == 0)
        || (STATE.tree_slot.get() != 0 && STATE.tree_first.get() != 0 && story_pass(cue_at)))
        && enter_watch(cue_at, scope)
    {
        extra |= FRAME_WATCH;
    }
    // Player 1's offers.
    let mut gen1 = 0;
    if k == 0 && gen1_frame(scope) {
        k = 1;
        gen1 = FRAME_GEN1;
        STATE.gen1_depth.bump();
        count(&STATE.counts.gen1_frames);
    }
    // Nobody's: a frame of a script shown to a slot presents for it.
    if k == 0 {
        if scope == 0 {
            let mut shown = c_api::signal_take(cue_at);
            if shown == 0 && STATE.shown_count.get() != 0 {
                shown = shown_of(cue_at);
            }
            if shown == 0 {
                shown = camera_shown(cue_at);
            }
            if shown != 0 && (STATE.shown_depth.get() == 0 || STATE.shown_slot.get() == shown) {
                let depth = STATE.shown_depth.get();
                STATE.shown_depth.set(depth + 1);
                if depth == 0 {
                    STATE.shown_slot.set(shown);
                }
                c_api::speech_owner_enter(shown);
                count(&STATE.counts.shown_frames);
                return extra | FRAME_SHOWN;
            }
        }
        return extra;
    }
    // Slot 1's: the canonical player as it is; what the frame shows and says is slot 1's.
    if k == 1 {
        let mut switch = 0;
        if scope != 0 {
            if !owned || tree != 0 {
                return extra;
            }
            let Some(sw_faction) = switch_out(scope, 1) else {
                return extra;
            };
            let a1 = if a1_enter(true) != 0 { FRAME_SWITCH_A1 } else { 0 };
            switch = FRAME_SWITCH | (scope << FRAME_OUTER_SHIFT) | a1 | sw_faction;
        }
        STATE.depth1.bump();
        c_api::speech_owner_enter(1);
        if notice != 0 {
            notice_enter(1);
        }
        return FRAME_OWNED1 | notice | gen1 | extra | switch;
    }
    count(&STATE.counts.frames);
    // The lines an owned frame starts are its owner's: client k hears them, the others do not.
    if scope == k {
        count(&STATE.counts.inside);
        enter_own(k, notice);
        let faction = if faction_enter(k) { FRAME_FACTION } else { 0 };
        return FRAME_OWNED | notice | extra | faction;
    }
    if scope != 0 {
        if !owned || notice != 0 || tree != 0 {
            count(&STATE.counts.conflicts);
            return extra;
        }
        let Some(sw_faction) = switch_out(scope, k) else {
            count(&STATE.counts.conflicts);
            return extra;
        };
        // Slot k's refused (counted): back in the scope it was heard in.
        if c_api::slot_switch_enter(k) == 0 {
            count(&STATE.counts.refused);
            switch_rows_write::log_row(k, scope, CText::of(c"owner_enter"));
            switch_back((scope << FRAME_OUTER_SHIFT) | sw_faction);
            return extra;
        }
        count(&STATE.counts.entered);
        STATE.depth.bump();
        c_api::speech_owner_enter(k);
        let faction = if faction_enter(k) { FRAME_FACTION } else { 0 };
        return k | FRAME_OWNED | FRAME_SWITCH | (scope << FRAME_OUTER_SHIFT) | extra | faction | sw_faction;
    }
    // No player of slot k yet, not seated (no store to enter), or inside X4's PlayerController update
    // reentry guard (synchronous ObjectSignalledEvent from player_controller.environment):
    // the frame runs outside every scope instead of triggering pilot_slots stop reason=161.
    if c_api::slot_player(k).is_null() || c_api::slot_length(k) == 0 || c_api::reentry_clear() == 0 {
        count(&STATE.counts.refused);
        return extra;
    }
    let Some(lent) = super::calls_apply::begin(k, CText::of(c"mission")) else {
        count(&STATE.counts.refused);
        return extra;
    };
    count(&STATE.counts.entered);
    enter_own(k, notice);
    let faction = if faction_enter(k) { FRAME_FACTION } else { 0 };
    k | FRAME_OWNED | notice | extra | faction | if lent { FRAME_PRES } else { 0 }
}

/// The frame ends: closes what enter_owner opened, by its code (mpp_frame_leave_owner).
fn leave_owner(code: u32) {
    if code & FRAME_WATCH != 0 {
        leave_watch(); // a watched static cue that fired: the tree's slot's
    }
    if code & FRAME_TREE != 0 {
        let roots = STATE.tree_roots.get();
        if roots != 0 {
            STATE.tree_roots.set(roots - 1);
            if roots == 1 {
                STATE.tree_slot.set(0);
                STATE.tree_first.set(0);
            }
        }
    }
    if code & FRAME_SHOWN != 0 {
        c_api::speech_owner_leave();
        let depth = STATE.shown_depth.get();
        if depth != 0 {
            STATE.shown_depth.set(depth - 1);
            if depth == 1 {
                STATE.shown_slot.set(0);
            }
        }
    }
    if code & FRAME_NOTICE != 0 {
        notice_leave();
    }
    if code & FRAME_GEN1 != 0 && STATE.gen1_depth.get() != 0 {
        STATE.gen1_depth.drop_one();
    }
    if code & FRAME_OWNED1 != 0 {
        c_api::speech_owner_leave();
        if STATE.depth1.get() != 0 {
            STATE.depth1.drop_one();
        }
        if code & FRAME_SWITCH != 0 {
            if code & FRAME_SWITCH_A1 != 0 {
                a1_leave();
            }
            switch_back(code);
        }
        return;
    }
    if code & FRAME_OWNED != 0 {
        c_api::speech_owner_leave();
    }
    if code & FRAME_OWNED != 0 && STATE.depth.get() != 0 {
        STATE.depth.drop_one();
    }
    if code & FRAME_FACTION != 0 {
        faction_leave(STATE.faction_open.get());
    }
    let entered = code & FRAME_ENTERED;
    if entered != 0 {
        let left = if code & FRAME_SWITCH != 0 {
            c_api::slot_switch_leave(entered)
        } else {
            c_api::slot_leave(entered)
        };
        if left == 0 {
            count(&STATE.counts.leave_failed);
        }
    }
    if code & FRAME_SWITCH != 0 {
        switch_back(code);
    }
    if code & FRAME_PRES != 0 {
        super::calls_apply::resume();
    }
}
