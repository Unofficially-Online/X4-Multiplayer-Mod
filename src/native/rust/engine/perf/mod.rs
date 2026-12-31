//! Performance work of the perf lanes (RESHAPE\PERF-GOAL.md): new Rust modules that reach X4 through existing seams.
//! A module of this folder is `pub mod <name>;` below, its files in `<name>/` (docs/NATIVE-RUST.md).
//! Standalone 60 Hz modules live in the sibling `perf_engine` crate (reached through `x4::perf_hooks`).

// Modules (one line each, sorted).
pub(crate) mod ab;
pub(crate) mod background;
pub(crate) mod bank_writer;
pub(crate) mod bubble_remerge;
pub mod camera_guard;
mod clear_line;
pub mod dead_listeners;
pub(crate) mod env_pool;
mod entries;
pub(crate) mod fight_guns;
pub mod fight_move;
pub(crate) mod font_guard;
pub(crate) mod heap_search;
pub(crate) mod job_wake;
pub(crate) mod lane_ways;
pub(crate) mod m2_bypasses;
pub(crate) mod m3_bypasses;
mod map_layers;
mod names_kept;
pub(crate) mod octree_store;
pub(crate) mod oos_stride;
pub(crate) mod orphans;
pub(crate) mod own_trim;
pub(crate) mod own_ui;
pub(crate) mod particles_beside;
pub(crate) mod path_tidy;
pub mod picture;
pub(crate) mod pipe_anim;
pub(crate) mod pipe_checks;
pub(crate) mod pipe_copy;
pub mod pipe_events;
pub(crate) mod pipe_far;
pub(crate) mod pipe_hud;
pub(crate) mod pipe_line;
pub(crate) mod pipe_path;
pub(crate) mod pipe_sound;
pub(crate) mod pipe_walk;
pub mod pose_guard;
pub(crate) mod pres_hooks;
pub(crate) mod probe_helpers;
pub(crate) mod regions_due;
pub(crate) mod rows;
pub(crate) mod script_cuts;
pub(crate) mod shape_due;
pub(crate) mod space_guard;
pub(crate) mod stations;
pub(crate) mod step_breakdown;
pub(crate) mod switches;
pub(crate) mod trade_search;
pub(crate) mod v3_cuts;
pub(crate) mod v3_faction_picture;
pub(crate) mod v3_probe;
pub(crate) mod v3_register;
pub(crate) mod v3_scripts;
pub(crate) mod v4_menu;
pub(crate) mod walk_root;
mod way_pools;

/// Advance per-step performance bypasses (`m2_bypasses`, `m3_bypasses`, `oos_stride`, `bubble_remerge`)
/// on the frame thread at the start of every gated simulation step once `boot_phase == 3`.
pub(crate) fn step_begin(tick: u64) {
    if tick == 0 || x4::gate::boot_phase() != 3 {
        return;
    }
    crate::determinism::creation::dead_objects::step_begin(tick); // before a script asks for anybody
    ab::step_begin(tick);
    space_guard::step_begin();
    pipe_checks::step_begin();
    v3_cuts::step_begin(); // before own_trim, which asks it for its parts
    own_trim::step_begin();
    pipe_line::step_begin(tick);
    pipe_anim::step_begin();
    pipe_walk::step_begin();
    v3_probe::step_begin();
    script_cuts::step_begin();
    step_breakdown::begin_step(tick);
    pipe_events::step_begin(tick);
    trade_search::step_begin(tick);
    path_tidy::step_begin(tick);
    particles_beside::step_begin(tick);
    job_wake::step_begin(tick);
    fight_guns::step_begin();
    v3_register::step_begin();
    regions_due::step_begin(tick);
    v4_menu::step_begin();
    heap_search::step_begin();
    shape_due::step_begin();
    lane_ways::step_begin();
    way_pools::step_begin();
    clear_line::step_begin();
    names_kept::step_begin(tick);
    map_layers::step_begin();
    crate::determinism::random::wake_spot::step_begin();
    crate::determinism::scripts::offer_order::step_begin();
    crate::determinism::scripts::person_size::step_begin();
    crate::presentation::ui::replay::talk_menus::step_begin();
    crate::determinism::physics::ray_ties::step_begin();
    crate::determinism::creation::own_numbers::step_begin();
    crate::determinism::creation::sign_order::step_begin();
    bank_writer::chain::step_begin(tick);
    crate::players::factions::company_accounts::search_watch::step_begin();
    crate::players::factions::company_accounts::yards::step_begin();
    crate::determinism::navigation::copy_counts::step_begin();
    crate::determinism::navigation::course_stays::step_begin();
    crate::determinism::navigation::observe_speed::step_begin();
    crate::determinism::navigation::left_leader::step_begin(); // after v3_register: they share X4's order calls
    crate::determinism::scripts::radar::target_asks::step_begin();
    crate::determinism::flight::place_boxes::step_begin();
    crate::players::on_foot::person_door::step_begin();
    crate::determinism::attention::plot_traffic::step_begin();
    crate::determinism::attention::traffic_tells::step_begin();
    crate::determinism::scripts::ai_timers::step_begin(tick);
    crate::presentation::ui::scan_long::finds::step_begin(tick);
    if m2_bypasses::requested() {
        let _ = m2_bypasses::ensure_installed();
    }
    fight_move::step_begin(tick); // after m2_bypasses: both check X4's bytes at Weapon::Move
    if m3_bypasses::requested() {
        let _ = m3_bypasses::ensure_installed();
        m3_bypasses::on_step(tick);
    }
    if oos_stride::requested() {
        let _ = oos_stride::ensure_installed();
        oos_stride::on_step(tick);
    }
    if bubble_remerge::requested() {
        let _ = bubble_remerge::ensure_installed();
        bubble_remerge::on_step(
            tick,
            x4::perf_hooks::satt_is_split(),
            x4::perf_hooks::satt_merges_this_tick(),
        );
    }
    pose_guard::step_begin(); // whoever works in this step: a player's lists are locked for every thread
}

