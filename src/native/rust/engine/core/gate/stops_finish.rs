//! The stop (C's finish(reason)): X4's bytes back module by module in C's fixed order; stats.restored is 0
//! when any did not come back. The leave note goes first (the connection and the active flag are still
//! there), then the timer, the CPU home, the sampler and the census record. With the
//! portable wire a second stop returns at once: the first owns the restore (finish started, a new epoch,
//! restoration not yet complete, under its restore lock until the end). The admissions close before the gate
//! is published inactive; the restores run in ordered tables around the portable wire's lock, the
//! pathing release's word and the frame word between them; then every module whose bytes are still held marks
//! the stop unrestored. Every module's call and state is C's, through imports (the locks and exchanges too: C
//! tests put their own around them); the C comments on the order stay with the table rows.
use x4::c::c_int;
use x4::{Row, gate, os};

use super::closes_find::close_find;
use super::{c_api, links_close, sites_swap, state};
use crate::diagnostics::crash_note::note_aside;

/// The stop for X4's closed window (core stop 6): an armed save is made first (C's finish).
pub(super) const STOP_WINDOW_CLOSED: u32 = 6;
/// X4 loads another world already (`frames_tick`), or this is not its main thread.
pub(super) const STOP_LOADS: u32 = 2;

/// One step of the stop, in C's order.
#[derive(Clone, Copy)]
enum Step {
    /// A module's restore (or stop) call.
    Call(extern "C" fn()),
    /// A restore that answers whether the module's bytes came back (0: they did not).
    Answer(extern "C" fn() -> i32),
    /// A module's state after its restore: non-zero while its bytes are still held.
    Held(extern "C" fn() -> i32),
}

/// Before the stop is owned: the timer, the CPU home, the sampler, the census record.
const OPENING: &[Step] = &[
    Step::Call(c_api::timer_resolution_restore_c),
    Step::Call(c_api::chome_restore_c),
    // reads only: the sampler ends before anything is restored under it
    Step::Call(c_api::sprof_restore_c),
    // the census record being written (reads the gate's own capture tables only)
    Step::Call(c_api::world_record_join_c),
];

/// Admissions closed before the gate is published inactive.
const ADMISSION: &[Step] = &[
    // No created identity is recorded once STOP has begun.
    Step::Call(c_api::created_stop_c),
];

