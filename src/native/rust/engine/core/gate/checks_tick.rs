//! The frame hook's module checks (C's gate_tick_body, its two `checks_due` blocks): ordered tables in C's
//! order. A stop row whose condition holds stops the gate with its reason (a number, or the module's own
//! answer); the frame hook then runs X4's frame once and returns. The pilot seat's row may defer its stop
//! (the frame still runs once); the call rows (no stop) run in their place. Every condition and call is C's,
//! through imports: the module's variables and checks stay C's; the C comments stay with their rows.
use super::{c_api, stops_finish};

/// One row of the checks, in C's order.
#[derive(Clone, Copy)]
pub enum Step {
    /// The condition holds: stop with this reason.
    Stop(extern "C" fn() -> i32, u32),
    /// The condition holds: stop with the module's own reason.
    StopBy(extern "C" fn() -> i32, extern "C" fn() -> u32),
    /// The condition holds: stop unless the stop is deferred (the reason asked only then); the frame is
    /// handed back either way.
    Deferred(extern "C" fn() -> i32, extern "C" fn() -> i32, extern "C" fn() -> u32),
    /// A call without a stop.
    Call(extern "C" fn()),
    /// A call without a stop, made when the condition holds.
    When(extern "C" fn() -> i32, extern "C" fn()),
}

/// C's `event_rng_armed && !event_rng_check(event_order_installed && event_order_armed &&
/// !event_order_failures)`.
extern "C" fn event_rng_stop_due() -> i32 {
    i32::from(c_api::event_rng_armed_c() != 0 && c_api::event_rng_check_c(c_api::event_order_live_c()) == 0)
}

/// C's `sorder_installed && (check_turn(CHECK_TURN_SORDER) || sorder_failures || sorder_cur.pending) &&
/// !sorder_check()`.
extern "C" fn sorder_stop_due() -> i32 {
    i32::from(c_api::sorder_turn_due_c() != 0 && c_api::sorder_check_c() == 0)
}