/// Put back the sites the perf modules own at the gate's stop; false when any site stays armed.
pub(crate) fn restore() -> bool {
    let mut ok = fight_move::restore();
    pose_guard::after_stop(); // stays in X4: its own threads run beside the frame again
    ok &= camera_guard::restore();
    ok &= font_guard::restore();
    ok &= space_guard::restore();
    ok &= env_pool::restore();
    ok &= own_ui::restore();
    ok &= pipe_copy::restore();
    ok &= pipe_events::restore();
    ok &= pipe_hud::restore();
    ok &= crate::players::factions::players_property::restore();
    ok &= crate::players::factions::company_books::restore();
    ok &= crate::players::factions::account_door::restore();
    crate::players::slots::ship_lost::lift();
    ok &= crate::determinism::creation::dead_objects::restore();
    ok &= pipe_anim::restore(); // its entry first, then the helper it hands to
    pipe_sound::restore();
    ok &= pipe_line::restore();
    ok &= pipe_walk::restore();
    ok &= v3_register::restore();
    ok &= v4_menu::restore();
    ok &= heap_search::restore();
    ok &= shape_due::restore();
    ok &= lane_ways::restore();
    ok &= way_pools::restore();
    ok &= clear_line::restore();
    ok &= names_kept::restore();
    ok &= map_layers::restore();
    ok &= crate::determinism::random::wake_spot::restore();
    ok &= crate::determinism::scripts::offer_order::restore();
    ok &= crate::determinism::scripts::person_size::restore();
    ok &= crate::presentation::ui::replay::talk_menus::restore();
    ok &= crate::determinism::physics::ray_ties::restore();
    ok &= crate::determinism::creation::own_numbers::restore();
    ok &= crate::determinism::creation::sign_order::restore();
    ok &= crate::players::factions::company_accounts::search_watch::restore();
    ok &= crate::determinism::navigation::copy_counts::restore();
    ok &= crate::determinism::navigation::course_stays::restore();
    ok &= crate::determinism::navigation::observe_speed::restore();
    ok &= crate::determinism::navigation::left_leader::restore();
    ok &= crate::determinism::scripts::radar::target_asks::restore();
    ok &= crate::determinism::flight::place_boxes::restore();
    ok &= crate::players::on_foot::person_door::restore();
    ok &= crate::determinism::attention::plot_traffic::restore();
    crate::determinism::attention::traffic_tells::restore();
    ok &= crate::presentation::ui::scan_long::finds::restore();
    pipe_far::lists::restore();
    ok &= m2_bypasses::restore();
    ok &= m3_bypasses::restore();
    ok &= trade_search::restore();
    ok &= path_tidy::restore();
    ok &= particles_beside::restore();
    ok &= oos_stride::restore();
    ok &= bubble_remerge::restore();
    ok &= pres_hooks::restore();
    ok &= fight_guns::restore();
    ok &= job_wake::restore();
    ok &= walk_root::restore();
    ok &= x4::perf_hooks::restore_all();
    ok
}
