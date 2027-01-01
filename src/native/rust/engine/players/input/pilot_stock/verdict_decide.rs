//! Which ids ride the record, run on this client only or are refused (C: pilot_stock/verdict.h), per slot, and
//! whether a record is one a slot may carry.
use super::c_api::{
    FAMILY_AUTOPILOT, FAMILY_DOCK, FAMILY_FLIGHT, FAMILY_QUEUE, FAMILY_TARGET, FAMILY_TRAVEL, FAMILY_WEAPONS,
    FOOT_REFUSE_ID, FOOT_SPLIT_ID, FOOT_WALK_ID, aim_armed, comm_on, families, foot_armed, foot_id,
    foot_slots_armed, go_on, mfs_key_replayed, pcov_key_replayed, scan_long_armed, scan_mode_armed, scan_on,
    seta_armed, wing_on,
};
use super::state::STATE;
use super::types::{
    FLAG_AIM, KEY_AIM_ASSIST, KEY_AUTO_ROLL, KIND_ACTION, KIND_RANGE, KIND_SPACE, KIND_STATE, LOCAL, REFUSE,
    REPLAY, REPLAY_RANGE_COUNT, REPLAY_STATE_COUNT, Record,
};

/// The action ids that ride the record (pstk_replay_actions).
pub const REPLAY_ACTIONS: [u16; 6] = [0x7b, 0x12f, 0x131, 0xdd, 0x105, 0x148];
/// The state ids that ride the record (pstk_replay_states; PSTK_REPLAY_STATES).
pub const REPLAY_STATES: [u16; REPLAY_STATE_COUNT] = [
    2, 3, 4, 5, 6, 7, 8, 9, 0xd, 0xe, 0xf, 0x10, 0x11, 0x12, 0x13, 0x5a, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75,
    0x76, 0x77, 0x50, 0x85,
];
/// The range ids that ride the record (pstk_replay_ranges; PSTK_REPLAY_RANGES).
pub const REPLAY_RANGES: [u16; REPLAY_RANGE_COUNT] = [1, 2, 3, 4, 5, 6, 0xa];
/// The action ids refused while the session is live: pause, quicksave, quickload and the save and load menus
/// first, then the rest (pstk_refuse_actions).
pub const REFUSE_ACTIONS: [u16; 64] = [
    0x75, 0x82, 0x83, 0xa0, 0xa1, 0xe1, 0x130, 0xb3, 0x13f, 0xaf, 0xd3, 0x115, 0x133, 0x149, 0x157, 0x158,
    0x159, 0x15a, 0x15b, 0x15c, 0x15d, 0x15e, 0x15f, 0x160, 0x179, 0x17d, 0x122, 0x123, 0x8, 0x9, 0xa, 0xb,
    0x8b, 0x8c, 0x8d, 0x8e, 0x8f, 0x90, 0x91, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0x9b,
    0x9c, 0x9d, 0x9e, 0x141, 0x14a, 0x14b, 0x176, 0x147, 0x81, 0x16c, 0x16d, 0xd0, 0x142, 0x143, 0x107,
];
/// The state ids refused (pstk_refuse_states).
pub const REFUSE_STATES: [u16; 5] = [0x5b, 0x18, 0x19, 0x30, 0x31];
/// The range ids refused (pstk_refuse_ranges).
pub const REFUSE_RANGES: [u16; 4] = [0x11, 0x12, 0x13, 0x14];
/// Actions slots 2..N may not replay unless the UI replay's adapter acts on the slot's player: travel, long-range
/// scan, SETA (pstk_slot_refused_actions).
const SLOT_REFUSED_ACTIONS: [u16; 3] = [0x12f, 0x131, 0xe1];
/// The action id of the travel key.
const ACTION_TRAVEL: i32 = 0x12f;
/// The action id of the long-range scan key.
const ACTION_SCAN_LONG: i32 = 0x131;
/// The action id of the SETA key (TOGGLE_SETA_MODE).
pub const ACTION_SETA: i32 = 0xe1;

/// The action id of the comm key.
const ACTION_COMM: i32 = 0x81;
/// The teleport key on the player's target.
const ACTION_TELEPORT: i32 = 0x16c;
/// The open map's teleport key.
const ACTION_MAP_TELEPORT: i32 = 0x16d;

/// The flares', drones' and deploy keys (C: pstk_item_key).
fn item_key(id: i32) -> bool {
    id == 0x133 || id == 0x149 || (0x159..=0x15d).contains(&id)
}

/// The keys that put out the last item again (C: pstk_repeat_key).
fn repeat_key(id: i32) -> bool {
    (0x15e..=0x160).contains(&id)
}

/// The open map's own keys, whose script's calls a family of `fam` captures: the autopilot, travel mode, SETA, the
/// selected ship's last order; the guidance key 0x13f, whose course is this client's own (C: pstk_map_key).
fn map_key(id: i32, fam: u32) -> bool {
    match id {
        0xd0 | 0x13f => fam & FAMILY_AUTOPILOT != 0,
        0x142 => fam & FAMILY_TRAVEL != 0,
        0x143 => fam & FAMILY_TRAVEL != 0 && seta_armed(),
        0x107 => fam & FAMILY_QUEUE != 0,
        _ => false,
    }
}

/// Whether `id` is in `list` (C: pstk_listed).
pub fn listed(list: &[u16], id: i32) -> bool {
    list.iter().any(|&entry| i32::from(entry) == id)
}