/// The first block of checks, in C's order.
pub const FIRST: &[Step] = &[
    Step::Stop(c_api::radar_stop_due_c, 60),
    Step::Stop(c_api::gravidar_stop_due_c, 62),
    Step::Stop(c_api::gravidar_key_stop_due_c, 83),
    Step::Stop(c_api::interrupt_stop_due_c, 68),
    Step::Stop(c_api::script_rng_stop_due_c, 82),
    Step::Stop(c_api::md_timed_stop_due_c, 86),
    Step::Stop(c_api::md_resume_stop_due_c, 87),
    Step::Stop(c_api::find_order_stop_due_c, 92),
    Step::Stop(c_api::region_rng_stop_due_c, 93),
    // GDL_STOP_REASON
    Step::Stop(c_api::gdl_stop_due_c, 121),
    // SPAWN_RNG_STOP_REASON
    Step::Stop(c_api::spawn_rng_stop_due_c, 110),
    Step::Stop(c_api::ai_wait_stop_due_c, 88),
    // SPEECH_TIME_STOP_REASON
    Step::Stop(c_api::speech_time_stop_due_c, 120),
    Step::Stop(c_api::ai_stop_due_c, 30),
    Step::Stop(c_api::agent_stop_due_c, 32),
    Step::Stop(c_api::ship_stop_due_c, 34),
    Step::Stop(c_api::weapon_stop_due_c, 38),
    Step::Stop(c_api::params_stop_due_c, 40),
    Step::Stop(c_api::nav_stop_due_c, 42),
    Step::Stop(c_api::velocity_stop_due_c, 44),
    Step::Stop(c_api::shape_stop_due_c, 46),
    Step::Stop(c_api::bullet_stop_due_c, 48),
    Step::Stop(c_api::death_stop_due_c, 50),
    Step::Stop(c_api::attention_stop_due_c, 54),
    Step::Stop(c_api::flight_stop_due_c, 55),
    Step::Stop(c_api::spline_stop_due_c, 58),
    Step::Stop(c_api::path_det_stop_due_c, 79),
    Step::Stop(c_api::travel_stop_due_c, 85),
    // PPAR_STOP_REASON
    Step::Stop(c_api::ppar_stop_due_c, 242),
    Step::Stop(c_api::tsnap_stop_due_c, 89),
    // the pilot seat: a slot's stop may wait for its seat (pslot), the frame still runs once
    Step::Deferred(c_api::pilot_stop_due_c, c_api::pslot_stop_deferred_c, c_api::pilot_stop_reason_c),
    Step::Stop(c_api::event_order_stop_due_c, 80),
    Step::Stop(c_api::ai_sched_stop_due_c, 84),
    Step::Stop(c_api::render_rng_stop_due_c, 90),
    Step::Stop(c_api::bullet_cadence_stop_due_c, 94),
    // SPEAK_TIMER_STOP
    Step::Stop(c_api::speak_timer_stop_due_c, 139),
    // SCLOCK_STOP
    Step::Stop(c_api::sclock_stop_due_c, 196),
    Step::Stop(c_api::nav_cadence_stop_due_c, 95),
    Step::Stop(c_api::nav_player_stop_due_c, 95),
    // SS_STOP_REASON
    Step::Stop(c_api::ss_stop_due_c, 140),
    // PT_STOP_REASON
    Step::Stop(c_api::pt_stop_due_c, 142),
    // HZC_STOP_REASON
    Step::Stop(c_api::hzc_stop_due_c, 253),
    // SETA_STOP_REASON
    Step::Stop(c_api::seta_stop_due_c, 243),
    // PARK_STOP_REASON
    Step::Stop(c_api::park_stop_due_c, 245),
    // WR_STOP_REASON
    Step::Stop(c_api::wr_stop_due_c, 143),
    // IORDER_STOP_REASON
    Step::Stop(c_api::iorder_stop_due_c, 215),
    // UHF_STOP_REASON
    Step::Stop(c_api::uhf_stop_due_c, 277),
    // SINIT_STOP_REASON
    Step::Stop(c_api::sinit_stop_due_c, 254),
    // MSPEC_STOP_REASON
    Step::Stop(c_api::mspec_stop_due_c, 255),
    // LAUD_STOP_REASON
    Step::Stop(c_api::laud_stop_due_c, 256),
    // this client's own slot 2..N: its space music when it changed
    Step::Call(c_api::laud_frame_c),
    // FPCB_STOP_REASON
    Step::Stop(c_api::fpcb_stop_due_c, 247),
    // FPCS_STOP_REASON
    Step::Stop(c_api::fpcs_stop_due_c, 264),
    Step::When(c_api::fpcs_due_c, c_api::fpcx_cut_guard_c),
    // HOWN_STOP_REASON
    Step::Stop(c_api::tlook_stop_due_c, 265),
    Step::Stop(c_api::hown_stop_due_c, 263),
    // another slot's head off this client's camera (presentation/render/head_own.h)
    Step::When(c_api::hown_due_c, refresh_and_sweep),
    // CORIENT_STOP_REASON
    Step::Stop(c_api::corient_stop_due_c, 219),
    // PSND_STOP_REASON
    Step::Stop(c_api::psnd_stop_due_c, 221),
    // PSCTX_STOP_REASON
    Step::Stop(c_api::psctx_armed_any_stop_due_c, 223),
    // PTRAN_STOP_REASON
    Step::Stop(c_api::ptran_stop_due_c, 236),
    // TZ_STOP_REASON
    Step::Stop(c_api::tz_stop_due_c, 144),
    // GWIDE_STOP_REASON
    Step::Stop(c_api::gwide_stop_due_c, 150),
    Step::Stop(c_api::view_stop_due_c, 97),
    // MT_STOP_REASON
    Step::Stop(c_api::mt_stop_due_c, 100),
    Step::StopBy(c_api::rc_stop_due_c, c_api::rc_stop_reason_c),
    // WFIRE_STOP_REASON
    Step::Stop(c_api::wfire_stop_due_c, 132),
    // determinism/random/breakup_rng.h: installs at the first admitted step
    Step::Call(c_api::brk_tick_c),
    // ERNG_STOP_REASON
    Step::Stop(c_api::erng_stop_due_c, 136),
    // BRNG_STOP_REASON
    Step::Stop(c_api::brng_stop_due_c, 152),
    // HWP_STOP_REASON
    Step::Stop(c_api::hwp_stop_due_c, 237),
    // DKS_STOP_REASON
    Step::Stop(c_api::dks_stop_due_c, 233),
    // PTRV_STOP_REASON
    Step::Stop(c_api::ptrv_stop_due_c, 238),
    // SBODY_STOP_REASON
    Step::Stop(c_api::sbody_stop_due_c, 228),
    // GSW_STOP_REASON
    Step::Stop(c_api::gsw_stop_due_c, 229),
    // TAST_STOP_REASON
    Step::Stop(c_api::tast_stop_due_c, 239),
    // TBOOT_STOP_REASON
    Step::Stop(c_api::tboot_stop_due_c, 257),
    // HUDW_STOP_REASON
    Step::Stop(c_api::hudw_stop_due_c, 248),
    // PBOMB_STOP_REASON
    Step::Stop(c_api::pbomb_stop_due_c, 258),
    // ANIMC_STOP_REASON
    Step::Stop(c_api::animc_stop_due_c, 249),
    // PCOV_STOP_REASON
    Step::Stop(c_api::pcov_stop_due_c, 246),
    // UL_STOP_REASON
    Step::Stop(c_api::ul_stop_due_c, 170),
    // UX_STOP_REASON
    Step::Stop(c_api::ux_stop_due_c, 195),
    // UDV_STOP_REASON
    Step::Stop(c_api::udv_stop_due_c, 147),
];

