//! The active mission per slot: slot k's scopes run on slot k's, client k's presentation scope shows it. A course
//! a client plotted is its presentation only; the simulation keeps its own. Another player's mission is never
//! slot k's active one (X4's manager picks the next mission of its list when one ends: such a change is refused).
use x4::data::{cue, mission_entry, mission_manager, script};
use x4::{Address, lockstep};

use super::active_set::active_of;
use super::c_api::{self, MISSION_ENTRY_BYTES, MODULE_NAME_BYTES, sample_into, sample_u32, sample_u64};
use super::owners_find::slot_of;
use super::state::{STATE, count};
use super::types::{MISSIONS_MAX, SLOTS_U32, VECTOR_END};

/// The manager's missions vector as (begin, entries); None when unreadable or malformed.
pub(super) fn missions_of(m: Address) -> Option<(Address, usize)> {
    let begin = sample_u64(m.offset(mission_manager::MISSIONS))?;
    let end = sample_u64(m.offset(mission_manager::MISSIONS + VECTOR_END))?;
    if begin == 0 || end < begin {
        return None;
    }
    Some((Address::new(begin as usize), (end - begin) as usize / MISSION_ENTRY_BYTES))
}

/// The ID of the mission at index i of the vector; None when unreadable.
pub(super) fn mission_id_at(begin: Address, i: usize) -> Option<u64> {
    sample_u64(begin.offset(i * MISSION_ENTRY_BYTES))
}

/// The manager's active mission becomes this ID with its index of now; an ID not in the vector is none
/// (mpp_active_put).
pub fn active_put(m: Address, id: u64) {
    let mut id = id;
    let mut index = 0u64;
    let mut found = false;
    if id != 0
        && let Some((begin, n)) = missions_of(m)
    {
        let n = if n > MISSIONS_MAX { 0 } else { n };
        for i in 0..n {
            let Some(at) = mission_id_at(begin, i) else {
                break;
            };
            if at == id {
                index = i as u64;
                found = true;
                break;
            }
        }
    }
    if id != 0 && !found {
        id = 0;
        count(&STATE.counts.active_gone);
    }
    m.offset(mission_manager::ACTIVE_ID).store_plain::<u64>(id);
    m.offset(mission_manager::ACTIVE_INDEX).store_plain::<u64>(index);
}

/// Where the manager's missions vector holds a mission with this ID (mpp_mission_index).
fn mission_index(m: Address, id: u64) -> Option<usize> {
    if id == 0 {
        return None;
    }
    let (begin, n) = missions_of(m).filter(|&(_, n)| n <= MISSIONS_MAX)?;
    for i in 0..n {
        if mission_id_at(begin, i)? == id {
            return Some(i);
        }
    }
    None
}

/// The manager's missions vector holds a mission with this ID (mpp_mission_present).
pub fn mission_present(m: Address, id: u64) -> bool {
    mission_index(m, id).is_some()
}

/// This MD cue is of the script module with this name (its definition's module, or the cue itself for static
/// cues whose definition field is 0) (mpp_cue_of_module).
pub fn cue_of_module(cue_at: Address, module_name: &[u8]) -> bool {
    if cue_at.is_null() {
        return false;
    }
    let Some(raw_def) = cue_at.offset(cue::DEFINITION).read::<u64>() else {
        return false;
    };
    let definition = if raw_def != 0 { raw_def as usize } else { cue_at.value() };
    let module = match Address::new(definition).offset(cue::MD_SCRIPT).read::<u64>() {
        Some(module) if module != 0 => module,
        _ => return false,
    };
    let mut name = [0u8; MODULE_NAME_BYTES];
    if c_api::npc_string_at((module as usize).wrapping_add(script::MD_SCRIPT_NAME), &mut name) == 0 {
        return false;
    }
    let n = name.iter().position(|&b| b == 0).unwrap_or(MODULE_NAME_BYTES);
    &name[..n] == module_name
}