/// Under the portable wire's lock, after the gate is inactive: the frames, the views, the patches.
const UNDER_LOCK: &[Step] = &[
    // render-only frames: the slot table, the pass holds and the dt word before all else
    Step::Call(c_api::rf_restore_c),
    // midstep frames: no new one; the main loop's wait site back
    Step::Call(c_api::rmid_restore_c),
    // a parked host draws again
    Step::Answer(c_api::park_restore_c),
    // the UI in the extra frames: nothing new; a pass in progress ends in its __finally
    Step::Call(c_api::uif_restore_c),
    Step::Call(c_api::uhf_restore_c),
    // display transforms: nothing new; an open slot 10 call restores in its __finally
    Step::Call(c_api::rdisp_restore_c),
    Step::Call(c_api::rradar_restore_c),
    Step::Call(c_api::rahead_restore_c),
    Step::Call(c_api::rshot_restore_c),
    // the radar camera, the bullets and the people on foot likewise
    Step::Call(c_api::rfoot_restore_c),
    // the own walk's prediction: nothing drawn any more
    Step::Call(c_api::fpred_restore_c),
    Step::Call(c_api::render_rng_restore_c),
    Step::Call(c_api::view_restore_c),
    Step::Call(c_api::mt_restore_c),
    Step::Call(c_api::rc_restore_c),
    Step::Call(c_api::wfire_restore_c),
    Step::Call(c_api::erng_restore_c),
    Step::Call(c_api::eev_restore_c),
    Step::Call(c_api::brng_restore_c),
    Step::Call(c_api::hwp_uninstall_c),
    Step::Call(c_api::dks_uninstall_c),
    Step::Call(c_api::ptrv_uninstall_c),
    Step::Call(c_api::sbody_uninstall_c),
    Step::Call(c_api::gsw_uninstall_c),
    Step::Call(c_api::tast_uninstall_c),
    Step::Call(c_api::tboot_uninstall_c),
    Step::Call(c_api::hudw_uninstall_c),
    Step::Call(c_api::pbomb_uninstall_c),
    Step::Call(c_api::animc_uninstall_c),
    Step::Call(c_api::pcov_uninstall_c),
    Step::Call(c_api::ul_restore_c),
    Step::Call(c_api::ux_restore_c),
    Step::Call(c_api::udv_restore_c),
    Step::Call(c_api::nrw_restore_c),
    Step::Call(c_api::scw_restore_c),
    Step::Call(c_api::navs_restore_c),
    Step::Call(c_api::pmath_restore_c),
    Step::Call(c_api::xrcp_restore_c),
    Step::Call(c_api::arng_restore_c),
    Step::Call(c_api::fpenv_restore_c),
    Step::Call(c_api::pdec_restore_c),
    Step::Call(c_api::pbud_restore_c),
    Step::Call(c_api::scf_restore_c),
    Step::Call(c_api::tsig_restore_c),
    Step::Call(c_api::phyc_restore_c),
    Step::Call(c_api::dring_restore_c),
    Step::Call(c_api::rwalk_restore_c),
    Step::Call(c_api::txf_restore_c),
    Step::Call(c_api::cache_prefetch_restore_c),
    Step::Call(c_api::holo_steponly_restore_c),
    Step::Call(c_api::pose_local_restore_c),
    Step::Call(c_api::wlay_restore_c),
    Step::Call(c_api::ptf_restore_c),
    Step::Call(c_api::bpose_restore_c),
    Step::Call(c_api::nsolv_restore_c),
    Step::Call(c_api::osolv_restore_c),
    Step::Call(c_api::ll_restore_c),
    Step::Call(c_api::oc_restore_c),
    Step::Call(c_api::po_restore_c),
    Step::Call(c_api::ma_restore_c),
    Step::Call(c_api::eco_restore_c),
    Step::Call(c_api::lstr_restore_c),
    Step::Call(c_api::lkey_restore_c),
    Step::Call(c_api::slotw_restore_c),
    // the preview hold: X4's Linear step back in its vtable entry
    Step::Call(c_api::nlh_step_restore_c),
    Step::Call(c_api::fr_restore_c),
    Step::Call(c_api::ptrace_restore_c),
    Step::Call(c_api::sorder_restore_c),
    Step::Call(c_api::cplay_restore_c),
    Step::Call(c_api::animld_uninstall_c),
    Step::Call(c_api::prng_uninstall_c),
    Step::Call(c_api::noct_restore_c),
    // opens the builds first: a build waiting in a stub runs as natively
    Step::Call(c_api::nmesh_restore_c),
];