/// The second block of checks (the turn-based and frame-bound ones), in C's order.
pub const SECOND: &[Step] = &[
    // PMATH_STOP_REASON
    Step::Stop(c_api::pmath_stop_due_c, 156),
    // NRW_STOP_REASON
    Step::Stop(c_api::nrw_stop_due_c, 198),
    // SCW_STOP_REASON
    Step::Stop(c_api::scw_stop_due_c, 199),
    // NAVS_STOP_REASON
    Step::Stop(c_api::navs_stop_due_c, 252),
    // XRCP_STOP_REASON
    Step::Stop(c_api::xrcp_stop_due_c, 157),
    // FPENV_STOP_REASON
    Step::Stop(c_api::fpenv_stop_due_c, 158),
    // PDEC_STOP_REASON
    Step::Stop(c_api::pdec_stop_due_c, 159),
    // PBUD_STOP_REASON
    Step::Stop(c_api::pbud_stop_due_c, 176),
    // no stop: a changed entry only ends the flags' use (failures=)
    Step::Call(c_api::scf_check_c),
    // determinism/physics/physics_calls.h
    Step::Call(c_api::phyc_check_c),
    // A changed damage site ends recording without stopping the simulation.
    Step::Call(c_api::dring_check_c),
    // no stop either: nothing simulated depends on these calls
    Step::Call(c_api::tsig_check_c),
    // nor here: whoever walks, the radar finds the same
    Step::Call(c_api::rwalk_check_c),
    // nor here: the picture alone
    Step::Call(c_api::txf_check_c),
    Step::Call(c_api::arng_check_c),
    Step::Stop(c_api::cache_prefetch_stop_due_c, 269),
    Step::Stop(c_api::holo_steponly_stop_due_c, 270),
    Step::Stop(c_api::pose_local_stop_due_c, 271),
    // PTF_STOP_REASON
    Step::Stop(c_api::ptf_stop_due_c, 180),
    // BPOSE_STOP_REASON
    Step::Stop(c_api::bpose_stop_due_c, 181),
    // LL_STOP_REASON
    Step::Stop(c_api::ll_stop_due_c, 172),
    // OC_STOP_REASON
    Step::Stop(c_api::oc_stop_due_c, 173),
    // PO_STOP_REASON
    Step::Stop(c_api::po_stop_due_c, 174),
    // MA_STOP_REASON
    Step::Stop(c_api::ma_stop_due_c, 175),
    // ECO_STOP_REASON
    Step::Stop(c_api::eco_stop_due_c, 177),
    // FR_STOP_REASON
    Step::Stop(c_api::fr_stop_due_c, 179),
    // LSTR_STOP_REASON
    Step::Stop(c_api::lstr_stop_due_c, 127),
    // LKEY_STOP_REASON
    Step::Stop(c_api::lkey_stop_due_c, 128),
    // SLOTW_STOP_REASON
    Step::Stop(c_api::slotw_stop_due_c, 266),
    // EVENT_RNG_STOP_REASON
    Step::Stop(event_rng_stop_due, 151),
    // PTRACE_STOP_REASON
    Step::Stop(c_api::ptrace_stop_due_c, 133),
    // SORDER_STOP_REASON
    Step::Stop(sorder_stop_due, 135),
    // CPLAY_STOP_REASON
    Step::Stop(c_api::cplay_stop_due_c, 188),
    // native_gate_character_keep: loaded assets kept resident
    Step::When(c_api::cplay_installed_c, c_api::cplay_keep_frame_c),
    // native_gate_area_jobs_defer: the area jobs due now posted, in request order.
    // AREAJ_STOP_REASON
    Step::Stop(c_api::areaj_stop_due_c, 259),
    // ANIMLD_STOP_REASON
    Step::Stop(c_api::animld_stop_due_c, 250),
    // PRNG_STOP_REASON
    Step::Stop(c_api::prng_stop_due_c, 251),
    // NOCT_STOP_REASON
    Step::Stop(c_api::noct_stop_due_c, 137),
    // NMESH_STOP_REASON
    Step::Stop(c_api::nmesh_stop_due_c, 186),
    // PREDICT_STOP_REASON
    Step::Stop(c_api::predict_stop_due_c, 101),
    // RDISP_STOP_REASON
    Step::Stop(c_api::rdisp_stop_due_c, 183),
    // RRADAR_STOP_REASON
    Step::Stop(c_api::rradar_stop_due_c, 230),
    // RSHOT_STOP_REASON
    Step::Stop(c_api::rshot_stop_due_c, 231),
    // RFOOT_STOP_REASON
    Step::Stop(c_api::rfoot_stop_due_c, 234),
    // RMID_STOP_REASON
    Step::Stop(c_api::rmid_tick_stop_due_c, 241),
    // OPRED_STOP_REASON
    Step::Stop(c_api::opred_stop_due_c, 184),
    // HITN_STOP_REASON
    Step::Stop(c_api::hitn_stop_due_c, 111),
    // PFIRE_STOP_REASON
    Step::Stop(c_api::pfire_stop_due_c, 112),
    // PATK_STOP_REASON
    Step::Stop(c_api::patk_stop_due_c, 240),
];

