//! One object's attention level from every view point: X4's own compute_attention (slot 703) runs once per view
//! point while our shadow universe, whose player is that view point and which has no cameras, is shown to X4's
//! code; the highest level wins, as X4's own rules combine viewers.
use x4::c::c_int;
use x4::own_trim::{self, WALKS};
use x4::patch::Word;
use x4::{Address, Component, Ordering};

use super::c_api;
use super::changes_log;
use super::kept_end;
use super::neighbours;
use super::objects_filter;
use super::state::STATE;
use super::types::*;
use x4::data::Universe;
use x4::handle::AttentionRule;

use crate::perf::sector_owner::highways;

/// X4's call of compute_attention (slot 703) from SetAttention, redirected here (C's view_attention).
/// Any thread (X4 computes levels while loading too); X4 calls back into it from inside an evaluation.
pub fn attention_hook(object: Option<Component>) -> c_int {
    // Read before the lock, as C reads the object's function before it enters.
    let rule =
        object.and_then(Component::compute_attention_fn).expect("compute_attention of the object X4 passed");
    kept_end::question_start();
    let level = STATE.lock.with(|| {
        if !x4::gate::on_frame_thread() {
            STATE.arming.foreign.fetch_add(1, Ordering::SeqCst);
        }
        attention_answer(rule, object)
    });
    if let Some(object) = object {
        crate::perf::sector_owner::attention::worked_out(object, level);
    }
    level
}

/// One evaluation under the lock: the filters first, then the view points; 'observe' also computes X4's own level,
/// counts a difference and answers with X4's own.
pub fn attention_answer(rule: AttentionRule, object: Option<Component>) -> c_int {
    let universe = Universe::live();
    if STATE.depth.get() == 0 {
        // The live universe between evaluations.
        universe_word().store_address(address_of_universe(universe));
    }
    if STATE.active.load(Ordering::SeqCst) == 0 {
        return rule(object);
    }
    frame_counts_start();
    STATE.counts.calls.bump();
    STATE.counts.frame_calls.bump();
    if let Some(kept) = neighbours::neighbour_noted(object) {
        return kept_end::question_kept(object, kept);
    }
    let filtered = STATE.trigger_mode.get() != FilterMode::OFF;
    let rows = STATE.rows_armed.is_set();
    // One short walk answers the row and the filter; else each walks the stack for itself.
    let asker =
        ((filtered || rows) && own_trim::on(WALKS) && !x4::gate::loading()).then(changes_log::asker_read);
    match asker {
        Some((trigger, caller)) if rows => changes_log::callers_count(trigger, caller),
        None if rows => changes_log::caller_log(),
        _ => {}
    }
    if filtered && !x4::gate::loading() {
        let asked = asker.map_or_else(changes_log::trigger_get, |(trigger, _)| trigger);
        if own_trim::compares(WALKS) {
            own_trim::compared(WALKS, changes_log::asker_read().0 == asked);
        }
        let trigger = objects_filter::trigger_find(asked);
        if let Some(kept) = objects_filter::trigger_filter(object, trigger) {
            return kept_end::question_kept(object, kept);
        }
    }
    if STATE.ui_mode.get() != FilterMode::OFF
        && !x4::gate::loading()
        && let Some(kept) = objects_filter::ui_filter(object)
    {
        return kept_end::question_kept(object, kept);
    }
    let evaluated = attention_compute(rule, object);
    let mut result = evaluated;
    let mut camera = -1;
    if STATE.mode.get() == Mode::OBSERVE {
        camera = level_seen_by_camera(rule, object, universe);
        if camera != evaluated {
            difference_count();
        }
        result = camera;
    }
    if STATE.rows_armed.is_set() {
        changes_log::row_log(object, evaluated, camera);
    }
    let bucket = if (0..LEVELS as c_int).contains(&result) { result as usize } else { 0 };
    STATE.counts.frame_levels.bump_at(bucket);
    result
}