/// After the portable wire's lock: the hooks, the waits, the script, join and physics sites.
const AFTER_LOCK: &[Step] = &[
    // the call site goes back before the claims' slot ships are released
    Step::Call(c_api::hitn_restore_c),
    // triggers still ours are cleared
    Step::Call(c_api::pfire_restore_c),
    // the attacked-event decision back to X4's
    Step::Call(c_api::patk_restore_c),
    // the faction notices' questions and posts back to X4's
    Step::Call(c_api::fnot_restore_c),
    Step::Call(c_api::uipev_restore_c),
    Step::Call(c_api::pilot_restore_c),
    Step::Call(c_api::world_wait_restore_c),
    // after world_wait_restore: the entry is shared
    Step::Call(c_api::ai_wait_restore_c),
    Step::Call(c_api::spawn_rng_restore_c),
    Step::Call(c_api::world_identity_restore_c),
    Step::Call(c_api::script_rng_restore_c),
    Step::Call(c_api::md_timed_restore_c),
    Step::Call(c_api::boot_hold_restore_c),
    Step::Call(c_api::md_resume_restore_c),
    Step::Call(c_api::find_order_restore_c),
    Step::Call(c_api::region_rng_restore_c),
    // the U::Sector slot
    Step::Call(c_api::gdl_restore_c),
    Step::Call(c_api::interrupt_restore_c),
    Step::Call(c_api::gravidar_restore_c),
    Step::Call(c_api::gpost_restore_c),
    Step::Call(c_api::gwide_restore_c),
    Step::Call(c_api::join_jobinit_restore_c),
    Step::Call(c_api::join_bootev_restore_c),
    Step::Call(c_api::join_pcf_restore_c),
    Step::Call(c_api::join_crowd_restore_c),
    // the asteroid's question about the pilot
    Step::Answer(c_api::mnode_restore_c),
    // the calls of the two library adds
    Step::Answer(c_api::libq_restore_c),
    // the shield's getter and the generators' four places
    Step::Answer(c_api::shs_restore_c),
    // the walk behind the physics step
    Step::Answer(c_api::wback_restore_c),
    Step::Call(c_api::join_fmt_restore_c),
    Step::Call(c_api::join_parse_restore_c),
    Step::Call(c_api::join_sref_restore_c),
    Step::Call(c_api::join_ids_restore_c),
    Step::Call(c_api::attention_restore_c),
    Step::Call(c_api::death_restore_c),
    Step::Call(c_api::spl_restore_c),
    // its sites first: its owner hook sits in md media's action
    Step::Call(c_api::mfs_restore_c),
    Step::Call(c_api::mdv_restore_c),
    Step::Call(c_api::mdp_restore_c),
    Step::Call(c_api::scl_stop_c),
    Step::Call(c_api::scm_stop_c),
    Step::Call(c_api::mdm_restore_c),
    Step::Call(c_api::speak_timer_restore_c),
    Step::Call(c_api::cr_restore_c),
    // the code site first, then the Move wrapper that counts for it
    Step::Call(c_api::bullet_cadence_restore_c),
    Step::Call(c_api::bullet_restore_c),
    Step::Call(c_api::shape_restore_c),
    Step::Call(c_api::velocity_restore_c),
    Step::Call(c_api::ss_restore_c),
    Step::Call(c_api::sopen_restore_c),
    Step::Call(c_api::mrng_restore_c),
    Step::Call(c_api::uih_restore_c),
    Step::Call(c_api::vev_restore_c),
    Step::Call(c_api::mspec_restore_c),
    Step::Call(c_api::hown_restore_c),
    Step::Call(c_api::fpcb_restore_c),
    Step::Call(c_api::fpcs_restore_c),
    Step::Call(c_api::tlook_restore_c),
    Step::Call(c_api::ffig_restore_c),
    Step::Call(c_api::laud_restore_c),
    Step::Call(c_api::slang_restore_c),
    // before the timer whose wrapper calls it
    Step::Call(c_api::hzc_restore_c),
    // its sites, and a speed it wrote back to normal
    Step::Call(c_api::seta_restore_c),
    Step::Call(c_api::pt_restore_c),
    Step::Call(c_api::wr_restore_c),
    Step::Call(c_api::iorder_restore_c),
    Step::Call(c_api::sinit_restore_c),
    Step::Call(c_api::corient_restore_c),
    // before the zone order: its entries hold no state
    Step::Call(c_api::tzl_restore_c),
    Step::Call(c_api::tz_restore_c),
    // the player controller entry first: it counts through the cadence
    Step::Call(c_api::nav_player_restore_c),
    // the code sites first, then the Move wrapper that counts for them
    Step::Call(c_api::nav_cadence_restore_c),
    Step::Call(c_api::nav_restore_c),
    Step::Call(c_api::params_restore_c),
    Step::Call(c_api::weapon_restore_c),
    Step::Call(c_api::ship_restore_c),
    Step::Call(c_api::spline_restore_c),
    Step::Call(c_api::agent_restore_c),
    Step::Call(c_api::radar_restore_c),
    Step::Call(c_api::ai_restore_c),
    Step::Call(c_api::flight_restore_c),
];