/// What a presentation scope in which X4's Guidance script ran may keep as slot k's active mission: none, a mission
/// slot k owns, or one of the Guidance script's own that nobody owns (mpp_active_own).
pub fn active_own(k: u32, id: u64) -> bool {
    if id == 0 {
        return true;
    }
    if let Some(test) = STATE.active_own_test.get() {
        return test(k, id) != 0;
    }
    let cue_at = c_api::mission_cue(id);
    if cue_at.is_null() {
        return false;
    }
    let owner = slot_of(cue_at);
    owner == k || (owner == 0 && cue_of_module(cue_at, b"Guidance"))
}

/// A course has a Guidance cue with no slot assigned to it.
pub fn is_course(id: u64) -> bool {
    if id == 0 {
        return false;
    }
    if let Some(test) = STATE.course_test.get() {
        return test(id) != 0;
    }
    let cue = c_api::mission_cue(id);
    !cue.is_null() && slot_of(cue) == 0 && cue_of_module(cue, b"Guidance")
}

/// The slot owning the mission with this ID, 0 nobody (tests may answer) (mpp_mission_owner).
pub fn mission_owner(id: u64) -> u32 {
    if id == 0 {
        return 0;
    }
    if let Some(test) = STATE.mission_owner_test.get() {
        return test(id);
    }
    if STATE.count.get() != 0 || STATE.first_count.get() != 0 { slot_of(c_api::mission_cue(id)) } else { 0 }
}

/// What every PC has to know alike of the missions of the player in `slot` and of those that are nobody's: how many there
/// are, and one number made of their reward, their step and its progress. None: they cannot be read.
pub(crate) fn missions_look(slot: u32) -> Option<(u32, u64)> {
    let manager = c_api::mission_manager();
    if manager.is_null() {
        return None;
    }
    let (begin, count) = missions_of(manager).unwrap_or((Address::NULL, 0));
    if count > MISSIONS_MAX {
        return None;
    }
    let (mut many, mut all) = (0, 0);
    for at in (0..count).map(|i| begin.offset(i * MISSION_ENTRY_BYTES)) {
        if [0, slot].contains(&mission_owner(sample_u64(at)?)) {
            let step = sample_u32(at.offset(mission_entry::proposed::BRIEFING_STEP))?;
            let [reward, progress] = [mission_entry::proposed::REWARD, mission_entry::proposed::PROGRESS]
                .map(|field| sample_u64(at.offset(field)));
            many += 1;
            all = with_mission(all, [reward?, u64::from(step), progress?]);
        }
    }
    Some((many, all))
}

/// The number `all` with one mission more, in whatever order they come: a joiner's list may have another one.
fn with_mission(all: u64, mission: [u64; 3]) -> u64 {
    all.wrapping_add(mission.iter().fold(1, |own, &word| lockstep::mix(own ^ word)))
}

/// Another slot's mission (mpp_active_foreign).
pub fn active_foreign(k: u32, id: u64) -> bool {
    let owner = mission_owner(id);
    owner != 0 && owner != k
}

/// What slot k keeps when its frame or scope left `now` as the active mission after it had `was`
/// (mpp_active_keep).
pub fn active_keep(m: Address, k: u32, was: u64, now: u64) -> u64 {
    if now == was {
        return now;
    }
    if is_course(now) {
        count(&STATE.counts.active_courses);
        let keep = was != 0 && mission_present(m, was) && !active_foreign(k, was) && !is_course(was);
        return if keep { was } else { 0 };
    }
    if !active_foreign(k, now) {
        return now;
    }
    count(&STATE.counts.active_refused);
    if was != 0 && mission_present(m, was) && !active_foreign(k, was) { was } else { 0 }
}

/// Offset of the mission entry's guidance record (`mission_entry::GUIDANCE_RECORD`, valid when `u32[+0] != 0`).
const MISSION_GUIDANCE_RECORD_OFF: usize = 0x420;