/// The highest level any view point gives `object` (before the first latch: the live player object), then the
/// phantom players' ships; when no point counts, X4's level with nobody as the player. On a highway that lies in no sector
/// only those who fly there count, when the PCs share the sectors: see `highways`.
pub fn attention_compute(rule: AttentionRule, object: Option<Component>) -> c_int {
    let saved_universe = universe_word().address();
    let saved_player = shadow_player_word().address();
    let (points, count) = viewpoints_get();
    let mut best = 0;
    let mut counted = 0u32;
    let least = highways::least(object);
    STATE.depth.bump();
    if c_api::cutscene_cameras_shown() != 0 {
        // The shadow record's cutscene cameras, found again by their IDs.
        c_api::cutscene_anchors_place();
    }
    universe_word().store_address(shadow_record());
    for (index, &point) in points.iter().enumerate().take(count) {
        if least.is_some() && !highways::looks_there(STATE.slots.at(index).into()) {
            continue;
        }
        best = best.max(level_from_point(point, rule, object));
        counted += 1;
    }
    // The phantom players' ships; the count and each ship's ID are read at every pass, as C reads them.
    let mut index = 0;
    while STATE.latched.get() != 0 && index < STATE.phantom_ships.count.get() as usize {
        let ship = STATE.phantom_ships.ships.at(index);
        // A ship gone since the latch holds another runtime ID (or none).
        if ship.and_then(Component::runtime_id) == Some(STATE.phantom_ships.ids.at(index)) {
            best = best.max(level_from_point(ship, rule, object));
            counted += 1;
        }
        index += 1;
    }
    if counted == 0 && !least.is_some_and(|least| least.is_highway) {
        best = level_seen_from(None, rule, object);
    }
    best = least.map_or(best, |least| least.with(best));
    STATE.depth.drop_one();
    shadow_player_word().store_address(saved_player);
    universe_word().store_address(saved_universe);
    best
}

/// The view points an evaluation uses: the latched ones, or before the first latch the live player object.
fn viewpoints_get() -> ([Option<Component>; POINTS_MAX], usize) {
    if STATE.latched.get() != 0 {
        return (STATE.points.load(), STATE.count.get() as usize);
    }
    let mut points = [None; POINTS_MAX];
    let live = Universe::live().and_then(Universe::player);
    if live.is_some() {
        points[0] = live;
        return (points, 1);
    }
    (points, 0)
}

/// The level one view point gives the object: X4's own, and never below the floor for the view point itself.
fn level_from_point(point: Option<Component>, rule: AttentionRule, object: Option<Component>) -> c_int {
    let level = level_seen_from(point, rule, object);
    if point == object && level < POINT_FLOOR {
        STATE.point_floors.bump();
        return POINT_FLOOR;
    }
    level
}

/// X4's own level of the object with `viewer` as the shadow universe's player (None: nobody).
fn level_seen_from(viewer: Option<Component>, rule: AttentionRule, object: Option<Component>) -> c_int {
    shadow_player_word().store_address(address_of(viewer));
    universe_word().store_address(shadow_record());
    let level = rule(object);
    STATE.counts.evaluations.bump();
    STATE.counts.frame_evaluations.bump();
    level
}

/// X4's own level of the object with the live universe and its cameras shown ('observe').
fn level_seen_by_camera(rule: AttentionRule, object: Option<Component>, universe: Option<Universe>) -> c_int {
    let saved = universe_word().address();
    universe_word().store_address(address_of_universe(universe));
    let level = rule(object);
    universe_word().store_address(saved);
    level
}

/// Counts a result that differs from X4's own ('observe').
fn difference_count() {
    STATE.counts.differ.bump();
    STATE.counts.frame_differ.bump();
    if STATE.counts.first_differ.get() == 0 {
        STATE.counts.first_differ.set(x4::gate::tick());
    }
}

/// A new step: this step's counters start at zero (C's view_roll).
pub fn frame_counts_start() {
    let tick = x4::gate::tick();
    if STATE.tick.get() == tick {
        return;
    }
    STATE.tick.set(tick);
    STATE.counts.frame_calls.set(0);
    STATE.counts.frame_evaluations.set(0);
    STATE.counts.frame_differ.set(0);
    STATE.counts.frame_levels.fill(0);
}

/// The page's word the 20 rewritten universe loads read.
pub fn universe_word() -> Word {
    page().word::<PAGE_UNIVERSE>()
}

/// The shadow record's player word.
pub fn shadow_player_word() -> Word {
    page().word::<{ PAGE_SHADOW + x4::data::universe::PLAYER.offset }>()
}

/// The shadow universe record's address (what the universe word holds during an evaluation).
pub fn shadow_record() -> Address {
    page().address_at::<PAGE_SHADOW>()
}

/// Our page; the hook is only installed once it exists.
fn page() -> x4::patch::OwnPage<PAGE_SIZE> {
    STATE.page.get().expect("view points page")
}

/// A component's address as a word holds it (0: none).
pub fn address_of(component: Option<Component>) -> Address {
    component.map_or(Address::new(0), Address::of)
}

/// The universe's address as a word holds it (0: none).
pub fn address_of_universe(universe: Option<Universe>) -> Address {
    universe.map_or(Address::new(0), Universe::address)
}