/// After the frame word: the pathing pass's modules, then every module whose bytes are still held.
const LATE: &[Step] = &[
    Step::Answer(c_api::minimize_restore_c),
    Step::Answer(c_api::sl_setup_stop_c),
    Step::Call(c_api::sl_rebuild_after_stop_c),
    Step::Call(c_api::path_det_restore_c),
    Step::Held(c_api::path_det_budget_applied_c),
    Step::Call(c_api::pstamp_restore_c),
    Step::Call(c_api::ppass_restore_c),
    Step::Held(c_api::ppass_installed_c),
    Step::Call(c_api::ppar_restore_c),
    Step::Held(c_api::ppar_installed_c),
    Step::Call(c_api::travel_restore_c),
    Step::Held(c_api::travel_installed_c),
    Step::Call(c_api::tsnap_restore_c),
    Step::Held(c_api::tsnap_installed_c),
    Step::Call(c_api::ai_sched_restore_c),
    Step::Call(c_api::event_rng_stop_c),
    Step::Call(c_api::event_order_restore_c),
    Step::Held(c_api::event_order_installed_c),
    Step::Call(c_api::created_restore_c),
    Step::Held(c_api::created_installed_c),
    Step::Call(c_api::rid_restore_c),
    Step::Held(c_api::rid_installed_c),
    Step::Held(c_api::render_rng_installed_c),
    Step::Held(c_api::bullet_cadence_installed_c),
    Step::Held(c_api::speak_timer_installed_c),
    Step::Held(c_api::cr_patched_c),
    Step::Held(c_api::nav_cadence_installed_c),
    Step::Held(c_api::nav_player_installed_c),
    Step::Held(c_api::ss_installed_c),
    Step::Held(c_api::pt_installed_c),
    Step::Held(c_api::wr_installed_c),
    Step::Held(c_api::tz_installed_c),
    Step::Held(c_api::tzl_installed_c),
    Step::Held(c_api::gwide_unrestored_c),
    Step::Held(c_api::gshadow_installed_c),
    Step::Held(c_api::view_installed_c),
    Step::Held(c_api::nlh_step_installed_c),
    Step::Held(c_api::ptf_installed_c),
    Step::Held(c_api::solver_any_installed_c),
    Step::Held(c_api::fr_installed_c),
    Step::Held(c_api::rmid_installed_c),
    Step::Held(c_api::mt_installed_c),
    Step::Held(c_api::rc_installed_c),
    Step::Held(c_api::wfire_installed_c),
    Step::Held(c_api::erng_installed_c),
    Step::Held(c_api::eev_installed_c),
    Step::Held(c_api::patk_installed_c),
    Step::Held(c_api::brng_installed_c),
    Step::Held(c_api::hwp_installed_c),
    Step::Held(c_api::dks_installed_c),
    Step::Held(c_api::ptrv_installed_c),
    Step::Held(c_api::sbody_installed_c),
    Step::Held(c_api::gsw_installed_c),
    Step::Held(c_api::tast_installed_c),
    Step::Held(c_api::hudw_installed_c),
    Step::Held(c_api::pbomb_installed_c),
    Step::Held(c_api::animc_installed_c),
    Step::Held(c_api::animld_installed_c),
    Step::Held(c_api::prng_installed_c),
    Step::Held(c_api::pcov_installed_c),
    Step::Held(c_api::ul_installed_c),
    Step::Held(c_api::pmath_installed_c),
    Step::Held(c_api::xrcp_installed_c),
    Step::Held(c_api::fpenv_installed_c),
    Step::Held(c_api::pdec_installed_c),
    Step::Held(c_api::ll_installed_c),
    Step::Held(c_api::oc_installed_c),
    Step::Held(c_api::po_installed_c),
    Step::Held(c_api::ma_installed_c),
    Step::Held(c_api::eco_installed_c),
    Step::Held(c_api::slotw_installed_c),
    Step::Held(c_api::ptrace_installed_c),
    Step::Held(c_api::sorder_installed_c),
    Step::Held(c_api::noct_installed_c),
    Step::Held(c_api::nmesh_installed_c),
    Step::Held(c_api::cplay_installed_c),
    Step::Held(c_api::pilot_unrestored_c),
    Step::Held(c_api::pres_unrestored_c),
    Step::Held(c_api::uirep_unrestored_c),
    Step::Held(c_api::uiguard_unrestored_c),
    Step::Held(c_api::hitn_installed_c),
    Step::Held(c_api::script_rng_unrestored_c),
    Step::Held(c_api::md_timed_unrestored_c),
    Step::Held(c_api::boot_hold_unrestored_c),
    Step::Held(c_api::md_resume_unrestored_c),
    Step::Held(c_api::find_order_unrestored_c),
    Step::Held(c_api::region_rng_unrestored_c),
    Step::Held(c_api::gdl_unrestored_c),
    Step::Held(c_api::spawn_rng_unrestored_c),
    Step::Held(c_api::ai_wait_unrestored_c),
    // interrupt_restore owns the shared deadline word
    Step::Held(c_api::speech_deadline_shared_c),
];

/// Runs one table in order; an Answer of 0 or a Held non-zero marks the stop unrestored.
fn run(steps: &[Step]) {
    for step in steps {
        match *step {
            Step::Call(call) => call(),
            Step::Answer(answer) => {
                if answer() == 0 {
                    c_api::stats_unrestored_c();
                }
            }
            Step::Held(held) => {
                if held() != 0 {
                    c_api::stats_unrestored_c();
                }
            }
        }
    }
}