/// Resolve `entry + 0x420` if `entry` is non-null and its guidance validity word is non-zero, else `0`.
fn valid_guidance_record(entry: Address) -> u64 {
    if entry.is_null() {
        return 0;
    }
    let rec = entry.offset(MISSION_GUIDANCE_RECORD_OFF);
    if rec.read::<u32>().unwrap_or(0) != 0 { rec.value() as u64 } else { 0 }
}

/// Read-only lookup of Client `slot`'s displayed active mission guidance record (`entry + 0x420`, or `0`).
pub(crate) fn display_guidance_record(slot: u32) -> u64 {
    if c_api::armed() == 0 || !(2..=SLOTS_U32).contains(&slot) {
        return 0;
    }
    let m = c_api::mission_manager();
    if m.is_null() {
        return 0;
    }
    let s = slot as usize;
    let course = STATE.course.at(s);
    let active = STATE.active.at(s);
    let id = if course != 0 && STATE.course_base.at(s) == active && mission_present(m, course) {
        course
    } else {
        active
    };
    if id == 0 {
        return 0;
    }
    let Some((begin, n)) = missions_of(m) else {
        return 0;
    };
    if n > MISSIONS_MAX {
        return 0;
    }
    for i in 0..n {
        if mission_id_at(begin, i) == Some(id) {
            return valid_guidance_record(begin.offset(i * MISSION_ENTRY_BYTES));
        }
    }
    0
}

/// Read only: the active mission slot k's player has on this client, its own course on client k first, as an entry of the
/// manager's list. None: there is none, or it cannot be read.
pub(crate) fn shown_entry(k: u32) -> Option<Address> {
    let mut active = 0;
    if !active_of(k, &mut active) {
        return None;
    }
    let (m, s) = (c_api::mission_manager(), k as usize);
    let course = STATE.course.at(s);
    let is_course = course != 0 && STATE.course_base.at(s) == active && mission_present(m, course);
    let index = mission_index(m, if is_course { course } else { active })?;
    missions_of(m).map(|(begin, _)| begin.offset(index * MISSION_ENTRY_BYTES))
}

/// Stock X4 `MissionManager` active guidance record lookup matching `0x775fe0..0x776016` (`0` when none).
pub(crate) fn active_guidance_record() -> u64 {
    let m = c_api::mission_manager();
    if m.is_null() || sample_u64(m.offset(mission_manager::ACTIVE_ID)).unwrap_or(0) == 0 {
        return 0;
    }
    let Some(index) = sample_u64(m.offset(mission_manager::ACTIVE_INDEX)) else {
        return 0;
    };
    let Some(begin) = sample_u64(m.offset(mission_manager::MISSIONS)) else {
        return 0;
    };
    let entry = begin.wrapping_add(index.wrapping_mul(MISSION_ENTRY_BYTES as u64));
    valid_guidance_record(Address::new(entry as usize))
}

/// What slot s's player sees as its active mission on this client: its course while that is valid, else the
/// simulation's (mpp_display).
pub fn display(m: Address, s: u32) -> u64 {
    let s = s as usize;
    let course = STATE.course.at(s);
    if course != 0 {
        if STATE.course_base.at(s) == STATE.active.at(s) && mission_present(m, course) {
            return course;
        }
        STATE.course.set_at(s, 0); // the simulation moved slot s on, or the course is gone
    }
    STATE.active.at(s)
}

/// What slot s's scope left while the Guidance script ran: that player's course when it is its own, else refused
/// (the course stays while it is there) (mpp_course_keep).
pub fn course_keep(m: Address, s: u32, now: u64) {
    let i = s as usize;
    if active_own(s, now) {
        STATE.course.set_at(i, if now == STATE.active.at(i) { 0 } else { now });
        STATE.course_base.set_at(i, STATE.active.at(i));
        count(&STATE.counts.active_guidance);
    } else {
        if !mission_present(m, STATE.course.at(i)) {
            STATE.course.set_at(i, 0);
        }
        count(&STATE.counts.active_guidance_refused);
    }
}