/// Publish the local player before removing foreign heads, under a single frame-thread check.
extern "C" fn refresh_and_sweep() {
    c_api::hown_judge_refresh_c();
    c_api::hown_sweep_c();
}

/// Stop rows whose condition does the module's per-step work (the step clock, the FP environment, the area
/// jobs' release), not only a check: cut 4 (checks_split) runs them on every step.
fn works(due: extern "C" fn() -> i32) -> bool {
    type Due = extern "C" fn() -> i32;
    let rows: [Due; 3] = [c_api::sclock_stop_due_c, c_api::fpenv_stop_due_c, c_api::areaj_stop_due_c];
    rows.iter().any(|&row| core::ptr::fn_addr_eq(due, row))
}

/// Cut 4 (checks_split): a step whose checks are strided out runs only the block's working rows (the calls,
/// the conditional calls and the working stop rows), in order; true when one stopped.
pub fn work_only(steps: &[Step]) -> bool {
    for step in steps {
        match *step {
            Step::Stop(due, reason) if works(due) => {
                if due() != 0 {
                    stops_finish::finish(reason);
                    return true;
                }
            }
            Step::Call(call) => call(),
            Step::When(due, call) => {
                if due() != 0 {
                    call();
                }
            }
            _ => {}
        }
    }
    false
}

/// Runs one block in order: true when a row stopped the gate (or deferred its stop): the frame hook then
/// runs X4's frame once and returns.
pub fn stopped(steps: &[Step]) -> bool {
    for step in steps {
        match *step {
            Step::Stop(due, reason) => {
                if due() != 0 {
                    stops_finish::finish(reason);
                    return true;
                }
            }
            Step::StopBy(due, reason) => {
                if due() != 0 {
                    stops_finish::finish(reason());
                    return true;
                }
            }
            Step::Deferred(due, deferred, reason) => {
                if due() != 0 {
                    if deferred() == 0 {
                        stops_finish::finish(reason());
                    }
                    return true;
                }
            }
            Step::Call(call) => call(),
            Step::When(due, call) => {
                if due() != 0 {
                    call();
                }
            }
        }
    }
    false
}
