//! X4's calls back: the constructor's two calls and the scheduler's three, each only where our bytes are still
//! there; and the session's end (uirep_restore), which also gives mission_waypoint's and offer_discovery's back.
use x4::data::{cue, md_scheduler};
use x4::{image, patch};

use super::c_api;
use super::pay_apply;
use super::state::STATE;
use super::types::{
    CREATE_SITES, FACTION_CONST_SITE, FACTION_EXPR_SITE, REMOVE_NOTIFY_SITE, SCHED_SITES,
};

/// The constructor's two call sites.
const CREATE_RVAS: [u32; CREATE_SITES] =
    [cue::site::CHECK_CONDITIONS_CREATE_ROOT.rva, cue::site::FORCE_CREATE_ROOT.rva];
/// The scheduler's three sites.
const SCHED_RVAS: [u32; SCHED_SITES] = [
    md_scheduler::proposed::site::UPDATE_KIND2_BRANCH.rva,
    md_scheduler::site::UPDATE_APPLY_PENDING_STATE_CALL.rva,
    md_scheduler::site::UPDATE_FORCE_CALL.rva,
];

/// Restore `MissionManager::RemoveMission`'s HUD notification call site if still ours.
fn remove_notify_uninstall() {
    if STATE.remove_notify_installed.get() != 0
        && image::bytes_are(REMOVE_NOTIFY_SITE, &STATE.remove_notify_patched.get())
        && patch::write_code(image::address(REMOVE_NOTIFY_SITE), &STATE.remove_notify_original.get())
    {
        STATE.remove_notify_installed.set(0);
    }
}

/// Restore the constant-folded `faction.player` hooks (`Expression_Evaluate` and `Value_Evaluate`) if still ours.
fn faction_literal_uninstall() {
    if STATE.faction_expr_installed.get() != 0
        && image::bytes_are(FACTION_EXPR_SITE, &STATE.faction_expr_patched.get())
        && patch::write_code(image::address(FACTION_EXPR_SITE), &STATE.faction_expr_original.get())
    {
        STATE.faction_expr_installed.set(0);
    }
    if STATE.faction_const_installed.get() != 0
        && image::bytes_are(FACTION_CONST_SITE, &STATE.faction_const_patched.get())
        && patch::write_code(image::address(FACTION_CONST_SITE), &STATE.faction_const_original.get())
    {
        STATE.faction_const_installed.set(0);
    }
}

/// X4's two calls back; false when one was not ours any more (mpp_hook_uninstall).
pub fn hook_uninstall() -> bool {
    let mut ok = true;
    pay_apply::uninstall();
    faction_literal_uninstall();
    remove_notify_uninstall();
    for (i, &rva) in CREATE_RVAS.iter().enumerate() {
        if STATE.site_installed.at(i) != 0 {
            if image::bytes_are(rva, &STATE.site_patched.at(i))
                && patch::write_code(image::address(rva), &STATE.site_original.at(i))
            {
                STATE.site_installed.set_at(i, 0);
            } else {
                ok = false;
            }
        }
    }
    ok
}

/// X4's three scheduler calls back, each only where our bytes are still there (mpp_sched_uninstall).
pub fn sched_uninstall() {
    for (i, &rva) in SCHED_RVAS.iter().enumerate() {
        if STATE.sched_installed.at(i) != 0
            && image::bytes_are(rva, &STATE.sched_patched.at(i))
            && patch::write_code(image::address(rva), &STATE.sched_original.at(i))
        {
            STATE.sched_installed.set_at(i, 0);
        }
    }
}

/// The session's end: X4's calls go back; the table stays for the last status row (mpp_restore_hook).
pub fn session_end() {
    if c_api::armed() == 0 {
        return;
    }
    sched_uninstall();
    c_api::waypoint_restore();
    c_api::discovery_restore();
    STATE.hook_restored.set(i32::from(hook_uninstall()));
    STATE.generating.set(0);
    STATE.depth.set(0);
    STATE.depth1.set(0);
    STATE.gen1_depth.set(0);
}