/// X4 leaves a course alone when another mission goes: that mission was not the active one. Here it was, in the
/// simulation, and X4 then takes the mission that was active before it, or none: the course goes on over it. A mission
/// made in the same frame takes the place from the course, as in X4: X4 appends new missions, so it stands behind
/// those of the frame's beginning. `now` is the active mission and its index, `before` the missions at that beginning.
fn course_goes_on(now: u64, index: Option<usize>, before: usize) -> bool {
    now == 0 || index.is_some_and(|i| i + 1 < before)
}

/// A frame or scope of slot k's simulation begins: the missions of now, 0 without a course (mpp_course_look).
pub fn course_look(m: Address, k: u32) {
    let k = k as usize;
    let n = if STATE.course.at(k) != 0 { missions_of(m).map_or(0, |(_, n)| n) } else { 0 };
    STATE.course_missions.set_at(k, n as u64);
}

/// Slot k's simulation has this active mission from now on, and its course goes on over it or not. The HUD has heard
/// X4's change: the probe's hud_mission has it look again when course_kept rose (mpp_active_move).
pub fn active_move(m: Address, k: u32, now: u64) {
    let k = k as usize;
    let was = STATE.active.at(k);
    STATE.active.set_at(k, now);
    if was == 0
        || now == was
        || STATE.course.at(k) == 0
        || STATE.course_base.at(k) != was
        || mission_present(m, was)
        || !course_goes_on(now, mission_index(m, now), STATE.course_missions.at(k) as usize)
    {
        return;
    }
    STATE.course_base.set_at(k, now);
    count(&STATE.counts.course_kept);
}

/// The manager and its active mission ID now; None when there is no manager or it is unreadable.
pub fn manager_now() -> Option<(Address, u64)> {
    let m = c_api::mission_manager();
    if m.is_null() {
        return None;
    }
    sample_u64(m.offset(mission_manager::ACTIVE_ID)).map(|now| (m, now))
}

/// A scope of slot k opens: the simulation's (presentation false) runs on slot k's active mission alone; client k's
/// presentation shows this client's own course instead while that is valid (mpp_active_enter).
pub fn active_enter(k: u32, presentation: bool) {
    if c_api::armed() == 0 || !(2..=SLOTS_U32).contains(&k) || STATE.active_open.get() != 0 {
        return;
    }
    let Some((m, now)) = manager_now() else {
        return;
    };
    let id = if presentation { display(m, k) } else { STATE.active.at(k as usize) };
    STATE.active_saved.set(now);
    active_put(m, id);
    STATE.active_open.set(k);
    STATE.active_pres.set(i32::from(presentation));
    count(&STATE.counts.active_swaps);
    STATE.active_presented.set(0);
    sample_into(m.offset(mission_manager::ACTIVE_ID), &STATE.active_presented);
    STATE.active_guidance_at.set(c_api::guidance_frames());
    if !presentation {
        course_look(m, k);
    }
}

/// A scope of slot k closes: keep (the simulation's) keeps what it left; a presentation scope keeps nothing but
/// what the Guidance script left becomes this client's course (mpp_active_leave).
pub fn active_leave(k: u32, keep: bool) {
    if k == 0 || STATE.active_open.get() != k {
        return;
    }
    STATE.active_open.set(0);
    STATE.active_pres.set(0);
    let Some((m, now)) = manager_now() else {
        return;
    };
    let shown = STATE.active_presented.get();
    if keep {
        active_move(m, k, active_keep(m, k, STATE.active.at(k as usize), now));
    } else if now != shown && c_api::guidance_frames() != STATE.active_guidance_at.get() {
        course_keep(m, k, now);
    } else {
        STATE.active_shown_id.set(shown);
        count(&STATE.counts.active_shown);
        if now != shown && !(shown != 0 && now == 0) {
            count(&STATE.counts.active_shown_changed);
        }
    }
    active_put(m, STATE.active_saved.get());
}