/// The list verdict of one kind: replay, refuse or local.
fn list_verdict(replay: &[u16], refuse: &[u16], id: i32) -> u32 {
    if listed(replay, id) {
        REPLAY
    } else if listed(refuse, id) {
        REFUSE
    } else {
        LOCAL
    }
}

/// The verdict of the neighbours' rules before the lists (cutscene, cover, foot, the UI replay's families, scan
/// mode, SETA, the scan key); None when none decides (C: pstk_verdict's first half, in its order).
fn family_verdict(kind: u32, id: i32) -> Option<u32> {
    if mfs_key_replayed(kind, id) || pcov_key_replayed(kind, id) {
        return Some(REPLAY);
    }
    if foot_armed() {
        let f = foot_id(kind, id);
        if f == FOOT_WALK_ID || f == FOOT_SPLIT_ID {
            return Some(REPLAY);
        }
        if f == FOOT_REFUSE_ID {
            return Some(REFUSE);
        }
    }
    let fam = families();
    let action = kind == u32::from(KIND_ACTION);
    if kind == u32::from(KIND_STATE) && id == 0x5b && fam & FAMILY_TARGET != 0 {
        return Some(REPLAY);
    }
    if action && fam & FAMILY_DOCK != 0 && (id == 0xaf || id == 0xd3) {
        return Some(REPLAY);
    }
    if action
        && fam & FAMILY_WEAPONS != 0
        && ((0x8..=0xb).contains(&id) || (0x8b..=0x9e).contains(&id) || id == 0x141)
    {
        return Some(REPLAY);
    }
    if action && fam & FAMILY_AUTOPILOT != 0 && id == 0xb3 {
        return Some(LOCAL);
    }
    if action && id == 0x130 && scan_mode_armed() && fam & FAMILY_TRAVEL != 0 {
        return Some(REPLAY);
    }
    if action && id == ACTION_SETA && seta_armed() && fam & FAMILY_TRAVEL != 0 {
        return Some(REPLAY);
    }
    if action && id == 0x147 && scan_on() && fam & FAMILY_FLIGHT != 0 {
        return Some(LOCAL);
    }
    if action && item_key(id) && fam & FAMILY_FLIGHT != 0 {
        return Some(REPLAY);
    }
    if action && repeat_key(id) && fam & FAMILY_FLIGHT != 0 {
        return Some(LOCAL);
    }
    if action && matches!(id, 0x157 | 0x158) && wing_on() {
        return Some(LOCAL);
    }
    if action && id == ACTION_COMM && comm_on() {
        return Some(LOCAL);
    }
    if action && matches!(id, ACTION_TELEPORT | ACTION_MAP_TELEPORT) && go_on() {
        return Some(LOCAL);
    }
    if action && matches!(id, KEY_AUTO_ROLL | KEY_AIM_ASSIST) && STATE.own_options.get() != 0 {
        return Some(LOCAL);
    }
    if action && map_key(id, fam) {
        return Some(LOCAL);
    }
    None
}

/// Which way an id goes on this client: REPLAY, LOCAL or REFUSE (C: pstk_verdict).
pub fn verdict(kind: u32, id: i32) -> u32 {
    if let Some(v) = family_verdict(kind, id) {
        return v;
    }
    match kind {
        k if k == u32::from(KIND_ACTION) => list_verdict(&REPLAY_ACTIONS, &REFUSE_ACTIONS, id),
        k if k == u32::from(KIND_STATE) => list_verdict(&REPLAY_STATES, &REFUSE_STATES, id),
        k if k == u32::from(KIND_RANGE) => list_verdict(&REPLAY_RANGES, &REFUSE_RANGES, id),
        _ => LOCAL,
    }
}

/// The verdict for slot `slot`: slots 2..N walk only with the foot slots, and the MD activities only through the
/// UI replay's adapter (C: pstk_verdict_slot).
pub fn verdict_slot(kind: u32, id: i32, slot: u32) -> u32 {
    let v = verdict(kind, id);
    if slot >= 2 && v == REPLAY && foot_armed() && foot_id(kind, id) != 0 && !foot_slots_armed() {
        return REFUSE;
    }
    let travel = families() & FAMILY_TRAVEL != 0;
    if slot >= 2
        && v == REPLAY
        && kind == u32::from(KIND_ACTION)
        && listed(&SLOT_REFUSED_ACTIONS, id)
        && !(id == ACTION_TRAVEL && travel)
        && !(id == ACTION_SCAN_LONG && scan_long_armed() && travel)
        && !(id == ACTION_SETA && seta_armed() && travel)
    {
        return REFUSE;
    }
    v
}

/// Whether every event of `r` is one slot `slot`'s record may carry (C: pstk_slot_record_ok).
pub fn slot_record_ok(r: &Record, slot: u32) -> bool {
    for x in r.events.iter().take(r.count as usize) {
        if x.kind == KIND_SPACE && slot >= 2 && x.id != 8 {
            return false; // FIRST_PERSON: slot 1's only
        }
        if x.kind == KIND_SPACE && slot < 2 && x.value > 1 {
            return false; // the menu hold: slots 2..N only
        }
        if x.kind == KIND_ACTION
            && x.value != 0
            && i32::from(x.id) != ACTION_SETA
            && (slot < 2 || !foot_slots_armed())
        {
            return false; // the seat click: slots 2..N only
        }
        if x.kind != KIND_SPACE && verdict_slot(u32::from(x.kind), i32::from(x.id), slot) != REPLAY {
            return false;
        }
    }
    slot < 2 || r.flags & FLAG_AIM == 0 || aim_armed()
}