/// The pathing release's 16-byte word back, then the frame word; each no longer installed
/// once it came back, the frame word's answer being stats.restored.
fn words_restore() {
    if c_api::path_installed.get() != 0 {
        let restored =
            c_int::from(sites_swap::swap_path(state::PATH_PATCHED.get(), state::PATH_ORIGINAL.get()));
        c_api::path_restored.set(restored);
        if restored != 0 {
            c_api::path_installed.set(0);
        }
    }
    if c_api::installed.get() != 0 {
        let restored = sites_swap::swap_word(c_api::patched_word_c(), c_api::original_word.get());
        c_api::stats_restored_set_c(i32::from(restored));
        if restored {
            c_api::installed.set(0);
        }
    }
}

/// X4 steps the world this stop leaves on without us: for the last time where its window was closed, and not at all where it loads
/// another one already. So the scripts of its ships rest (`sector_owner::stopped`).
pub(super) const fn steps_on(reason: u32) -> bool {
    reason != STOP_LOADS
}

/// The note says at once that X4's window was closed. The launcher counts from here on (launcher/closehang.py): this stop takes back
/// our own limit on X4's last wait, and the watch in X4 is blind behind it. MEASURED (31 Dec, the owner's PC): one stood behind this
/// for more than five minutes without a row (`sector_owner::stopped` has why). Not where X4's own menu ends the game,
/// which is the same stop (session/leave): such an X4 goes on to its start menu, and however long that takes, nobody closed it.
fn say_closed() {
    let mut line = [0u8; 96];
    let mut row = Row::begin(&mut line);
    row.append_text("[X4LAN] NATIVE_GATE EXIT_NOTE what=window_closed tick=").append_u64(gate::tick());
    row.append_text("\r\n");
    let length = row.length() as usize;
    if let Some(text) = line.get(..length) {
        note_aside::write(text);
    }
    note_aside::write_out_at_end(); // now: what comes next may halt every thread for good
}

/// C's finish: the stop with its reason (kept unless the portable wire's stop already has one).
pub fn finish(reason: u32) {
    super::checks_split::stop(); // cut 4's verify: a stop on a step whose checks N would have strided out
    c_api::leave_tell_c(reason);
    if reason == STOP_WINDOW_CLOSED && close_find() {
        say_closed(); // its message is in the queue still: nobody took it out
    }
    if reason == STOP_WINDOW_CLOSED && os::thread_id() == c_api::main_thread.get() {
        // X4's window closed in a gate wait (the MoveWorker parked): an armed save is made now, its jobs waited
        c_api::psave_quit_c(1);
    } else if reason != STOP_WINDOW_CLOSED && reason != STOP_LOADS {
        crate::perf::sector_owner::world_ends();
    }
    run(OPENING);
    let transport_owned = c_api::portable_wire_enabled_c() != 0;
    c_api::portable_wire_lock_c();
    if transport_owned && c_api::portable_finish_started_c() != 0 {
        c_api::portable_wire_unlock_c();
        return;
    }
    if !transport_owned || c_api::stats_active_c() != 0 || c_api::stats_reason_c() == 0 {
        c_api::stats_reason_set_c(reason);
    }
    if transport_owned {
        // Before inactive is published: no suspended continuation passes before this stop owns restoring.
        c_api::portable_restore_lock_c();
        c_api::portable_finish_begin_c();
        c_api::portable_epoch_next_c();
        c_api::portable_restore_complete_set_c(0);
    }
    run(ADMISSION);
    c_api::stats_deactivate_c();
    run(UNDER_LOCK);
    c_api::portable_wire_unlock_c();
    run(AFTER_LOCK);
    words_restore();
    run(LATE);
    sites_swap::restore_dt();
    if !crate::perf::restore() {
        c_api::stats_unrestored_c();
    }
    if steps_on(reason) {
        crate::perf::sector_owner::stopped::behind_the_end();
    }
    if c_api::portable_wire_draining_c() == 0 {
        links_close::close_connection();
    }
    if transport_owned {
        c_api::portable_restore_complete_set_c(1);
        c_api::portable_restore_unlock_c();
    }
}