/// Pure ownership decision for `U::Mission::NotifyRemoved` (Bug 1: suppress another slot's banner).
pub(crate) fn should_show_remove_notify(
    armed: bool,
    own_slot: u32,
    mission_owner: u32,
    show_slot: u32,
) -> bool {
    if !armed || own_slot == 0 || own_slot > SLOTS_U32 {
        return true;
    }
    let owner = if mission_owner != 0 { mission_owner } else { show_slot };
    owner == 0 || owner == own_slot
}

/// True when `U::Mission::NotifyRemoved` should show its HUD banner on this client (`mpp_remove_notify_keep`).
pub fn remove_notify_keep(mission: Address) -> bool {
    let armed = c_api::armed() != 0;
    let own = if let Some(test) = STATE.local_slot_test.get() { test() } else { c_api::stats_slot() };
    let owner = if !mission.is_null() {
        sample_u64(mission).filter(|&id| id != 0).map_or(0, mission_owner)
    } else {
        0
    };
    let show = if owner != 0 { 0 } else { super::frames_resolve::show_slot() };
    should_show_remove_notify(armed, own, owner, show)
}

#[cfg(test)]
mod tests {
    use super::{course_goes_on, should_show_remove_notify, with_mission};

    /// The number does not ask for the order; another reward, step or progress makes another one, and so does a second
    /// mission like the first.
    #[test]
    fn the_missions_number_knows_each_of_them() {
        let of = |all: &[[u64; 3]]| all.iter().fold(0, |all, &own| with_mission(all, own));
        let [one, two] = [[5_000, 1, 0], [90_000, 3, 7]];
        assert_eq!(of(&[one, two]), of(&[two, one]));
        for other in [[90_001, 3, 7], [90_000, 4, 7], [90_000, 3, 8], [3, 90_000, 7]] {
            assert_ne!(of(&[one, two]), of(&[one, other]));
        }
        assert_ne!(of(&[one]), of(&[one, one]));
        assert_ne!(of(&[]), of(&[one]));
    }

    #[test]
    fn a_course_goes_on_when_the_mission_under_it_goes() {
        // Missions [A, M, course]: M goes and X4 takes none, or A, which was active before it.
        assert!(course_goes_on(0, None, 3));
        assert!(course_goes_on(0xa, Some(0), 3));
        // [A, course, N]: N was made in the same frame, before M went or behind it; it takes the place.
        assert!(!course_goes_on(0xb, Some(2), 3));
        // Not in the list, or the beginning was not seen: X4's choice is shown, as before.
        assert!(!course_goes_on(0xa, None, 3));
        assert!(!course_goes_on(0xa, Some(0), 0));
    }

    #[test]
    fn remove_notify_filters_foreign_owned_and_upkeep_missions() {
        // Client 2's upkeep mission (owner=2) completes: suppressed on Client 1, shown on Client 2.
        assert!(!should_show_remove_notify(true, 1, 2, 2));
        assert!(should_show_remove_notify(true, 2, 2, 2));
        // Even if the removal runs from an unowned frame (show_slot=0), mission_owner=2 still suppresses on P1.
        assert!(!should_show_remove_notify(true, 1, 2, 0));
        assert!(should_show_remove_notify(true, 2, 2, 0));
        // If mission_owner is 0 (already pruned), fallback to show_slot=2 still suppresses on P1.
        assert!(!should_show_remove_notify(true, 1, 0, 2));
        assert!(should_show_remove_notify(true, 2, 0, 2));
        // Client 1's own mission (owner=1): shown on Client 1, suppressed on Client 2.
        assert!(should_show_remove_notify(true, 1, 1, 1));
        assert!(!should_show_remove_notify(true, 2, 1, 1));
        // Shared unowned coop mission (owner=0, show_slot=0): shown on every client.
        assert!(should_show_remove_notify(true, 1, 0, 0));
        assert!(should_show_remove_notify(true, 2, 0, 0));
        // Unarmed or single-player (own_slot=0): never suppressed.
        assert!(should_show_remove_notify(false, 1, 2, 2));
        assert!(should_show_remove_notify(true, 0, 2, 2));
    }
}
